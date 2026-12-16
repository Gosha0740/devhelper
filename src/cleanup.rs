use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::{fs, thread};

use crate::scan::{self, Folder, Kind};
use crate::term::Key;

pub struct Row {
    pub folder: Folder,
    pub checked: bool,
}

pub enum State {
    Scanning(Receiver<Vec<Folder>>),
    Listed,
    Confirming,
    Deleting(Receiver<Vec<PathBuf>>),
}

pub struct Cleanup {
    pub kind: Kind,
    pub root: PathBuf,
    pub state: State,
    pub rows: Vec<Row>,
    pub item: usize,
    pub message: String,
}

impl Cleanup {
    pub fn new(kind: Kind, root: PathBuf) -> Self {
        let from = root.clone();
        let state = State::Scanning(in_background(move || scan::find(&from, kind)));
        Cleanup {
            kind,
            root,
            state,
            rows: Vec::new(),
            item: 0,
            message: String::new(),
        }
    }

    pub fn on_key(&mut self, key: Key) {
        match (&self.state, key) {
            (State::Listed, Key::Up | Key::Char('k')) => self.step(-1),
            (State::Listed, Key::Down | Key::Char('j')) => self.step(1),
            (State::Listed, Key::Enter | Key::Char(' ')) => {
                if let Some(row) = self.rows.get_mut(self.item) {
                    row.checked = !row.checked;
                }
            }
            (State::Listed, Key::Char('a' | 'ф')) => {
                let all = self.rows.iter().all(|row| row.checked);
                self.rows.iter_mut().for_each(|row| row.checked = !all);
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
            State::Scanning(folders) => {
                if let Ok(folders) = folders.try_recv() {
                    self.rows = folders
                        .into_iter()
                        .map(|folder| Row {
                            folder,
                            checked: false,
                        })
                        .collect();
                    self.state = State::Listed;
                }
            }
            State::Deleting(deleted) => {
                if let Ok(deleted) = deleted.try_recv() {
                    self.finish(&deleted);
                }
            }
            _ => {}
        }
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
    use std::time::Duration;

    use super::*;
    use crate::scan::tests::sample;

    fn wait(cleanup: &mut Cleanup) {
        while !matches!(cleanup.state, State::Listed) {
            thread::sleep(Duration::from_millis(10));
            cleanup.tick();
        }
    }

    #[test]
    fn deletes_only_after_confirmation() {
        let root = sample("delete");
        let modules = root.join("web").join("node_modules");
        let mut cleanup = Cleanup::new(Kind::NodeModules, root.clone());
        wait(&mut cleanup);

        cleanup.on_key(Key::Char('a'));
        cleanup.on_key(Key::Char('d'));
        cleanup.on_key(Key::Esc);
        assert!(modules.exists());

        cleanup.on_key(Key::Char('d'));
        cleanup.on_key(Key::Char('y'));
        wait(&mut cleanup);
        assert!(!modules.exists());
        assert!(cleanup.rows.is_empty());
        assert_eq!(cleanup.message, "Freed 4 B");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(3 << 30), "3.0 GB");
    }
}
