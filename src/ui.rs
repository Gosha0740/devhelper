use std::fmt::Write;

use crate::app::{App, CLEANUP, Focus, SECTIONS, SOFTWARE};
use crate::catalog::CATALOG;
use crate::cleanup::{Cleanup, Row, State, age_days, human_size};
use crate::scan::Group;
use crate::software::Status;
use crate::update::VERSION;

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Normal,
    Accent,
    Selected,
    Dim,
    Check,
    CheckSelected,
    Warning,
    WarningSelected,
}

impl Style {
    pub fn ansi(self) -> &'static str {
        match self {
            Style::Normal => "\x1b[0m",
            Style::Accent => "\x1b[0;1;38;5;208m",
            Style::Selected => "\x1b[0;30;48;5;208m",
            Style::Dim => "\x1b[0;90m",
            Style::Check => "\x1b[0;1;92m",
            Style::CheckSelected => "\x1b[0;1;38;5;22;48;5;208m",
            Style::Warning => "\x1b[0;1;91m",
            Style::WarningSelected => "\x1b[0;1;97;41m",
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
const MARKS: [&str; 2] = ["[ ]", "[✓]"];
const WARNING_COLUMN: usize = 21;
const OFFER_NAME: usize = 28;
const OFFER_VERSION: usize = 14;

pub fn draw(app: &App, width: usize, height: usize) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    match (width, height) {
        (MIN_WIDTH.., MIN_HEIGHT..) => {
            draw_title(&mut canvas, app);
            draw_menu(&mut canvas, app);
            match app.section {
                CLEANUP => draw_cleanup(&mut canvas, app),
                SOFTWARE => draw_software(&mut canvas, app),
                _ => draw_panel(&mut canvas, app),
            }
            draw_hint(&mut canvas, app);
        }
        _ => {
            canvas.text(0, 0, "Window is too small", Style::Accent);
            canvas.text(0, 1, "q to quit", Style::Dim);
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
    canvas.frame(0, 1, MENU_WIDTH, height, "Menu", border);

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
        if app.section != CLEANUP && app.checked[app.section][i] {
            draw_check(canvas, MENU_WIDTH + 1, 2 + line, selected);
        }
    });
}

enum Line<'a> {
    Header(Group),
    Item(usize, &'a Row),
}

fn draw_cleanup(canvas: &mut Canvas, app: &App) {
    let cleanup = &app.cleanup;
    let width = canvas.width - MENU_WIDTH;
    let height = canvas.height - 2;
    let border = border_style(app, Focus::Panel);
    canvas.frame(MENU_WIDTH, 1, width, height, "Cleanup", border);

    let inner = width - 4;
    let left = MENU_WIDTH + 2;
    let root = shorten(&cleanup.root.display().to_string(), inner);
    canvas.text(left, 2, &root, Style::Dim);
    let summary = summary(cleanup);
    let alarming = matches!(cleanup.state, State::Confirming) || summary.starts_with('!');
    let style = [Style::Accent, Style::Warning][usize::from(alarming)];
    canvas.text(left, 3, &summary, style);

    let lines = grouped(cleanup);
    let current = lines
        .iter()
        .position(|line| matches!(line, Line::Item(i, _) if *i == cleanup.item));
    let visible = height.saturating_sub(4);
    let first = current.map_or(0, |current| (current + 1).saturating_sub(visible));

    let shown = lines.iter().skip(first).take(visible).enumerate();
    shown.for_each(|(y, line)| match line {
        Line::Header(group) => {
            canvas.text(left, 4 + y, &header(cleanup, *group), Style::Accent);
        }
        Line::Item(i, row) => {
            let selected = app.focus == Focus::Panel && *i == cleanup.item;
            let label = row_label(cleanup, row, width.saturating_sub(26));
            canvas.row(MENU_WIDTH + 1, 4 + y, width - 2, &label, selected);
            if row.checked {
                draw_check(canvas, MENU_WIDTH + 1, 4 + y, selected);
            }
            if row.folder.warning.is_some() {
                let style = [Style::Warning, Style::WarningSelected][usize::from(selected)];
                canvas.text(MENU_WIDTH + 1 + WARNING_COLUMN, 4 + y, "!", style);
            }
        }
    });
}

fn grouped(cleanup: &Cleanup) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    let mut last = None;
    cleanup.rows.iter().enumerate().for_each(|(i, row)| {
        if last.replace(row.folder.group) != Some(row.folder.group) {
            lines.push(Line::Header(row.folder.group));
        }
        lines.push(Line::Item(i, row));
    });
    lines
}

fn header(cleanup: &Cleanup, group: Group) -> String {
    let size = cleanup
        .rows
        .iter()
        .filter(|row| row.folder.group == group)
        .map(|row| row.folder.size)
        .sum();
    format!("{}  {}", group.title(), human_size(size))
}

fn row_label(cleanup: &Cleanup, row: &Row, path_width: usize) -> String {
    let mark = MARKS[usize::from(row.checked)];
    let size = human_size(row.folder.size);
    let path = row.folder.path.strip_prefix(&cleanup.root);
    let path = path.unwrap_or(&row.folder.path).display().to_string();
    let path = shorten(&path, path_width);
    let age = age_days(&row.folder).map_or("-".into(), |days| format!("{days}d"));
    let risk = [' ', '!'][usize::from(row.folder.warning.is_some())];
    format!("{mark} {size:>9} {age:>5} {risk} {path}")
}

fn summary(cleanup: &Cleanup) -> String {
    let count = cleanup.checked().count();
    let checked = human_size(cleanup.checked().map(|folder| folder.size).sum());
    let total = human_size(cleanup.rows.iter().map(|row| row.folder.size).sum());
    let marked = cleanup
        .checked()
        .filter(|folder| folder.warning.is_some())
        .count();
    let warning = cleanup
        .rows
        .get(cleanup.item)
        .and_then(|row| row.folder.warning);
    match cleanup.state {
        State::Idle => "Press Enter to scan".into(),
        State::Scanning(_) => format!(
            "Scanning... {} folders seen, found {}, {total}",
            cleanup.visited,
            cleanup.rows.len()
        ),
        State::Deleting(_) => "Deleting...".into(),
        State::Confirming if marked > 0 => {
            format!("Delete {count} ({checked}), {marked} marked ! forever? y/n")
        }
        State::Confirming => format!("Delete {count} folders ({checked}) forever? y/n"),
        State::Listed if count > 0 => format!("Checked: {count}, {checked}"),
        State::Listed if warning.is_some() => format!("! {}", warning.unwrap_or_default()),
        State::Listed if !cleanup.message.is_empty() => cleanup.message.clone(),
        State::Listed if cleanup.rows.is_empty() => "Nothing found".into(),
        State::Listed => format!("Found: {}, {total}", cleanup.rows.len()),
    }
}

fn shorten(text: &str, width: usize) -> String {
    let length = text.chars().count();
    match length > width {
        true => {
            let tail = text.chars().skip(length + 1 - width.max(1));
            std::iter::once('…').chain(tail).collect()
        }
        false => text.to_string(),
    }
}

fn draw_software(canvas: &mut Canvas, app: &App) {
    let software = &app.software;
    let width = canvas.width - MENU_WIDTH;
    let height = canvas.height - 2;
    let border = border_style(app, Focus::Panel);
    canvas.frame(MENU_WIDTH, 1, width, height, "Software", border);

    let shown = software.visible();
    let installed = software
        .statuses
        .iter()
        .filter(|status| matches!(status, Status::Installed(_)))
        .count();
    let updates = (0..CATALOG.len())
        .filter(|&index| software.update_of(index).is_some())
        .count();
    let summary = match software.checking() + software.lookups {
        _ if !software.is_started() => "Press Enter to check".into(),
        0 => format!(
            "Installed: {installed} of {}, updates: {updates}",
            CATALOG.len()
        ),
        left => format!("Checking... installed {installed}, updates: {updates}, {left} left"),
    };
    match software.confirming {
        Some(request) => {
            let action = request.action.verb();
            let question = format!("Run winget {action} {}? y/n", request.package());
            canvas.text(MENU_WIDTH + 2, 2, &question, Style::Warning);
        }
        None => canvas.text(MENU_WIDTH + 2, 2, &summary, Style::Accent),
    }

    let mut lines = Vec::new();
    let mut group = "";
    shown.iter().enumerate().for_each(|(i, &index)| {
        if group != CATALOG[index].group {
            group = CATALOG[index].group;
            lines.push((None, index));
        }
        lines.push((Some(i), index));
    });
    let current = lines.iter().position(|line| line.0 == Some(software.item));
    let visible = height.saturating_sub(3);
    let first = current.map_or(0, |current| (current + 1).saturating_sub(visible));

    let rows = lines.iter().skip(first).take(visible).enumerate();
    rows.for_each(|(y, &(row, index))| {
        let tool = &CATALOG[index];
        let Some(i) = row else {
            canvas.text(MENU_WIDTH + 2, 3 + y, tool.group, Style::Accent);
            return;
        };
        let selected = app.focus == Focus::Panel && i == software.item;
        let version = match &software.statuses[index] {
            Status::Installed(version) => version.as_str(),
            _ => "-",
        };
        let latest = software.latest[index].as_deref();
        let offer = match (&software.statuses[index], software.update_of(index), latest) {
            (Status::Missing, _, Some(latest)) => format!("available {latest}"),
            (_, Some(update), _) => format!("→ {update}"),
            (_, None, Some(_)) => "up to date".into(),
            _ => String::new(),
        };
        let label = format!(
            "{:<OFFER_NAME$} {version:<OFFER_VERSION$} {offer}",
            tool.name
        );
        canvas.row(MENU_WIDTH + 1, 3 + y, width - 2, &label, selected);
        if software.statuses[index] == Status::Missing && !selected {
            let label = shorten(&label, width.saturating_sub(4));
            canvas.text(MENU_WIDTH + 2, 3 + y, &label, Style::Dim);
        }
        if software.update_of(index).is_some() {
            let style = [Style::Check, Style::CheckSelected][usize::from(selected)];
            let column = OFFER_NAME + OFFER_VERSION + 2;
            let shown = shorten(&offer, width.saturating_sub(4 + column));
            canvas.text(MENU_WIDTH + 2 + column, 3 + y, &shown, style);
        }
    });
}

fn draw_check(canvas: &mut Canvas, x: usize, y: usize, selected: bool) {
    let style = [Style::Check, Style::CheckSelected][usize::from(selected)];
    canvas.text(x + 2, y, "✓", style);
}

fn draw_hint(canvas: &mut Canvas, app: &App) {
    let hint = match (app.focus, app.section) {
        (Focus::Menu, _) => "↑↓ move   Enter/→/Tab open   q quit",
        (Focus::Panel, SOFTWARE) => "↑↓ move  Enter install/update  m missing  r rescan  Esc back",
        (Focus::Panel, CLEANUP) => "Space check  a all  g group  o old  d delete  r rescan  Esc",
        (Focus::Panel, _) => "↑↓ move   Enter/Space check   Esc/←/Tab back   q quit",
    };
    canvas.text(1, canvas.height - 1, hint, Style::Dim);
}

fn border_style(app: &App, focus: Focus) -> Style {
    [Style::Dim, Style::Accent][usize::from(app.focus == focus)]
}
