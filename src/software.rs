use std::ffi::{OsStr, OsString};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::{env, thread};

use crate::catalog::{CATALOG, Detect};
use crate::term::Key;
use crate::win;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const LOOKUPS_AT_ONCE: usize = 6;
const READ_PATH: &str = "[Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')";
const EXTENSIONS: [&str; 3] = ["exe", "cmd", "bat"];
const UNINSTALL_KEYS: [&str; 3] = [
    r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
];

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Checking,
    Installed(String),
    Missing,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Install,
    Upgrade,
}

impl Action {
    pub fn verb(self) -> &'static str {
        match self {
            Action::Install => "install",
            Action::Upgrade => "upgrade",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Request {
    pub action: Action,
    pub index: usize,
}

impl Request {
    pub fn package(self) -> &'static str {
        CATALOG[self.index].package.unwrap_or_default()
    }

    pub fn run(self) -> std::io::Result<()> {
        let winget = locate("winget", &env::var_os("PATH").unwrap_or_default());
        let winget = winget.ok_or_else(|| std::io::Error::other("winget is not installed"))?;
        let status = Command::new(winget)
            .args([self.action.verb(), "--exact", "--id", self.package()])
            .args(["--source", "winget"])
            .status()?;
        match status.success() {
            true => Ok(()),
            false => Err(std::io::Error::other(format!("winget: {status}"))),
        }
    }
}

pub enum Report {
    Status(usize, Status),
    Latest(usize, Option<String>),
}

pub struct Software {
    pub statuses: Vec<Status>,
    pub latest: Vec<Option<String>>,
    pub lookups: usize,
    pub item: usize,
    pub show_missing: bool,
    pub confirming: Option<Request>,
    accepted: Option<Request>,
    path_changed: bool,
    results: Option<Receiver<Report>>,
}

impl Software {
    pub fn new() -> Self {
        Software {
            statuses: vec![Status::Checking; CATALOG.len()],
            latest: vec![None; CATALOG.len()],
            lookups: 0,
            item: 0,
            show_missing: false,
            confirming: None,
            accepted: None,
            path_changed: false,
            results: None,
        }
    }

    pub fn start(&mut self) {
        if !self.is_started() {
            self.scan();
        }
    }

    pub fn is_started(&self) -> bool {
        self.results.is_some()
    }

    fn scan(&mut self) {
        let (sender, receiver) = mpsc::channel();
        self.statuses.fill(Status::Checking);
        self.results = Some(receiver);
        self.latest.fill(None);
        self.lookups = CATALOG.iter().filter(|tool| tool.package.is_some()).count();
        look_up_latest(&sender);
        let apps = sender.clone();
        thread::spawn(move || find_apps(&apps));
        let path_changed = self.path_changed;
        thread::spawn(move || ask_commands(&sender, &search_path(path_changed)));
    }

    pub fn tick(&mut self) {
        let results = self.results.iter().flat_map(Receiver::try_iter);
        results.for_each(|report| match report {
            Report::Status(index, status) => self.statuses[index] = status,
            Report::Latest(index, version) => {
                self.latest[index] = version;
                self.lookups = self.lookups.saturating_sub(1);
            }
        });
    }

    pub fn update_of(&self, index: usize) -> Option<&str> {
        let Status::Installed(installed) = &self.statuses[index] else {
            return None;
        };
        self.latest[index]
            .as_deref()
            .filter(|latest| is_newer(latest, installed))
    }

    pub fn rescan_after_install(&mut self) {
        self.path_changed = true;
        self.scan();
    }

    pub fn take_request(&mut self) -> Option<Request> {
        self.accepted.take()
    }

    pub fn request_for(&self, index: usize) -> Option<Request> {
        CATALOG[index].package?;
        let missing = self.statuses[index] == Status::Missing && self.latest[index].is_some();
        let action = match (missing, self.update_of(index)) {
            (true, _) => Action::Install,
            (false, Some(_)) => Action::Upgrade,
            (false, None) => return None,
        };
        Some(Request { action, index })
    }

    pub fn on_key(&mut self, key: Key) {
        if let Some(request) = self.confirming.take() {
            if let Key::Char('y' | 'н') = key {
                self.accepted = Some(request);
            }
            return;
        }
        match key {
            Key::Enter | Key::Char(' ') => {
                let index = self.visible().get(self.item).copied();
                self.confirming = index.and_then(|index| self.request_for(index));
            }
            Key::Up | Key::Char('k') => self.step(-1),
            Key::Down | Key::Char('j') => self.step(1),
            Key::Char('m' | 'ь') => {
                self.show_missing = !self.show_missing;
                self.item = 0;
            }
            Key::Char('r' | 'к') => self.scan(),
            _ => {}
        }
    }

    pub fn visible(&self) -> Vec<usize> {
        let shown = |status: &Status| match status {
            Status::Installed(_) => true,
            Status::Missing => self.show_missing,
            Status::Checking => false,
        };
        (0..self.statuses.len())
            .filter(|&index| shown(&self.statuses[index]))
            .collect()
    }

    pub fn checking(&self) -> usize {
        self.statuses
            .iter()
            .filter(|status| **status == Status::Checking)
            .count()
    }

    fn step(&mut self, delta: isize) {
        let len = self.visible().len().max(1) as isize;
        self.item = (self.item as isize + delta).rem_euclid(len) as usize;
    }
}

fn search_path(path_changed: bool) -> OsString {
    let inherited = env::var_os("PATH").unwrap_or_default();
    let fresh = path_changed.then(read_registry_path).flatten();
    let folders = env::split_paths(&inherited).chain(fresh.iter().flat_map(env::split_paths));
    env::join_paths(folders).unwrap_or(inherited)
}

fn read_registry_path() -> Option<OsString> {
    let output = Command::new(win::system32(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", READ_PATH])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&output.stdout).trim().into())
}

fn ask_commands(sender: &Sender<Report>, path: &OsStr) {
    CATALOG.iter().enumerate().for_each(|(index, tool)| {
        if let Detect::Command(command, arg) = tool.detect {
            let (sender, path) = (sender.clone(), path.to_os_string());
            thread::spawn(move || {
                let status =
                    version_of(command, arg, &path).map_or(Status::Missing, Status::Installed);
                let _ = sender.send(Report::Status(index, status));
            });
        }
    });
}

fn find_apps(sender: &Sender<Report>) {
    let apps: Vec<(String, String)> = UNINSTALL_KEYS
        .iter()
        .flat_map(|key| installed_apps(key))
        .collect();
    CATALOG.iter().enumerate().for_each(|(index, tool)| {
        if let Detect::App(prefix) = tool.detect {
            let found = apps.iter().find(|(name, _)| name.starts_with(prefix));
            let status = found.map_or(Status::Missing, |(_, version)| {
                Status::Installed(version.clone())
            });
            let _ = sender.send(Report::Status(index, status));
        }
    });
}

fn look_up_latest(sender: &Sender<Report>) {
    let packages = CATALOG
        .iter()
        .enumerate()
        .filter_map(|(index, tool)| Some((index, tool.package?)));
    let queue = Arc::new(Mutex::new(packages.collect::<Vec<_>>().into_iter()));
    (0..LOOKUPS_AT_ONCE).for_each(|_| {
        let (queue, sender) = (queue.clone(), sender.clone());
        thread::spawn(move || {
            let next = || queue.lock().ok()?.next();
            std::iter::from_fn(next)
                .map(|(index, package)| Report::Latest(index, latest_version(package)))
                .try_for_each(|report| sender.send(report))
        });
    });
}

fn latest_version(package: &str) -> Option<String> {
    let path = env::var_os("PATH")?;
    let output = Command::new(locate("winget", &path)?)
        .args(["show", "--versions", "--exact", "--id", package])
        .args(["--source", "winget", "--disable-interactivity"])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    first_row(&String::from_utf8_lossy(&output.stdout))
}

fn first_row(table: &str) -> Option<String> {
    let mut lines = table.lines().map(str::trim);
    lines.find(|line| line.starts_with("---"))?;
    lines.next().filter(|row| !row.is_empty()).map(String::from)
}

fn is_newer(latest: &str, installed: &str) -> bool {
    let numbers = |version: &str| -> Vec<u64> {
        version
            .split('.')
            .map_while(|part| part.parse().ok())
            .collect()
    };
    let (latest, installed) = (numbers(latest), numbers(installed));
    let shared = latest.len().min(installed.len()).min(3);
    latest[..shared] > installed[..shared]
}

fn locate(command: &str, path: &OsStr) -> Option<PathBuf> {
    env::split_paths(path)
        .filter(|folder| folder.is_absolute())
        .flat_map(|folder| {
            EXTENSIONS
                .iter()
                .map(move |extension| folder.join(format!("{command}.{extension}")))
        })
        .find(|file| file.is_file())
}

fn version_of(command: &str, arg: &str, path: &OsStr) -> Option<String> {
    let output = Command::new(locate(command, path)?)
        .env("PATH", path)
        .args(arg.split(' '))
        .current_dir(env::temp_dir())
        .env("COREPACK_ENABLE_DOWNLOAD_PROMPT", "0")
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let text = [output.stdout, output.stderr].concat();
    Some(parse_version(&String::from_utf8_lossy(&text)).unwrap_or_default())
}

fn parse_version(text: &str) -> Option<String> {
    text.split_whitespace().find_map(|word| {
        let digits = word.trim_start_matches(|c: char| !c.is_ascii_digit());
        let end = digits
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(digits.len());
        let version = digits[..end].trim_end_matches('.');
        version.contains('.').then(|| version.to_string())
    })
}

fn installed_apps(key: &str) -> Vec<(String, String)> {
    let output = Command::new(win::system32("reg.exe"))
        .args(["query", key, "/s"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    output.map_or_else(
        |_| Vec::new(),
        |output| parse_apps(&String::from_utf8_lossy(&output.stdout)),
    )
}

fn parse_apps(listing: &str) -> Vec<(String, String)> {
    let mut apps = Vec::new();
    let mut name = None;
    let mut version = String::new();
    listing.lines().chain(["HKEY"]).for_each(|line| {
        if line.starts_with("HKEY") {
            let version = std::mem::take(&mut version);
            apps.extend(name.take().map(|name| (name, version)));
        } else if let Some((field, value)) = line.split_once("REG_SZ") {
            match field.trim() {
                "DisplayName" => name = Some(value.trim().to_string()),
                "DisplayVersion" => version = value.trim().to_string(),
                _ => {}
            }
        }
    });
    apps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions() {
        let version = |text| parse_version(text);
        assert_eq!(
            version("git version 2.47.1.windows.1"),
            Some("2.47.1".into())
        );
        assert_eq!(
            version("go version go1.25.3 windows/amd64"),
            Some("1.25.3".into())
        );
        assert_eq!(
            version("openjdk version \"21.0.2\" 2024"),
            Some("21.0.2".into())
        );
        assert_eq!(version("v22.3.0"), Some("22.3.0".into()));
        assert_eq!(version("gcc.exe (MinGW) 13.2.0"), Some("13.2.0".into()));
        assert_eq!(version("no numbers here"), None);
    }

    #[test]
    fn reads_the_uninstall_list() {
        let listing = "HKEY_LOCAL_MACHINE\\a\r\n    DisplayName    REG_SZ    Postman 11\r\n    DisplayVersion    REG_SZ    11.1\r\nHKEY_LOCAL_MACHINE\\b\r\n    DisplayName    REG_SZ    PuTTY\r\n";
        let apps = parse_apps(listing);
        assert_eq!(apps[0], ("Postman 11".into(), "11.1".into()));
        assert_eq!(apps[1], ("PuTTY".into(), String::new()));
    }

    #[test]
    fn compares_with_the_latest() {
        let table = "Found Git [Git.Git]\r\nVersion\r\n-------\r\n2.57.0\r\n2.56.1\r\n";
        assert_eq!(first_row(table), Some("2.57.0".into()));
        assert!(is_newer("2.57.0", "2.56.1"));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(!is_newer("2.56.1.2", "2.56.1"));
        assert!(!is_newer("9.1", "9.2"));
        assert!(!is_newer("unknown", "1.0"));
    }

    #[test]
    fn installs_only_after_confirmation() {
        let mut software = Software::new();
        software.statuses.fill(Status::Missing);
        software.latest[0] = Some("2.0".into());
        software.show_missing = true;
        software.on_key(Key::Enter);
        software.on_key(Key::Esc);
        assert_eq!(software.take_request(), None);

        software.on_key(Key::Enter);
        software.on_key(Key::Char('y'));
        let request = software.take_request().unwrap();
        assert_eq!(request.action, Action::Install);
        assert_eq!(request.index, 0);
    }

    #[test]
    fn hides_missing_until_asked() {
        let mut software = Software::new();
        software.statuses.fill(Status::Missing);
        software.statuses[0] = Status::Installed("1.0".into());
        assert_eq!(software.visible(), [0]);
        software.on_key(Key::Char('m'));
        assert_eq!(software.visible().len(), CATALOG.len());
    }
}
