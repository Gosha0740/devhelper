use std::path::{Path, PathBuf};
use std::{fs, thread};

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
}

#[derive(Debug)]
pub struct Folder {
    pub path: PathBuf,
    pub size: u64,
}

pub fn find(root: &Path, kind: Kind) -> Vec<Folder> {
    let mut folders = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(parent) = pending.pop() {
        for (path, name) in subfolders(&parent) {
            if kind.matches(&path, &name) {
                folders.push(Folder { path, size: 0 });
            } else if !is_skipped(&name) {
                pending.push(path);
            }
        }
    }
    measure(&mut folders);
    folders.sort_by_key(|folder| std::cmp::Reverse(folder.size));
    folders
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

fn measure(folders: &mut [Folder]) {
    let workers = thread::available_parallelism().map_or(1, usize::from);
    let chunk = folders.len().div_ceil(workers).max(1);
    thread::scope(|scope| {
        folders.chunks_mut(chunk).for_each(|chunk| {
            scope.spawn(|| {
                chunk
                    .iter_mut()
                    .for_each(|folder| folder.size = size(&folder.path));
            });
        });
    });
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

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("devhelper-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let files = [
            "web/node_modules/a/node_modules/b/index.js",
            "web/target/keep.txt",
            "tool/Cargo.toml",
            "tool/target/debug/tool.exe",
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

    #[test]
    fn finds_only_what_is_safe_to_delete() {
        let root = sample("find");
        let modules = find(&root, Kind::NodeModules);
        assert_eq!(modules.len(), 1);
        assert_eq!(modules[0].path, root.join("web").join("node_modules"));
        assert_eq!(modules[0].size, 4);

        let targets = find(&root, Kind::RustTarget);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].path, root.join("tool").join("target"));
        fs::remove_dir_all(root).unwrap();
    }
}
