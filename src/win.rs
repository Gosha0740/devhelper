use std::ffi::c_void;
use std::io;
use std::path::PathBuf;

#[repr(transparent)]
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
    safe fn GetStdHandle(id: u32) -> Handle;
    safe fn GetConsoleMode(handle: Handle, mode: &mut u32) -> i32;
    safe fn SetConsoleMode(handle: Handle, mode: u32) -> i32;
    safe fn WaitForSingleObject(handle: Handle, millis: u32) -> u32;
    safe fn GetConsoleScreenBufferInfo(handle: Handle, info: &mut ScreenBufferInfo) -> i32;
    fn ReadConsoleInputW(
        handle: Handle,
        buffer: *mut InputRecord,
        length: u32,
        read: *mut u32,
    ) -> i32;
}

pub fn input_handle() -> Handle {
    GetStdHandle(STD_INPUT_HANDLE)
}

pub fn output_handle() -> Handle {
    GetStdHandle(STD_OUTPUT_HANDLE)
}

pub fn console_mode(handle: Handle) -> io::Result<u32> {
    let mut mode = 0;
    check(GetConsoleMode(handle, &mut mode))?;
    Ok(mode)
}

pub fn set_console_mode(handle: Handle, mode: u32) -> io::Result<()> {
    check(SetConsoleMode(handle, mode))
}

pub fn window_size(output: Handle) -> io::Result<(usize, usize)> {
    let mut info = ScreenBufferInfo::default();
    check(GetConsoleScreenBufferInfo(output, &mut info))?;
    let [left, top, right, bottom] = info.window;
    Ok(((right - left + 1) as usize, (bottom - top + 1) as usize))
}

pub fn wait_key_press(input: Handle, timeout_ms: u32) -> io::Result<Option<KeyEvent>> {
    match WaitForSingleObject(input, timeout_ms) {
        WAIT_TIMEOUT => Ok(None),
        _ => read_key_press(input),
    }
}

pub fn system32(program: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(root).join("System32").join(program)
}

fn read_key_press(input: Handle) -> io::Result<Option<KeyEvent>> {
    let mut record = InputRecord::default();
    let mut read = 0;
    check(unsafe { ReadConsoleInputW(input, &mut record, 1, &mut read) })?;
    let pressed = record.event_type == KEY_EVENT && record.key.key_down != 0;
    Ok(pressed.then_some(record.key))
}

fn check(ok: i32) -> io::Result<()> {
    (ok != 0).then_some(()).ok_or_else(io::Error::last_os_error)
}
