use std::path::Path;
use std::process::Command;
use std::{env, fs, io};

use crate::win;

const EXE: &str = "devhelper.exe";
const COMMANDS: [&str; 2] = ["devhelp.cmd", "dh.cmd"];
const SHIM: &str = "@\"%~dp0devhelper.exe\" %*\r\n";
const ADD_TO_PATH: &str = r"
$ErrorActionPreference = 'Stop'
$key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
$path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
$folder = $env:DEVHELPER_FOLDER
if (($path -split ';' | ForEach-Object TrimEnd '\') -notcontains $folder) {
    $kind = 'ExpandString'
    if ($key.GetValueNames() -contains 'Path') { $kind = $key.GetValueKind('Path') }
    $key.SetValue('Path', (@($path.TrimEnd(';'), $folder) -ne '') -join ';', $kind)
    [Environment]::SetEnvironmentVariable('DEVHELPER_FOLDER', [NullString]::Value, 'User')
    'added'
}
";

pub fn run() -> io::Result<()> {
    install().map(drop)
}

pub fn message() -> Option<String> {
    match install() {
        Ok(added) => added.then(|| "Added the devhelp and dh commands, open a new terminal".into()),
        Err(error) => Some(format!("Could not add the commands: {error}")),
    }
}

fn install() -> io::Result<bool> {
    let local =
        env::var_os("LOCALAPPDATA").ok_or_else(|| io::Error::other("LOCALAPPDATA is not set"))?;
    let folder = Path::new(&local).join("devhelper");
    fs::create_dir_all(&folder)?;

    let exe = folder.join(EXE);
    if !exe.exists() {
        fs::copy(env::current_exe()?, exe)?;
    }
    COMMANDS
        .iter()
        .try_for_each(|command| fs::write(folder.join(command), SHIM))?;

    match env::var_os("PATH").is_some_and(|path| env::split_paths(&path).any(|p| p == folder)) {
        true => Ok(false),
        false => add_to_path(&folder),
    }
}

fn add_to_path(folder: &Path) -> io::Result<bool> {
    let output = Command::new(win::system32(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", ADD_TO_PATH])
        .env("DEVHELPER_FOLDER", folder)
        .output()?;
    match output.status.success() {
        true => Ok(output.stdout.starts_with(b"added")),
        false => Err(io::Error::other("PowerShell could not change PATH")),
    }
}
