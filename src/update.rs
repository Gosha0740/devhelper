use std::path::Path;
use std::process::{self, Command};
use std::time::Duration;
use std::{env, fs, io, thread};

use crate::{progress, sha256, term, win};

const REPO: &str = "https://github.com/Gosha0740/devhelper";
const ASSET: &str = "devhelper.exe";
const SUMS: &str = "SHA256SUMS";
const RESTARTED: &str = "DEVHELPER_UPDATED";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn before_start() -> Option<String> {
    let exe = env::current_exe().ok()?;
    let old = exe.with_extension("old");
    let _ = fs::remove_file(&old);
    if env::var_os(RESTARTED).is_some() {
        return None;
    }

    let tag = latest_tag().filter(|tag| is_newer(tag, VERSION))?;
    term::enable_colors();
    progress::title(VERSION, &tag);
    let new = exe.with_extension("new");
    let result = install(&tag, &exe, &new, &old).and_then(|()| restart(&exe));
    let _ = fs::remove_file(&new);
    result.err().map(|error| format!("Update failed: {error}"))
}

fn restart(exe: &Path) -> io::Result<()> {
    progress::success("Updated, starting...");
    let status = Command::new(exe)
        .args(env::args_os().skip(1))
        .env(RESTARTED, "1")
        .status()?;
    process::exit(status.code().unwrap_or(1))
}

fn install(tag: &str, exe: &Path, new: &Path, old: &Path) -> io::Result<()> {
    let base = format!("{REPO}/releases/download/{tag}");
    let sums = curl(&["--location", &format!("{base}/{SUMS}")])?;
    let expected = find_hash(&String::from_utf8_lossy(&sums), ASSET)
        .ok_or_else(|| io::Error::other("release has no checksum"))?;

    download(&format!("{base}/{ASSET}"), new)?;
    (sha256::hex(&fs::read(new)?) == expected)
        .then_some(())
        .ok_or_else(|| io::Error::other("checksum mismatch"))?;

    fs::rename(exe, old)?;
    fs::rename(new, exe).inspect_err(|_| {
        let _ = fs::rename(old, exe);
    })
}

fn latest_tag() -> Option<String> {
    let url = format!("{REPO}/releases/latest");
    let out = curl(&[
        "--max-time",
        "5",
        "-o",
        "NUL",
        "-w",
        "%{redirect_url}",
        &url,
    ])
    .ok()?;
    let redirect = String::from_utf8(out).ok()?;
    let (_, tag) = redirect.trim().split_once("/releases/tag/")?;
    parse_version(tag).map(|_| tag.to_string())
}

fn curl_command() -> Command {
    let mut command = Command::new(win::system32("curl.exe"));
    command.args(["--fail", "--proto", "=https"]).args([
        "--connect-timeout",
        "5",
        "--max-time",
        "120",
    ]);
    command
}

fn curl(args: &[&str]) -> io::Result<Vec<u8>> {
    let output = curl_command().arg("--silent").args(args).output()?;
    match output.status.success() {
        true => Ok(output.stdout),
        false => Err(io::Error::other(format!("curl: {}", output.status))),
    }
}

fn download(url: &str, to: &Path) -> io::Result<()> {
    let total = size_of(url).unwrap_or(0);
    let mut curl = curl_command()
        .args(["--silent", "--location", "-o"])
        .arg(to)
        .arg(url)
        .spawn()?;
    let status = loop {
        if let Some(status) = curl.try_wait()? {
            break status;
        }
        progress::bar(fs::metadata(to).map_or(0, |file| file.len()), total);
        thread::sleep(Duration::from_millis(50));
    };
    if !status.success() {
        return Err(io::Error::other(format!("curl: {status}")));
    }
    let done = fs::metadata(to)?.len();
    progress::bar(done, done);
    Ok(())
}

fn size_of(url: &str) -> Option<u64> {
    let headers = curl(&["--location", "--head", url]).ok()?;
    content_length(&String::from_utf8_lossy(&headers))
}

fn content_length(headers: &str) -> Option<u64> {
    headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .filter_map(|(_, value)| value.trim().parse().ok())
        .next_back()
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
        assert!(!is_newer("junk", "0.1.0"));
    }

    #[test]
    fn reads_the_size_after_redirects() {
        let headers = "Content-Length: 0\r\nLocation: x\r\n\r\ncontent-length: 727552\r\n";
        assert_eq!(content_length(headers), Some(727_552));
        assert_eq!(content_length("Server: x"), None);
    }

    #[test]
    fn reads_sums() {
        let hash = "ab".repeat(32);
        let sums = format!("{hash}  {ASSET}\n");
        assert_eq!(find_hash(&sums, ASSET), Some(hash));
        assert_eq!(find_hash(&sums, "other.exe"), None);
    }
}
