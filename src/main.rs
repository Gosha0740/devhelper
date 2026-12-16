mod app;
mod install;
mod term;
mod ui;
mod update;
mod win;

use std::io;

const TICK_MS: u32 = 200;

fn main() -> io::Result<()> {
    let terminal = term::Terminal::new()?;
    let mut app = app::App::new();
    app.status = install::start();
    let updates = update::start();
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
        if let Ok(message) = updates.try_recv() {
            app.status = message;
        }
    }
    Ok(())
}
