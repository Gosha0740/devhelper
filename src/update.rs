use std::path::Path;
use std::process::Command;
use std::{env, fs, io};

use crate::{sha256, win};

const REPO: &str = "https://github.com/Gosha0740/devhelper";
const ASSET: &str = "devhelper.exe";
const SUMS: &str = "SHA256SUMS";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn message() -> Option<String> {
    match run() {
        Ok(tag) => tag.map(|tag| format!("Обновлено до {tag}, перезапустите программу")),
        Err(error) => Some(format!("Не удалось обновиться: {error}")),
    }
}

fn run() -> io::Result<Option<String>> {
    let exe = env::current_exe()?;
    let old = exe.with_extension("old");
    let _ = fs::remove_file(&old);

    let Some(tag) = latest_tag().filter(|tag| is_newer(tag, VERSION)) else {
        return Ok(None);
    };

    let new = exe.with_extension("new");
    let result = install(&tag, &exe, &new, &old);
    let _ = fs::remove_file(&new);
    result.map(|()| Some(tag))
}

fn install(tag: &str, exe: &Path, new: &Path, old: &Path) -> io::Result<()> {
    let base = format!("{REPO}/releases/download/{tag}");
    let sums = curl(&["--location", &format!("{base}/{SUMS}")])?;
    let expected = find_hash(&String::from_utf8_lossy(&sums), ASSET)
        .ok_or_else(|| io::Error::other("в релизе нет контрольной суммы"))?;

    curl(&[
        "--location".as_ref(),
        "-o".as_ref(),
        new.as_os_str(),
        format!("{base}/{ASSET}").as_ref(),
    ])?;
    (sha256::hex(&fs::read(new)?) == expected)
        .then_some(())
        .ok_or_else(|| io::Error::other("контрольная сумма не совпала"))?;

    fs::rename(exe, old)?;
    fs::rename(new, exe).inspect_err(|_| {
        let _ = fs::rename(old, exe);
    })
}

fn latest_tag() -> Option<String> {
    let url = format!("{REPO}/releases/latest");
    let out = curl(&["-o", "NUL", "-w", "%{redirect_url}", &url]).ok()?;
    let redirect = String::from_utf8(out).ok()?;
    let (_, tag) = redirect.trim().split_once("/releases/tag/")?;
    parse_version(tag).map(|_| tag.to_string())
}

fn curl<S: AsRef<std::ffi::OsStr>>(args: &[S]) -> io::Result<Vec<u8>> {
    let output = Command::new(win::system32("curl.exe"))
        .args(["--silent", "--fail", "--proto", "=https"])
        .args(["--connect-timeout", "10", "--max-time", "120"])
        .args(args)
        .output()?;
    match output.status.success() {
        true => Ok(output.stdout),
        false => Err(io::Error::other(format!("curl: {}", output.status))),
    }
}

fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut next = || parts.next()?.parse().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

fn is_newer(tag: &str, current: &str) -> bool {
    matches!((parse_version(tag), parse_version(current)), (Some(a), Some(b)) if a > b)
}

fn find_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.split_once(char::is_whitespace)?;
        (file.trim() == name && hash.len() == 64).then(|| hash.to_ascii_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.1.10", "0.1.9"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v1.0", "0.1.0"));
        assert!(!is_newer("мусор", "0.1.0"));
    }

    #[test]
    fn reads_sums() {
        let hash = "ab".repeat(32);
        let sums = format!("{hash}  {ASSET}\n");
        assert_eq!(find_hash(&sums, ASSET), Some(hash));
        assert_eq!(find_hash(&sums, "other.exe"), None);
    }
}
