use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::{env, thread};

use crate::catalog::{CATALOG, Detect};
use crate::term::Key;
use crate::win;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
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

pub struct Software {
    pub statuses: Vec<Status>,
    pub item: usize,
    pub show_missing: bool,
    results: Option<Receiver<(usize, Status)>>,
}

impl Software {
    pub fn new() -> Self {
        Software {
            statuses: vec![Status::Checking; CATALOG.len()],
            item: 0,
            show_missing: false,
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
        ask_commands(&sender);
        thread::spawn(move || find_apps(&sender));
    }

    pub fn tick(&mut self) {
        let results = self.results.iter().flat_map(Receiver::try_iter);
        results.for_each(|(index, status)| self.statuses[index] = status);
    }

    pub fn on_key(&mut self, key: Key) {
        match key {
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

fn ask_commands(sender: &Sender<(usize, Status)>) {
    CATALOG.iter().enumerate().for_each(|(index, tool)| {
        if let Detect::Command(command, arg) = tool.detect {
            let sender = sender.clone();
            thread::spawn(move || {
                let status = version_of(command, arg).map_or(Status::Missing, Status::Installed);
                let _ = sender.send((index, status));
            });
        }
    });
}

fn find_apps(sender: &Sender<(usize, Status)>) {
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
            let _ = sender.send((index, status));
        }
    });
}

fn locate(command: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .filter(|folder| folder.is_absolute())
        .flat_map(|folder| {
            EXTENSIONS
                .iter()
                .map(move |extension| folder.join(format!("{command}.{extension}")))
        })
        .find(|file| file.is_file())
}

fn version_of(command: &str, arg: &str) -> Option<String> {
    let output = Command::new(locate(command)?)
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
    fn hides_missing_until_asked() {
        let mut software = Software::new();
        software.statuses.fill(Status::Missing);
        software.statuses[0] = Status::Installed("1.0".into());
        assert_eq!(software.visible(), [0]);
        software.on_key(Key::Char('m'));
        assert_eq!(software.visible().len(), CATALOG.len());
    }
}
