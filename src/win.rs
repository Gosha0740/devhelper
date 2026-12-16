use std::ffi::c_void;
use std::io;

#[derive(Clone, Copy)]
pub struct Handle(*mut c_void);

pub const ENABLE_WINDOW_INPUT: u32 = 0x0008;
pub const ENABLE_EXTENDED_FLAGS: u32 = 0x0080;
pub const ENABLE_PROCESSED_OUTPUT: u32 = 0x0001;
pub const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

const STD_INPUT_HANDLE: u32 = -10i32 as u32;
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const WAIT_TIMEOUT: u32 = 0x102;
const KEY_EVENT: u16 = 0x0001;
const SHA256_ALGORITHM: usize = 0x41;
pub const REG_EXPAND_SZ: u32 = 2;
const HKEY_CURRENT_USER: usize = 0x8000_0001_u32 as i32 as usize;
const ANY_STRING_UNEXPANDED: u32 = 0x1000_0006;
const ERROR_FILE_NOT_FOUND: i32 = 2;
const HWND_BROADCAST: usize = 0xFFFF;
const WM_SETTINGCHANGE: u32 = 0x001A;
const SMTO_ABORTIFHUNG: u32 = 0x0002;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct KeyEvent {
    key_down: i32,
    repeat_count: u16,
    pub virtual_key: u16,
    scan_code: u16,
    pub unicode_char: u16,
    control_keys: u32,
}

#[repr(C)]
#[derive(Default)]
struct InputRecord {
    event_type: u16,
    key: KeyEvent,
}

#[repr(C)]
#[derive(Default)]
struct ScreenBufferInfo {
    size: [i16; 2],
    cursor: [i16; 2],
    attributes: u16,
    window: [i16; 4],
    max_window: [i16; 2],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(id: u32) -> *mut c_void;
    fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
    fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
    fn WaitForSingleObject(handle: *mut c_void, millis: u32) -> u32;
    fn ReadConsoleInputW(
        handle: *mut c_void,
        buffer: *mut InputRecord,
        length: u32,
        read: *mut u32,
    ) -> i32;
    fn GetConsoleScreenBufferInfo(handle: *mut c_void, info: *mut ScreenBufferInfo) -> i32;
}

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptHash(
        algorithm: usize,
        secret: *const u8,
        secret_len: u32,
        input: *const u8,
        input_len: u32,
        output: *mut u8,
        output_len: u32,
    ) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(
        key: usize,
        subkey: *const u16,
        name: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut u16,
        size: *mut u32,
    ) -> i32;
    fn RegSetKeyValueW(
        key: usize,
        subkey: *const u16,
        name: *const u16,
        kind: u32,
        data: *const u16,
        size: u32,
    ) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SendMessageTimeoutW(
        window: usize,
        message: u32,
        wparam: usize,
        lparam: *const u16,
        flags: u32,
        timeout_ms: u32,
        result: *mut usize,
    ) -> isize;
}

pub fn input_handle() -> Handle {
    Handle(unsafe { GetStdHandle(STD_INPUT_HANDLE) })
}

pub fn output_handle() -> Handle {
    Handle(unsafe { GetStdHandle(STD_OUTPUT_HANDLE) })
}

pub fn console_mode(handle: Handle) -> io::Result<u32> {
    let mut mode = 0;
    check(unsafe { GetConsoleMode(handle.0, &mut mode) })?;
    Ok(mode)
}

pub fn set_console_mode(handle: Handle, mode: u32) -> io::Result<()> {
    check(unsafe { SetConsoleMode(handle.0, mode) })
}

pub fn window_size(output: Handle) -> io::Result<(usize, usize)> {
    let mut info = ScreenBufferInfo::default();
    check(unsafe { GetConsoleScreenBufferInfo(output.0, &mut info) })?;
    let [left, top, right, bottom] = info.window;
    Ok(((right - left + 1) as usize, (bottom - top + 1) as usize))
}

pub fn wait_key_press(input: Handle, timeout_ms: u32) -> io::Result<Option<KeyEvent>> {
    match unsafe { WaitForSingleObject(input.0, timeout_ms) } {
        WAIT_TIMEOUT => Ok(None),
        _ => read_key_press(input),
    }
}

fn read_key_press(input: Handle) -> io::Result<Option<KeyEvent>> {
    let mut record = InputRecord::default();
    let mut read = 0;
    check(unsafe { ReadConsoleInputW(input.0, &mut record, 1, &mut read) })?;
    let pressed = record.event_type == KEY_EVENT && record.key.key_down != 0;
    Ok(pressed.then_some(record.key))
}

pub fn sha256(data: &[u8]) -> io::Result<String> {
    let length = u32::try_from(data.len()).map_err(io::Error::other)?;
    let mut hash = [0u8; 32];
    let status = unsafe {
        BCryptHash(
            SHA256_ALGORITHM,
            std::ptr::null(),
            0,
            data.as_ptr(),
            length,
            hash.as_mut_ptr(),
            32,
        )
    };
    match status {
        0 => Ok(hash.iter().map(|byte| format!("{byte:02x}")).collect()),
        _ => Err(io::Error::other(format!("BCryptHash: {status:#x}"))),
    }
}

pub fn user_variable(name: &str) -> io::Result<Option<(String, u32)>> {
    let (subkey, name) = (wide("Environment"), wide(name));
    let mut kind = 0;
    let mut size = 0;
    let read = |kind: &mut u32, data: *mut u16, size: &mut u32| unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            name.as_ptr(),
            ANY_STRING_UNEXPANDED,
            kind,
            data,
            size,
        )
    };

    match read(&mut kind, std::ptr::null_mut(), &mut size) {
        0 => {}
        ERROR_FILE_NOT_FOUND => return Ok(None),
        code => return Err(io::Error::from_raw_os_error(code)),
    }
    let mut data = vec![0u16; size as usize / 2];
    match read(&mut kind, data.as_mut_ptr(), &mut size) {
        0 => {}
        code => return Err(io::Error::from_raw_os_error(code)),
    }
    data.truncate(size as usize / 2);
    while data.last() == Some(&0) {
        data.pop();
    }
    let value = String::from_utf16(&data).map_err(io::Error::other)?;
    Ok(Some((value, kind)))
}

pub fn set_user_variable(name: &str, value: &str, kind: u32) -> io::Result<()> {
    let (subkey, name, value) = (wide("Environment"), wide(name), wide(value));
    let size = u32::try_from(value.len() * 2).map_err(io::Error::other)?;
    let code = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            name.as_ptr(),
            kind,
            value.as_ptr(),
            size,
        )
    };
    match code {
        0 => Ok(()),
        code => Err(io::Error::from_raw_os_error(code)),
    }
}

pub fn announce_environment_change() {
    let environment = wide("Environment");
    let mut result = 0;
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            environment.as_ptr(),
            SMTO_ABORTIFHUNG,
            1000,
            &mut result,
        );
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn check(ok: i32) -> io::Result<()> {
    (ok != 0).then_some(()).ok_or_else(io::Error::last_os_error)
}
