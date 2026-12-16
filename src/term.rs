use std::io::{self, Write};

use crate::win;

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

pub struct Terminal {
    input: win::Handle,
    output: win::Handle,
    input_mode: u32,
    output_mode: u32,
}

impl Terminal {
    pub fn new() -> io::Result<Self> {
        let input = win::input_handle();
        let output = win::output_handle();
        let terminal = Terminal {
            input,
            output,
            input_mode: win::console_mode(input)?,
            output_mode: win::console_mode(output)?,
        };

        let raw_input = win::ENABLE_WINDOW_INPUT | win::ENABLE_EXTENDED_FLAGS;
        let ansi_output = terminal.output_mode
            | win::ENABLE_PROCESSED_OUTPUT
            | win::ENABLE_VIRTUAL_TERMINAL_PROCESSING;
        win::set_console_mode(input, raw_input)?;
        win::set_console_mode(output, ansi_output)?;

        write("\x1b[?1049h\x1b[?25l\x1b[?7l")?;
        Ok(terminal)
    }

    pub fn size(&self) -> io::Result<(usize, usize)> {
        win::window_size(self.output)
    }

    pub fn read_key(&self, timeout_ms: u32) -> io::Result<Option<Key>> {
        Ok(win::wait_key_press(self.input, timeout_ms)?.and_then(translate))
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = write("\x1b[0m\x1b[?7h\x1b[?25h\x1b[?1049l");
        let _ = win::set_console_mode(self.input, self.input_mode | win::ENABLE_EXTENDED_FLAGS);
        let _ = win::set_console_mode(self.output, self.output_mode);
    }
}

pub fn enable_colors() {
    let output = win::output_handle();
    if let Ok(mode) = win::console_mode(output) {
        let colors = win::ENABLE_PROCESSED_OUTPUT | win::ENABLE_VIRTUAL_TERMINAL_PROCESSING;
        let _ = win::set_console_mode(output, mode | colors);
    }
}

pub fn write(text: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(text.as_bytes())?;
    out.flush()
}

fn translate(event: win::KeyEvent) -> Option<Key> {
    Some(match event.virtual_key {
        0x26 => Key::Up,
        0x28 => Key::Down,
        0x25 => Key::Left,
        0x27 => Key::Right,
        0x0D => Key::Enter,
        0x1B => Key::Esc,
        0x09 => Key::Tab,
        _ => match char::from_u32(event.unicode_char.into())? {
            '\0' => return None,
            c => Key::Char(c),
        },
    })
}
