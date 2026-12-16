use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::{env, fs, io, thread};

const REPO: &str = "https://github.com/Gosha0740/devhelper";
const ASSET: &str = "devhelper.exe";
const SUMS: &str = "SHA256SUMS";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn start() -> Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    if !cfg!(debug_assertions) {
        thread::spawn(move || {
            let message = match run() {
                Ok(Some(tag)) => format!("Обновлено до {tag}, перезапустите программу"),
                Ok(None) => return,
                Err(error) => format!("Не удалось обновиться: {error}"),
            };
            let _ = sender.send(message);
        });
    }
    receiver
}

fn run() -> io::Result<Option<String>> {
    let exe = env::current_exe()?;
    let old = exe.with_extension("old");
    let _ = fs::remove_file(&old);

    let Some(tag) = latest_tag() else {
        return Ok(None);
    };
    if !is_newer(&tag, VERSION) {
        return Ok(None);
    }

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
    if sha256(&fs::read(new)?)? != expected {
        return Err(io::Error::other("контрольная сумма не совпала"));
    }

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
    let root = env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let output = Command::new(PathBuf::from(root).join(r"System32\curl.exe"))
        .args(["--silent", "--fail", "--proto", "=https"])
        .args(["--connect-timeout", "10", "--max-time", "120"])
        .args(args)
        .output()?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(io::Error::other(format!("curl: {}", output.status)))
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

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptHash(
        algorithm: *mut c_void,
        secret: *const u8,
        secret_len: u32,
        input: *const u8,
        input_len: u32,
        output: *mut u8,
        output_len: u32,
    ) -> i32;
}

fn sha256(data: &[u8]) -> io::Result<String> {
    let algorithm = 0x41 as *mut c_void;
    let length = u32::try_from(data.len()).map_err(io::Error::other)?;
    let mut hash = [0u8; 32];
    let status = unsafe {
        BCryptHash(
            algorithm,
            std::ptr::null(),
            0,
            data.as_ptr(),
            length,
            hash.as_mut_ptr(),
            32,
        )
    };
    if status != 0 {
        return Err(io::Error::other(format!("BCryptHash: {status:#x}")));
    }
    Ok(hash.iter().map(|byte| format!("{byte:02x}")).collect())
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
    fn hashes_and_reads_sums() {
        let hash = sha256(b"abc").unwrap();
        assert_eq!(
            hash,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let sums = format!("{hash}  {ASSET}\n");
        assert_eq!(find_hash(&sums, ASSET), Some(hash));
        assert_eq!(find_hash(&sums, "other.exe"), None);
    }
}
