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
    if unsafe { WaitForSingleObject(input.0, timeout_ms) } == WAIT_TIMEOUT {
        return Ok(None);
    }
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
    if status != 0 {
        return Err(io::Error::other(format!("BCryptHash: {status:#x}")));
    }
    Ok(hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
