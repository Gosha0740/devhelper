use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::{env, fs};

use crate::scan::{Folder, Group};

enum Proof {
    Name,
    Beside(&'static [&'static str]),
    Inside(&'static str),
}

struct Rule {
    folder: &'static str,
    group: Group,
    proof: Proof,
    restored_by: &'static [&'static str],
    warning: &'static str,
}

const fn rule(folder: &'static str, group: Group, proof: Proof) -> Rule {
    Rule {
        folder,
        group,
        proof,
        restored_by: &[],
        warning: "",
    }
}

const LOCK_FILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
    "bun.lockb",
];
const PYTHON_MANIFESTS: &[&str] = &["requirements.txt", "pyproject.toml", "Pipfile", "setup.py"];
const NPM: Proof = Proof::Beside(&["package.json"]);
const GRADLE: Proof = Proof::Beside(&["build.gradle", "build.gradle.kts"]);
const DOTNET: Proof = Proof::Beside(&["*.csproj", "*.fsproj", "*.vbproj"]);

const SYSTEM_FOLDERS: [&str; 5] = [
    "SystemRoot",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramData",
    "PUBLIC",
];

const SDK_MARKERS: [&str; 2] = [r"bin\flutter.bat", r"platform-tools\adb.exe"];

const fn venv(folder: &'static str) -> Rule {
    Rule {
        restored_by: PYTHON_MANIFESTS,
        warning: "no requirements file: packages may be lost",
        ..rule(folder, Group::Python, Proof::Inside("pyvenv.cfg"))
    }
}

const RULES: &[Rule] = &[
    Rule {
        restored_by: LOCK_FILES,
        warning: "no lock file: may be part of a program",
        ..rule("node_modules", Group::Node, Proof::Name)
    },
    rule(".next", Group::Node, NPM),
    rule(".nuxt", Group::Node, NPM),
    rule(".turbo", Group::Node, NPM),
    rule(".angular", Group::Node, NPM),
    rule("target", Group::Rust, Proof::Beside(&["Cargo.toml"])),
    venv("venv"),
    venv(".venv"),
    rule("target", Group::Java, Proof::Beside(&["pom.xml"])),
    rule("build", Group::Java, GRADLE),
    rule("bin", Group::DotNet, DOTNET),
    rule("obj", Group::DotNet, DOTNET),
];

pub fn junk(path: &Path, name: &str) -> Option<Folder> {
    let rule = RULES
        .iter()
        .find(|rule| rule.folder == name && proven(path, &rule.proof))?;
    if path.ancestors().any(is_sdk) {
        return None;
    }
    let restorable = rule.restored_by.is_empty() || beside(path, rule.restored_by);
    Some(Folder {
        warning: (!restorable).then_some(rule.warning),
        ..Folder::new(path.to_path_buf(), rule.group)
    })
}

fn is_sdk(folder: &Path) -> bool {
    SDK_MARKERS
        .iter()
        .any(|marker| folder.join(marker).is_file())
}

pub struct Installed(HashSet<String>);

impl Installed {
    pub fn detect() -> Self {
        let profile = env::var_os("USERPROFILE").map_or_else(PathBuf::new, PathBuf::from);
        let path = env::var_os("PATH").unwrap_or_default();
        let tools = env::split_paths(&path).filter_map(|entry| tool_folder(entry, &profile));
        let system = SYSTEM_FOLDERS
            .iter()
            .filter_map(env::var_os)
            .map(PathBuf::from);
        Installed(system.chain(tools).map(|folder| key(&folder)).collect())
    }

    pub fn contains(&self, folder: &Path) -> bool {
        self.0.contains(&key(folder))
    }
}

fn key(folder: &Path) -> String {
    let text = folder.to_string_lossy().to_lowercase();
    text.trim_end_matches('\\').to_string()
}

fn tool_folder(entry: PathBuf, profile: &Path) -> Option<PathBuf> {
    let holds_profile = |folder: &Path| Path::new(&key(profile)).starts_with(key(folder));
    let is_bin = entry
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("bin"));
    let parent = entry
        .parent()
        .filter(|parent| is_bin && !holds_profile(parent));
    let folder = parent.map(Path::to_path_buf).unwrap_or(entry);
    (folder.is_absolute() && !holds_profile(&folder)).then_some(folder)
}

fn proven(path: &Path, proof: &Proof) -> bool {
    match proof {
        Proof::Name => true,
        Proof::Beside(files) => beside(path, files),
        Proof::Inside(file) => path.join(file).is_file(),
    }
}

fn beside(path: &Path, files: &[&str]) -> bool {
    files.iter().any(|file| match file.strip_prefix('*') {
        Some(suffix) => path
            .parent()
            .is_some_and(|project| has_file(project, suffix)),
        None => path.with_file_name(file).is_file(),
    })
}

fn has_file(folder: &Path, suffix: &str) -> bool {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().ends_with(suffix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_proof_before_calling_a_folder_junk() {
        let root = std::env::temp_dir().join(format!("devhelper-rules-{}", std::process::id()));
        let files = [
            "web/package.json",
            "app/App.csproj",
            "gradle/build.gradle.kts",
            "maven/pom.xml",
            "py/env/venv/pyvenv.cfg",
            "flutter/bin/flutter.bat",
            "flutter/tools/package.json",
        ];
        files.iter().for_each(|file| {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        });
        let group = |folder: &str| {
            let path = root.join(folder);
            let name = path.file_name().unwrap().to_string_lossy();
            junk(&path, &name).map(|found| found.group)
        };

        assert_eq!(group("web/.next"), Some(Group::Node));
        assert_eq!(group("app/bin"), Some(Group::DotNet));
        assert_eq!(group("app/obj"), Some(Group::DotNet));
        assert_eq!(group("gradle/build"), Some(Group::Java));
        assert_eq!(group("maven/target"), Some(Group::Java));
        assert_eq!(group("py/env/venv"), Some(Group::Python));
        [
            "web/build",
            "web/bin",
            "app/.next",
            "py/venv",
            "flutter/tools/.next",
        ]
        .iter()
        .for_each(|folder| assert_eq!(group(folder), None, "{folder}"));
        assert!(
            junk(&root.join("py/env/venv"), "venv")
                .unwrap()
                .warning
                .is_some()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn finds_installed_tools_by_path() {
        let profile = Path::new(r"C:\Users\dev");
        let tool = |entry: &str| tool_folder(entry.into(), profile);
        assert_eq!(tool(r"C:\sdk\flutter\bin"), Some(r"C:\sdk\flutter".into()));
        assert_eq!(tool(r"C:\Tools\node"), Some(r"C:\Tools\node".into()));
        assert_eq!(tool(r"C:\Users\dev\bin"), Some(r"C:\Users\dev\bin".into()));
        assert_eq!(tool(r"c:\users\DEV"), None);
        assert_eq!(tool("C:\\"), None);
        assert!(Installed::detect().contains(Path::new(&env::var_os("ProgramFiles").unwrap())));
    }
}
