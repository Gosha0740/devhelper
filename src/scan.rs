use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, SystemTime};
use std::{fs, iter, thread};

use crate::rules::{Installed, junk};

const PROGRESS_STEP: usize = 100;
const RECENT: Duration = Duration::from_secs(7 * 86_400);
const RECENT_WARNING: &str = "project changed in the last 7 days";
const RECYCLED_WARNING: &str = "already deleted: empty the Recycle Bin";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group {
    Node,
    Rust,
    Python,
    Go,
    Java,
    DotNet,
    Php,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Node => "Node.js",
            Group::Rust => "Rust",
            Group::Python => "Python",
            Group::Go => "Go",
            Group::Java => "Java",
            Group::DotNet => ".NET",
            Group::Php => "PHP",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Folder {
    pub path: PathBuf,
    pub group: Group,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub warning: Option<&'static str>,
}

impl Folder {
    pub fn new(path: PathBuf, group: Group) -> Self {
        Folder {
            path,
            group,
            size: 0,
            modified: None,
            warning: None,
        }
    }
}

pub enum Event {
    Visited(usize),
    Found(Folder),
    Done,
}

struct Job {
    folder: Folder,
    project: Option<PathBuf>,
}

pub fn start(root: PathBuf, caches: Vec<Folder>) -> Receiver<Event> {
    let (events, receiver) = mpsc::channel();
    thread::spawn(move || {
        let (jobs, queue) = mpsc::channel::<Job>();
        let queue = Mutex::new(queue);
        let workers = thread::available_parallelism().map_or(1, usize::from);
        thread::scope(|scope| {
            (0..workers).for_each(|_| {
                scope.spawn(|| {
                    iter::from_fn(|| queue.lock().ok()?.recv().ok()).for_each(|job| {
                        let _ = events.send(Event::Found(measure(job)));
                    });
                });
            });
            caches.iter().for_each(|cache| {
                let folder = cache.clone();
                let _ = jobs.send(Job {
                    folder,
                    project: None,
                });
            });
            walk(&root, &caches, &events, jobs);
        });
        let _ = events.send(Event::Done);
    });
    receiver
}

fn walk(root: &Path, caches: &[Folder], events: &Sender<Event>, jobs: Sender<Job>) {
    let mut pending = vec![root.to_path_buf()];
    let mut visited = 0;
    let installed = Installed::detect();
    while let Some(parent) = pending.pop() {
        visited += 1;
        if visited % PROGRESS_STEP == 0 && events.send(Event::Visited(visited)).is_err() {
            return;
        }
        for (path, name) in subfolders(&parent) {
            if installed.contains(&path) || caches.iter().any(|cache| cache.path == path) {
                continue;
            }
            if let Some(folder) = junk(&path, &name) {
                let project = Some(parent.clone());
                let _ = jobs.send(Job { folder, project });
            } else if !is_skipped(&name) {
                pending.push(path);
            }
        }
    }
}

fn measure(Job { folder, project }: Job) -> Folder {
    let modified = project.as_deref().and_then(last_change);
    let recycled = folder
        .path
        .components()
        .any(|part| part.as_os_str().eq_ignore_ascii_case("$Recycle.Bin"));
    let recent = modified.is_some_and(|time| time.elapsed().map_or(true, |age| age < RECENT));
    Folder {
        size: size(&folder.path),
        modified,
        warning: recycled
            .then_some(RECYCLED_WARNING)
            .or(folder.warning)
            .or(recent.then_some(RECENT_WARNING)),
        ..folder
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
                true if is_skipped(&name) || junk(&entry.path(), &name).is_some() => None,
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
            "go/pkg/node_modules/f.js",
        ];
        files.iter().for_each(|file| {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "1234").unwrap();
            touch(&path, 40);
        });
        root
    }

    pub fn touch(file: &Path, days_ago: u64) {
        let time = SystemTime::now() - Duration::from_secs(days_ago * 86_400);
        fs::File::options()
            .write(true)
            .open(file)
            .and_then(|file| file.set_modified(time))
            .unwrap();
    }

    fn find(root: &Path, caches: Vec<Folder>) -> Vec<Folder> {
        let mut folders: Vec<Folder> = start(root.to_path_buf(), caches)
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
        let cache = Folder::new(root.join("go"), Group::Go);
        let found = find(&root, vec![cache]);
        assert_eq!(found.len(), 4);
        let found: Vec<&Folder> = found.iter().filter(|f| f.group != Group::Go).collect();
        assert_eq!(found[0].path, root.join("program").join("node_modules"));
        assert!(found[0].warning.is_some());
        assert_eq!(found[0].modified, None);
        assert_eq!(found[1].path, root.join("tool").join("target"));
        assert_eq!(found[1].warning, None);
        assert_eq!(found[2].path, root.join("web").join("node_modules"));
        assert_eq!(found[2].warning, None);
        assert!(found[2].modified.is_some());
        assert_eq!(found[2].size, 4);
        fs::remove_dir_all(root).unwrap();
    }
}
