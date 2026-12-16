use std::ffi::c_void;
use std::io::{self, Write};

type Handle = *mut c_void;

const STD_INPUT_HANDLE: u32 = -10i32 as u32;
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;

const ENABLE_WINDOW_INPUT: u32 = 0x0008;
const ENABLE_EXTENDED_FLAGS: u32 = 0x0080;
const ENABLE_PROCESSED_OUTPUT: u32 = 0x0001;
const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

const WAIT_TIMEOUT: u32 = 0x102;

const KEY_EVENT: u16 = 0x0001;
const WINDOW_BUFFER_SIZE_EVENT: u16 = 0x0004;

#[repr(C)]
#[derive(Clone, Copy)]
struct KeyEventRecord {
    key_down: i32,
    repeat_count: u16,
    virtual_key_code: u16,
    virtual_scan_code: u16,
    unicode_char: u16,
    control_key_state: u32,
}

#[repr(C)]
struct InputRecord {
    event_type: u16,
    key: KeyEventRecord,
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
    fn GetStdHandle(id: u32) -> Handle;
    fn GetConsoleMode(handle: Handle, mode: *mut u32) -> i32;
    fn SetConsoleMode(handle: Handle, mode: u32) -> i32;
    fn WaitForSingleObject(handle: Handle, millis: u32) -> u32;
    fn ReadConsoleInputW(handle: Handle, buf: *mut InputRecord, len: u32, read: *mut u32) -> i32;
    fn GetConsoleScreenBufferInfo(handle: Handle, info: *mut ScreenBufferInfo) -> i32;
}

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Tab,
    Char(char),
}

pub enum Event {
    Key(Key),
    Resize,
    Idle,
}

pub struct Terminal {
    input: Handle,
    output: Handle,
    input_mode: u32,
    output_mode: u32,
}

impl Terminal {
    pub fn new() -> io::Result<Self> {
        let term = unsafe {
            let input = GetStdHandle(STD_INPUT_HANDLE);
            let output = GetStdHandle(STD_OUTPUT_HANDLE);
            let (mut input_mode, mut output_mode) = (0, 0);
            check(GetConsoleMode(input, &mut input_mode))?;
            check(GetConsoleMode(output, &mut output_mode))?;
            Terminal {
                input,
                output,
                input_mode,
                output_mode,
            }
        };
        unsafe {
            check(SetConsoleMode(
                term.input,
                ENABLE_WINDOW_INPUT | ENABLE_EXTENDED_FLAGS,
            ))?;
            check(SetConsoleMode(
                term.output,
                term.output_mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING,
            ))?;
        }
        write("\x1b[?1049h\x1b[?25l\x1b[?7l")?;
        Ok(term)
    }

    pub fn size(&self) -> io::Result<(usize, usize)> {
        let mut info = ScreenBufferInfo::default();
        check(unsafe { GetConsoleScreenBufferInfo(self.output, &mut info) })?;
        let [left, top, right, bottom] = info.window;
        Ok(((right - left + 1) as usize, (bottom - top + 1) as usize))
    }

    pub fn read_event(&self, millis: u32) -> io::Result<Event> {
        loop {
            if unsafe { WaitForSingleObject(self.input, millis) } == WAIT_TIMEOUT {
                return Ok(Event::Idle);
            }
            let mut record: InputRecord = unsafe { std::mem::zeroed() };
            let mut read = 0;
            check(unsafe { ReadConsoleInputW(self.input, &mut record, 1, &mut read) })?;
            match record.event_type {
                WINDOW_BUFFER_SIZE_EVENT => return Ok(Event::Resize),
                KEY_EVENT if record.key.key_down != 0 => {
                    if let Some(key) = translate(record.key) {
                        return Ok(Event::Key(key));
                    }
                }
                _ => {}
            }
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = write("\x1b[0m\x1b[?7h\x1b[?25h\x1b[?1049l");
        unsafe {
            SetConsoleMode(self.input, self.input_mode | ENABLE_EXTENDED_FLAGS);
            SetConsoleMode(self.output, self.output_mode);
        }
    }
}

pub fn write(text: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(text.as_bytes())?;
    out.flush()
}

fn translate(event: KeyEventRecord) -> Option<Key> {
    Some(match event.virtual_key_code {
        0x26 => Key::Up,
        0x28 => Key::Down,
        0x25 => Key::Left,
        0x27 => Key::Right,
        0x0D => Key::Enter,
        0x1B => Key::Esc,
        0x09 => Key::Tab,
        _ => match char::from_u32(event.unicode_char as u32)? {
            '\0' => return None,
            c => Key::Char(c),
        },
    })
}
