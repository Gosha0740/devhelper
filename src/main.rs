mod app;
mod caches;
mod catalog;
mod cleanup;
mod install;
mod rules;
mod scan;
mod sha256;
mod software;
mod term;
mod ui;
mod update;
mod win;

use std::path::{self, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::{io, thread};

const TICK_MS: u32 = 200;
const BACKGROUND_TASKS: &[fn() -> Option<String>] = match cfg!(debug_assertions) {
    true => &[],
    false => &[install::message, update::message],
};

fn main() -> io::Result<()> {
    let root = scan_root()?;
    let terminal = term::Terminal::new()?;
    let mut app = app::App::new(root, caches::installed());
    app.software.scan();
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
        app.tick();
    }
    Ok(())
}

fn scan_root() -> io::Result<PathBuf> {
    let root = std::env::args_os()
        .nth(1)
        .or_else(|| std::env::var_os("USERPROFILE"));
    path::absolute(root.unwrap_or_else(|| ".".into()))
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
