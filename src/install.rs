use std::path::Path;
use std::{env, fs, io};

use crate::win;

const EXE: &str = "devhelper.exe";
const COMMANDS: [&str; 2] = ["devhelp.cmd", "dh.cmd"];
const SHIM: &str = "@\"%~dp0devhelper.exe\" %*\r\n";

pub fn message() -> Option<String> {
    match install() {
        Ok(added) => {
            added.then(|| "Команды devhelp и dh добавлены, откройте новый терминал".into())
        }
        Err(error) => Some(format!("Не удалось добавить команды: {error}")),
    }
}

fn install() -> io::Result<bool> {
    let local = env::var_os("LOCALAPPDATA").ok_or_else(|| io::Error::other("нет LOCALAPPDATA"))?;
    let folder = Path::new(&local).join("devhelper");
    fs::create_dir_all(&folder)?;

    let exe = folder.join(EXE);
    if !exe.exists() {
        fs::copy(env::current_exe()?, exe)?;
    }
    COMMANDS
        .iter()
        .try_for_each(|command| fs::write(folder.join(command), SHIM))?;
    add_to_path(&folder.to_string_lossy())
}

fn add_to_path(folder: &str) -> io::Result<bool> {
    let (path, kind) = win::user_variable("Path")?.unwrap_or((String::new(), win::REG_EXPAND_SZ));
    let Some(new_path) = with_entry(&path, folder) else {
        return Ok(false);
    };
    win::set_user_variable("Path", &new_path, kind)?;
    win::announce_environment_change();
    Ok(true)
}

fn with_entry(path: &str, folder: &str) -> Option<String> {
    let normalize = |entry: &str| entry.trim_end_matches('\\').to_lowercase();
    let present = path
        .split(';')
        .any(|entry| normalize(entry) == normalize(folder));
    let entries = [path.trim_end_matches(';'), folder];
    (!present).then(|| {
        let filled: Vec<_> = entries.into_iter().filter(|e| !e.is_empty()).collect();
        filled.join(";")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_folder_once() {
        assert_eq!(with_entry("", r"C:\dh"), Some(r"C:\dh".into()));
        assert_eq!(with_entry(r"C:\a;", r"C:\dh"), Some(r"C:\a;C:\dh".into()));
        assert_eq!(with_entry(r"C:\a;c:\DH\", r"C:\dh"), None);
    }
}
