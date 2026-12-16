use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::SystemTime;
use std::{fs, iter, thread};

const LOCK_FILES: [&str; 6] = [
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
    "bun.lockb",
];
const PROGRESS_STEP: usize = 100;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    NodeModules,
    RustTarget,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::NodeModules, Kind::RustTarget];

    pub const fn title(self) -> &'static str {
        match self {
            Kind::NodeModules => "node_modules folders",
            Kind::RustTarget => "Rust target folders",
        }
    }

    fn matches(self, folder: &Path, name: &str) -> bool {
        match self {
            Kind::NodeModules => name == "node_modules",
            Kind::RustTarget => name == "target" && folder.with_file_name("Cargo.toml").is_file(),
        }
    }

    fn is_risky(self, folder: &Path) -> bool {
        self == Kind::NodeModules
            && !LOCK_FILES
                .iter()
                .any(|lock| folder.with_file_name(lock).is_file())
    }
}

#[derive(Debug)]
pub struct Folder {
    pub path: PathBuf,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub risky: bool,
}

pub enum Event {
    Visited(usize),
    Found(Folder),
    Done,
}

pub fn start(root: PathBuf, kind: Kind) -> Receiver<Event> {
    let (events, receiver) = mpsc::channel();
    thread::spawn(move || {
        let (paths, queue) = mpsc::channel();
        let queue = Mutex::new(queue);
        let workers = thread::available_parallelism().map_or(1, usize::from);
        thread::scope(|scope| {
            (0..workers).for_each(|_| {
                scope.spawn(|| {
                    iter::from_fn(|| queue.lock().ok()?.recv().ok()).for_each(|path| {
                        let _ = events.send(Event::Found(describe(path, kind)));
                    });
                });
            });
            walk(&root, kind, &events, paths);
        });
        let _ = events.send(Event::Done);
    });
    receiver
}

fn walk(root: &Path, kind: Kind, events: &Sender<Event>, found: Sender<PathBuf>) {
    let mut pending = vec![root.to_path_buf()];
    let mut visited = 0;
    while let Some(parent) = pending.pop() {
        visited += 1;
        if visited % PROGRESS_STEP == 0 && events.send(Event::Visited(visited)).is_err() {
            return;
        }
        for (path, name) in subfolders(&parent) {
            if kind.matches(&path, &name) {
                let _ = found.send(path);
            } else if !is_skipped(&name) {
                pending.push(path);
            }
        }
    }
}

fn describe(path: PathBuf, kind: Kind) -> Folder {
    Folder {
        size: size(&path),
        modified: path.parent().and_then(last_change),
        risky: kind.is_risky(&path),
        path,
    }
}

fn subfolders(parent: &Path) -> impl Iterator<Item = (PathBuf, String)> {
    fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (entry.path(), name)
        })
}

fn is_skipped(name: &str) -> bool {
    name.starts_with('.') || name == "AppData" || name == "node_modules"
}

fn size(folder: &Path) -> u64 {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(data) if data.is_dir() => size(&entry.path()),
            Ok(data) => data.len(),
            Err(_) => 0,
        })
        .sum()
}

fn last_change(project: &Path) -> Option<SystemTime> {
    fs::read_dir(project)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let data = entry.metadata().ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            match data.is_dir() {
                true if is_skipped(&name) || name == "target" => None,
                true => last_change(&entry.path()),
                false => data.modified().ok(),
            }
        })
        .max()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("devhelper-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let files = [
            "web/package-lock.json",
            "web/node_modules/a/node_modules/b/index.js",
            "web/target/keep.txt",
            "tool/Cargo.toml",
            "tool/target/debug/tool.exe",
            "program/node_modules/e.js",
            ".cache/node_modules/c.js",
            "AppData/node_modules/d.js",
        ];
        files.iter().for_each(|file| {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "1234").unwrap();
        });
        root
    }

    fn find(root: &Path, kind: Kind) -> Vec<Folder> {
        let mut folders: Vec<Folder> = start(root.to_path_buf(), kind)
            .iter()
            .filter_map(|event| match event {
                Event::Found(folder) => Some(folder),
                _ => None,
            })
            .collect();
        folders.sort_by(|a, b| a.path.cmp(&b.path));
        folders
    }

    #[test]
    fn finds_only_what_is_safe_to_delete() {
        let root = sample("find");
        let modules = find(&root, Kind::NodeModules);
        assert_eq!(modules.len(), 2);
        assert_eq!(modules[0].path, root.join("program").join("node_modules"));
        assert!(modules[0].risky);
        assert_eq!(modules[0].modified, None);
        assert_eq!(modules[1].path, root.join("web").join("node_modules"));
        assert!(!modules[1].risky);
        assert!(modules[1].modified.is_some());
        assert_eq!(modules[1].size, 4);

        let targets = find(&root, Kind::RustTarget);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].path, root.join("tool").join("target"));
        assert!(!targets[0].risky);
        fs::remove_dir_all(root).unwrap();
    }
}
