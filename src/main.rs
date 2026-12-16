mod app;
mod install;
mod sha256;
mod term;
mod ui;
mod update;
mod win;

use std::sync::mpsc::{self, Receiver};
use std::{io, thread};

const TICK_MS: u32 = 200;
const BACKGROUND_TASKS: &[fn() -> Option<String>] = match cfg!(debug_assertions) {
    true => &[],
    false => &[install::message, update::message],
};

fn main() -> io::Result<()> {
    let terminal = term::Terminal::new()?;
    let mut app = app::App::new();
    let messages = run_in_background();
    let mut screen = String::new();

    while !app.quit {
        let (width, height) = terminal.size()?;
        let frame = ui::draw(&app, width, height).to_ansi();
        if frame != screen {
            term::write(&frame)?;
            screen = frame;
        }
        if let Some(key) = terminal.read_key(TICK_MS)? {
            app.on_key(key);
        }
        if let Ok(message) = messages.try_recv() {
            app.status = message;
        }
    }
    Ok(())
}

fn run_in_background() -> Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        BACKGROUND_TASKS
            .iter()
            .filter_map(|task| task())
            .for_each(|message| {
                let _ = sender.send(message);
            });
    });
    receiver
}
