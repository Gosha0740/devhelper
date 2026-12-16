use crate::term;
use crate::ui::Style;

const WIDTH: usize = 32;
const LOGO: [&str; 6] = [
    "██████╗ ███████╗██╗   ██╗██╗  ██╗███████╗██╗     ██████╗ ",
    "██╔══██╗██╔════╝██║   ██║██║  ██║██╔════╝██║     ██╔══██╗",
    "██║  ██║█████╗  ██║   ██║███████║█████╗  ██║     ██████╔╝",
    "██║  ██║██╔══╝  ╚██╗ ██╔╝██╔══██║██╔══╝  ██║     ██╔═══╝ ",
    "██████╔╝███████╗ ╚████╔╝ ██║  ██║███████╗███████╗██║     ",
    "╚═════╝ ╚══════╝  ╚═══╝  ╚═╝  ╚═╝╚══════╝╚══════╝╚═╝     ",
];

pub fn title(from: &str, to: &str) {
    let accent = Style::Accent.ansi();
    let dim = Style::Dim.ansi();
    let reset = Style::Normal.ansi();
    let logo: String = LOGO.iter().map(|row| format!("  {row}\n")).collect();
    print(&format!(
        "\n{accent}{logo}\n  {dim}v{from} →{reset} {accent}{to}{reset}\n\n"
    ));
}

pub fn bar(done: u64, total: u64) {
    print(&format!("\r  {}\x1b[K", line(done, total)));
}

pub fn success(text: &str) {
    let check = Style::Check.ansi();
    let reset = Style::Normal.ansi();
    print(&format!("\n\n  {check}✓{reset} {text}\n"));
}

fn line(done: u64, total: u64) -> String {
    let done = done.min(total);
    let share = (done * 100).checked_div(total).unwrap_or(0) as usize;
    let filled = share * WIDTH / 100;
    let accent = Style::Accent.ansi();
    let dim = Style::Dim.ansi();
    let reset = Style::Normal.ansi();
    let full = "━".repeat(filled);
    let empty = "─".repeat(WIDTH - filled);
    let kilobytes = done / 1024;
    format!("{accent}{full}{dim}{empty}{reset}  {share:>3}%  {dim}{kilobytes} KB{reset}")
}

fn print(text: &str) {
    let _ = term::write(text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_the_bar() {
        assert!(line(0, 2048).contains("  0%"));
        assert!(line(1024, 2048).contains(&"━".repeat(WIDTH / 2)));
        assert!(line(4096, 2048).contains("100%"));
        assert!(line(10, 0).contains("  0%"));
    }
}
