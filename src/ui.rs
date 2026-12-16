use std::fmt::Write;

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
        let row = self.cells.chunks_mut(self.width.max(1)).nth(y);
        row.into_iter()
            .flatten()
            .skip(x)
            .zip(text.chars())
            .for_each(|(cell, c)| *cell = (c, style));
    }

    pub fn frame(&mut self, x: usize, y: usize, w: usize, h: usize, title: &str, style: Style) {
        let line = "─".repeat(w - 2);
        self.text(x, y, &format!("┌{line}┐"), style);
        self.text(x, y + h - 1, &format!("└{line}┘"), style);
        (y + 1..y + h - 1).for_each(|row| {
            self.text(x, row, "│", style);
            self.text(x + w - 1, row, "│", style);
        });
        self.text(x + 2, y, &format!(" {title} "), style);
    }

    pub fn row(&mut self, x: usize, y: usize, width: usize, label: &str, selected: bool) {
        let style = [Style::Normal, Style::Selected][usize::from(selected)];
        let inner = width.saturating_sub(2);
        self.text(x, y, &format!(" {label:<inner$.inner$} "), style);
    }

    pub fn to_ansi(&self) -> String {
        let mut out = String::with_capacity(self.cells.len() * 4);
        let rows = self.cells.chunks(self.width.max(1));
        rows.enumerate().for_each(|(y, row)| {
            let _ = write!(out, "\x1b[{};1H", y + 1);
            row.chunk_by(|a, b| a.1 == b.1).for_each(|run| {
                out.push_str(run[0].1.ansi());
                out.extend(run.iter().map(|cell| cell.0));
            });
        });
        out.push_str("\x1b[0m");
        out
    }
}

const MIN_WIDTH: usize = 50;
const MIN_HEIGHT: usize = 10;
const MENU_WIDTH: usize = 22;
const MARKS: [&str; 2] = ["[ ]", "[x]"];

pub fn draw(app: &App, width: usize, height: usize) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    match (width, height) {
        (MIN_WIDTH.., MIN_HEIGHT..) => {
            draw_title(&mut canvas, app);
            draw_menu(&mut canvas, app);
            draw_panel(&mut canvas, app);
            draw_hint(&mut canvas, app);
        }
        _ => {
            canvas.text(0, 0, "Окно слишком маленькое", Style::Accent);
            canvas.text(0, 1, "q — выход", Style::Dim);
        }
    }
    canvas
}

fn draw_title(canvas: &mut Canvas, app: &App) {
    let title = format!("devhelper v{VERSION}");
    canvas.text(1, 0, &title, Style::Accent);
    canvas.text(title.len() + 4, 0, &app.status, Style::Dim);
}

fn draw_menu(canvas: &mut Canvas, app: &App) {
    let height = canvas.height - 2;
    let border = border_style(app, Focus::Menu);
    canvas.frame(0, 1, MENU_WIDTH, height, "Меню", border);

    SECTIONS.iter().enumerate().for_each(|(i, section)| {
        let selected = i == app.section;
        canvas.row(1, 2 + i, MENU_WIDTH - 2, section.title, selected);
    });
}

fn draw_panel(canvas: &mut Canvas, app: &App) {
    let section = &SECTIONS[app.section];
    let width = canvas.width - MENU_WIDTH;
    let height = canvas.height - 2;
    let border = border_style(app, Focus::Panel);
    canvas.frame(MENU_WIDTH, 1, width, height, section.title, border);

    let visible = height - 2;
    let first = (app.item + 1).saturating_sub(visible);
    let items = section.items.iter().enumerate().skip(first).take(visible);

    items.enumerate().for_each(|(line, (i, item))| {
        let mark = MARKS[usize::from(app.checked[app.section][i])];
        let selected = app.focus == Focus::Panel && i == app.item;
        let label = format!("{mark} {item}");
        canvas.row(MENU_WIDTH + 1, 2 + line, width - 2, &label, selected);
    });
}

fn draw_hint(canvas: &mut Canvas, app: &App) {
    let hint = match app.focus {
        Focus::Menu => "↑↓ выбор   Enter/→/Tab открыть   q выход",
        Focus::Panel => "↑↓ выбор   Enter/пробел отметить   Esc/←/Tab назад   q выход",
    };
    canvas.text(1, canvas.height - 1, hint, Style::Dim);
}

fn border_style(app: &App, focus: Focus) -> Style {
    [Style::Dim, Style::Accent][usize::from(app.focus == focus)]
}
