mod app;
mod caches;
mod catalog;
mod cleanup;
mod install;
mod progress;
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
    false => &[install::message],
};

fn main() -> io::Result<()> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--install")
    {
        return install::run();
    }
    let update_error = match cfg!(debug_assertions) {
        true => None,
        false => update::before_start(),
    };
    let root = scan_root()?;
    let mut terminal = term::Terminal::new()?;
    let mut app = app::App::new(root, caches::installed());
    app.status = update_error.unwrap_or_default();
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
        if let Some(request) = app.software.take_request() {
            drop(terminal);
            run_winget(request)?;
            terminal = term::Terminal::new()?;
            screen.clear();
            app.software.rescan_after_install();
        }
    }
    Ok(())
}

fn run_winget(request: software::Request) -> io::Result<()> {
    let action = request.action.verb();
    term::write(&format!("winget {action} {}\n\n", request.package()))?;
    if let Err(error) = request.run() {
        term::write(&format!("\n{error}\n"))?;
    }
    term::write("\nPress Enter to return to devhelper")?;
    io::stdin().read_line(&mut String::new()).map(drop)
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
