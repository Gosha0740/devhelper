use crate::app::{App, Focus, SECTIONS};
use crate::update::VERSION;

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Normal,
    Accent,
    Selected,
    Dim,
}

impl Style {
    fn ansi(self) -> &'static str {
        match self {
            Style::Normal => "\x1b[0m",
            Style::Accent => "\x1b[0;1;36m",
            Style::Selected => "\x1b[0;30;46m",
            Style::Dim => "\x1b[0;90m",
        }
    }
}

pub struct Canvas {
    width: usize,
    height: usize,
    cells: Vec<(char, Style)>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Canvas {
            width,
            height,
            cells: vec![(' ', Style::Normal); width * height],
        }
    }

    pub fn text(&mut self, x: usize, y: usize, text: &str, style: Style) {
        if y >= self.height {
            return;
        }
        for (x, c) in (x..self.width).zip(text.chars()) {
            self.cells[y * self.width + x] = (c, style);
        }
    }

    pub fn frame(&mut self, x: usize, y: usize, w: usize, h: usize, title: &str, style: Style) {
        if w < 2 || h < 2 {
            return;
        }
        let line = "─".repeat(w - 2);
        self.text(x, y, &format!("┌{line}┐"), style);
        self.text(x, y + h - 1, &format!("└{line}┘"), style);
        for row in y + 1..y + h - 1 {
            self.text(x, row, "│", style);
            self.text(x + w - 1, row, "│", style);
        }
        self.text(x + 2, y, &format!(" {title} "), style);
    }

    pub fn to_ansi(&self) -> String {
        let mut out = String::new();
        for (y, row) in self.cells.chunks(self.width.max(1)).enumerate() {
            out.push_str(&format!("\x1b[{};1H", y + 1));
            let mut current = None;
            for &(c, style) in row {
                if current != Some(style) {
                    out.push_str(style.ansi());
                    current = Some(style);
                }
                out.push(c);
            }
        }
        out.push_str("\x1b[0m");
        out
    }
}

const MIN_WIDTH: usize = 50;
const MIN_HEIGHT: usize = 10;
const MENU_WIDTH: usize = 22;

pub fn draw(app: &App, width: usize, height: usize) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    if width < MIN_WIDTH || height < MIN_HEIGHT {
        canvas.text(0, 0, "Окно слишком маленькое", Style::Accent);
        canvas.text(0, 1, "q — выход", Style::Dim);
        return canvas;
    }

    let title = format!("devhelper v{VERSION}");
    canvas.text(1, 0, &title, Style::Accent);
    canvas.text(title.len() + 4, 0, &app.status, Style::Dim);

    let body = height - 2;
    let border = |focus| {
        if app.focus == focus {
            Style::Accent
        } else {
            Style::Dim
        }
    };

    canvas.frame(0, 1, MENU_WIDTH, body, "Меню", border(Focus::Menu));
    for (i, section) in SECTIONS.iter().enumerate() {
        row(
            &mut canvas,
            1,
            2 + i,
            MENU_WIDTH - 2,
            section.title,
            i == app.section,
        );
    }

    let section = &SECTIONS[app.section];
    let panel_width = width - MENU_WIDTH;
    canvas.frame(
        MENU_WIDTH,
        1,
        panel_width,
        body,
        section.title,
        border(Focus::Panel),
    );

    let visible = body - 2;
    let first = (app.item + 1).saturating_sub(visible);
    for (line, (i, item)) in section
        .items
        .iter()
        .enumerate()
        .skip(first)
        .take(visible)
        .enumerate()
    {
        let mark = if app.checked[app.section][i] {
            "[x]"
        } else {
            "[ ]"
        };
        let selected = app.focus == Focus::Panel && i == app.item;
        let label = format!("{mark} {item}");
        row(
            &mut canvas,
            MENU_WIDTH + 1,
            2 + line,
            panel_width - 2,
            &label,
            selected,
        );
    }

    let hint = match app.focus {
        Focus::Menu => "↑↓ выбор   Enter/→/Tab открыть   q выход",
        Focus::Panel => "↑↓ выбор   Enter/пробел отметить   Esc/←/Tab назад   q выход",
    };
    canvas.text(1, height - 1, hint, Style::Dim);
    canvas
}

fn row(canvas: &mut Canvas, x: usize, y: usize, width: usize, label: &str, selected: bool) {
    let style = if selected {
        Style::Selected
    } else {
        Style::Normal
    };
    let inner = width.saturating_sub(2);
    canvas.text(x, y, &format!(" {label:<inner$.inner$} "), style);
}
