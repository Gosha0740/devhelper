use std::cmp::Reverse;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use std::{fs, thread};

use crate::scan::{self, Event, Folder};
use crate::term::Key;

pub const OLD_DAYS: u64 = 30;

pub struct Row {
    pub folder: Folder,
    pub checked: bool,
}

pub enum State {
    Idle,
    Scanning(Receiver<Event>),
    Listed,
    Confirming,
    Deleting(Receiver<Vec<PathBuf>>),
}

pub struct Cleanup {
    pub root: PathBuf,
    caches: Vec<Folder>,
    pub state: State,
    pub rows: Vec<Row>,
    pub item: usize,
    pub message: String,
    pub visited: usize,
}

impl Cleanup {
    pub fn new(root: PathBuf, caches: Vec<Folder>) -> Self {
        Cleanup {
            root,
            caches,
            state: State::Idle,
            rows: Vec::new(),
            item: 0,
            message: String::new(),
            visited: 0,
        }
    }

    pub fn start(&mut self) {
        if let State::Idle = self.state {
            let events = scan::start(self.root.clone(), self.caches.clone());
            self.state = State::Scanning(events);
        }
    }

    pub fn on_key(&mut self, key: Key) {
        match (&self.state, key) {
            (State::Listed | State::Scanning(_), Key::Up | Key::Char('k')) => self.step(-1),
            (State::Listed | State::Scanning(_), Key::Down | Key::Char('j')) => self.step(1),
            (State::Listed | State::Scanning(_), Key::Enter | Key::Char(' ')) => {
                if let Some(row) = self.rows.get_mut(self.item) {
                    row.checked = !row.checked;
                }
            }
            (State::Listed, Key::Char('a' | 'ф')) => self.toggle(|_| true),
            (State::Listed, Key::Char('g' | 'п')) => {
                if let Some(group) = self.rows.get(self.item).map(|row| row.folder.group) {
                    self.toggle(|folder| folder.group == group);
                }
            }
            (State::Listed, Key::Char('r' | 'к')) => {
                *self = Cleanup::new(self.root.clone(), std::mem::take(&mut self.caches));
                self.start();
            }
            (State::Listed, Key::Char('o' | 'щ')) => {
                self.rows.iter_mut().for_each(|row| {
                    let old = age_days(&row.folder).is_some_and(|days| days >= OLD_DAYS);
                    row.checked = old && row.folder.warning.is_none();
                });
            }
            (State::Listed, Key::Char('d' | 'в')) if self.checked().next().is_some() => {
                self.state = State::Confirming;
            }
            (State::Confirming, Key::Char('y' | 'н')) => self.delete(),
            (State::Confirming, _) => self.state = State::Listed,
            _ => {}
        }
    }

    pub fn tick(&mut self) {
        match &self.state {
            State::Scanning(events) => {
                let events: Vec<Event> = events.try_iter().collect();
                events.into_iter().for_each(|event| self.apply(event));
            }
            State::Deleting(deleted) => {
                if let Ok(deleted) = deleted.try_recv() {
                    self.finish(&deleted);
                }
            }
            _ => {}
        }
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::Visited(visited) => self.visited = visited,
            Event::Found(folder) => self.insert(folder),
            Event::Done => self.state = State::Listed,
        }
    }

    fn insert(&mut self, folder: Folder) {
        let order = |folder: &Folder| (folder.group, Reverse(folder.size));
        let position = self
            .rows
            .partition_point(|row| order(&row.folder) <= order(&folder));
        if self.item > 0 && position <= self.item {
            self.item += 1;
        }
        self.rows.insert(
            position,
            Row {
                folder,
                checked: false,
            },
        );
    }

    fn toggle(&mut self, wanted: impl Fn(&Folder) -> bool) {
        let safe = |folder: &Folder| folder.warning.is_none() && wanted(folder);
        let all = self
            .rows
            .iter()
            .filter(|row| safe(&row.folder))
            .all(|row| row.checked);
        self.rows.iter_mut().for_each(|row| match all {
            true if wanted(&row.folder) => row.checked = false,
            false if safe(&row.folder) => row.checked = true,
            _ => {}
        });
    }

    pub fn is_deleting(&self) -> bool {
        matches!(self.state, State::Deleting(_))
    }

    pub fn checked(&self) -> impl Iterator<Item = &Folder> {
        self.rows
            .iter()
            .filter(|row| row.checked)
            .map(|row| &row.folder)
    }

    fn step(&mut self, delta: isize) {
        let len = self.rows.len().max(1) as isize;
        self.item = (self.item as isize + delta).rem_euclid(len) as usize;
    }

    fn delete(&mut self) {
        let paths: Vec<PathBuf> = self.checked().map(|folder| folder.path.clone()).collect();
        self.state = State::Deleting(in_background(move || {
            paths
                .into_iter()
                .filter(|path| fs::remove_dir_all(path).is_ok())
                .collect()
        }));
    }

    fn finish(&mut self, deleted: &[PathBuf]) {
        let failed = self.checked().count() - deleted.len();
        let freed: u64 = self
            .checked()
            .filter(|folder| deleted.contains(&folder.path))
            .map(|folder| folder.size)
            .sum();
        self.rows.retain(|row| !deleted.contains(&row.folder.path));
        self.item = self.item.min(self.rows.len().saturating_sub(1));
        self.message = match failed {
            0 => format!("Freed {}", human_size(freed)),
            _ => format!(
                "Freed {}, could not delete {failed} (in use?)",
                human_size(freed)
            ),
        };
        self.state = State::Listed;
    }
}

pub fn age_days(folder: &Folder) -> Option<u64> {
    let age = folder.modified?.elapsed().unwrap_or(Duration::ZERO);
    Some(age.as_secs() / 86_400)
}

pub fn human_size(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let unit = (bytes.max(1).ilog2() / 10).min(4) as usize;
    let value = bytes as f64 / (1u64 << (unit * 10)) as f64;
    let decimals = usize::from(unit > 0);
    format!("{value:.decimals$} {}", units[unit])
}

fn in_background<T: Send + 'static>(task: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(task());
    });
    receiver
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::tests::{sample, touch};

    fn wait(cleanup: &mut Cleanup) {
        cleanup.start();
        while !matches!(cleanup.state, State::Listed) {
            thread::sleep(Duration::from_millis(10));
            cleanup.tick();
        }
    }

    #[test]
    fn deletes_only_after_confirmation() {
        let root = sample("delete");
        let modules = root.join("web").join("node_modules");
        let mut cleanup = Cleanup::new(root.clone(), Vec::new());
        wait(&mut cleanup);

        cleanup.on_key(Key::Char('a'));
        cleanup.on_key(Key::Char('d'));
        cleanup.on_key(Key::Esc);
        assert!(modules.exists());

        cleanup.on_key(Key::Char('d'));
        cleanup.on_key(Key::Char('y'));
        wait(&mut cleanup);
        assert!(!modules.exists());
        assert!(root.join("program").join("node_modules").exists());
        assert!(!root.join("tool").join("target").exists());
        assert_eq!(cleanup.rows.len(), 2);
        assert_eq!(cleanup.message, "Freed 8 B");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn selects_only_old_projects() {
        let root = sample("old");
        touch(&root.join("tool").join("Cargo.toml"), 10);
        let mut cleanup = Cleanup::new(root.clone(), Vec::new());
        wait(&mut cleanup);

        cleanup.on_key(Key::Char('o'));
        let checked: Vec<&Folder> = cleanup.checked().collect();
        assert_eq!(checked.len(), 1);
        assert_eq!(checked[0].path, root.join("web").join("node_modules"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn never_checks_fresh_projects_in_bulk() {
        let root = sample("fresh");
        touch(&root.join("tool").join("Cargo.toml"), 1);
        let mut cleanup = Cleanup::new(root.clone(), Vec::new());
        wait(&mut cleanup);

        cleanup.on_key(Key::Char('a'));
        let checked: Vec<&Folder> = cleanup.checked().collect();
        assert_eq!(checked.len(), 1);
        assert_eq!(checked[0].path, root.join("web").join("node_modules"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(3 << 30), "3.0 GB");
    }
}
