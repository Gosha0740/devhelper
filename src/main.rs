mod app;
mod term;
mod ui;
mod update;

use std::io;

fn main() -> io::Result<()> {
    let terminal = term::Terminal::new()?;
    let mut app = app::App::new();
    let updates = update::start();

    let mut shown = String::new();
    while !app.quit {
        let (width, height) = terminal.size()?;
        let frame = ui::draw(&app, width, height).to_ansi();
        if frame != shown {
            term::write(&frame)?;
            shown = frame;
        }
        if let term::Event::Key(key) = terminal.read_event(200)? {
            app.on_key(key);
        }
        if let Ok(message) = updates.try_recv() {
            app.status = message;
        }
    }
    Ok(())
}
