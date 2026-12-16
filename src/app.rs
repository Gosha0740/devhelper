use std::path::PathBuf;

use crate::cleanup::Cleanup;
use crate::scan::Folder;
use crate::software::Software;
use crate::term::Key;

pub struct Section {
    pub title: &'static str,
    pub items: &'static [&'static str],
}

pub const CLEANUP: usize = 0;
pub const SOFTWARE: usize = 1;

pub const SECTIONS: &[Section] = &[
    Section {
        title: "Cleanup",
        items: &[],
    },
    Section {
        title: "Software",
        items: &[],
    },
    Section {
        title: "Setup",
        items: &["Restore tools after a system reinstall"],
    },
    Section {
        title: "Updates",
        items: &["Update installed software"],
    },
    Section {
        title: "Settings",
        items: &["Nothing here yet"],
    },
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Focus {
    Menu,
    Panel,
}

pub struct App {
    pub focus: Focus,
    pub section: usize,
    pub item: usize,
    pub checked: Vec<Vec<bool>>,
    pub quit: bool,
    pub status: String,
    pub cleanup: Cleanup,
    pub software: Software,
}

impl App {
    pub fn new(root: PathBuf, caches: Vec<Folder>) -> Self {
        App {
            focus: Focus::Menu,
            section: 0,
            item: 0,
            checked: SECTIONS
                .iter()
                .map(|s| vec![false; s.items.len()])
                .collect(),
            quit: false,
            status: String::new(),
            cleanup: Cleanup::new(root, caches),
            software: Software::new(),
        }
    }

    pub fn tick(&mut self) {
        self.cleanup.tick();
        self.software.tick();
    }

    pub fn on_key(&mut self, key: Key) {
        match (self.focus, key) {
            (_, Key::Char('q' | 'й' | '\x03')) => self.quit = !self.cleanup.is_deleting(),
            (Focus::Panel, _) if self.software.confirming.is_some() => self.software.on_key(key),
            (Focus::Panel, Key::Esc | Key::Left | Key::Tab) => self.focus = Focus::Menu,
            (Focus::Panel, _) if self.section == CLEANUP => self.cleanup.on_key(key),
            (Focus::Panel, _) if self.section == SOFTWARE => self.software.on_key(key),
            (_, Key::Up | Key::Char('k')) => self.step(-1),
            (_, Key::Down | Key::Char('j')) => self.step(1),
            (Focus::Menu, Key::Enter | Key::Right | Key::Tab) => {
                self.focus = Focus::Panel;
                self.item = 0;
                match self.section {
                    CLEANUP => self.cleanup.start(),
                    SOFTWARE => self.software.start(),
                    _ => {}
                }
            }
            (Focus::Panel, Key::Enter | Key::Char(' ')) => {
                let mark = &mut self.checked[self.section][self.item];
                *mark = !*mark;
            }
            _ => {}
        }
    }

    fn step(&mut self, delta: isize) {
        let (index, len) = match self.focus {
            Focus::Menu => (&mut self.section, SECTIONS.len()),
            Focus::Panel => (&mut self.item, SECTIONS[self.section].items.len()),
        };
        *index = (*index as isize + delta).rem_euclid(len as isize) as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui;

    #[test]
    fn menu_wraps_around() {
        let mut app = App::new(PathBuf::new(), Vec::new());
        app.on_key(Key::Up);
        assert_eq!(app.section, SECTIONS.len() - 1);
        app.on_key(Key::Down);
        assert_eq!(app.section, 0);
    }

    #[test]
    fn open_toggle_and_go_back() {
        let mut app = App::new(PathBuf::new(), Vec::new());
        app.on_key(Key::Down);
        app.on_key(Key::Down);
        app.on_key(Key::Enter);
        app.on_key(Key::Char(' '));
        assert_eq!(app.section, 2);
        app.on_key(Key::Esc);
        assert_eq!(app.focus, Focus::Menu);
        assert!(app.checked[2][0]);
        assert!(!app.quit);
        app.on_key(Key::Char('q'));
        assert!(app.quit);
    }

    #[test]
    fn draws_at_any_size() {
        let mut app = App::new(PathBuf::new(), Vec::new());
        app.on_key(Key::Enter);
        app.cleanup.rows = vec![crate::cleanup::Row {
            folder: Folder::new("a/node_modules".into(), crate::scan::Group::Node),
            checked: true,
        }];
        for width in 0..90 {
            for height in 0..20 {
                ui::draw(&app, width, height);
            }
        }
    }
}
