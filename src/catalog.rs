pub enum Detect {
    Command(&'static str, &'static str),
    App(&'static str),
}

pub struct Tool {
    pub group: &'static str,
    pub name: &'static str,
    pub detect: Detect,
}

const fn cli(group: &'static str, name: &'static str, command: &'static str) -> Tool {
    Tool {
        group,
        name,
        detect: Detect::Command(command, "--version"),
    }
}

const fn asks(
    group: &'static str,
    name: &'static str,
    command: &'static str,
    arg: &'static str,
) -> Tool {
    Tool {
        group,
        name,
        detect: Detect::Command(command, arg),
    }
}

const fn app(group: &'static str, name: &'static str) -> Tool {
    Tool {
        group,
        name,
        detect: Detect::App(name),
    }
}

const EDITORS: &str = "Editors and IDEs";
const VCS: &str = "Version control";
const LANGUAGES: &str = "Languages and runtimes";
const PACKAGES: &str = "Package managers";
const BUILD: &str = "Build tools";
const OPS: &str = "Containers and cloud";
const DATA: &str = "Databases";
const UTILITIES: &str = "Utilities";

pub const CATALOG: &[Tool] = &[
    cli(EDITORS, "VS Code", "code"),
    cli(EDITORS, "Cursor", "cursor"),
    cli(EDITORS, "Neovim", "nvim"),
    cli(EDITORS, "Vim", "vim"),
    app(EDITORS, "Visual Studio Community"),
    app(EDITORS, "Visual Studio Professional"),
    app(EDITORS, "Visual Studio Build Tools"),
    app(EDITORS, "Android Studio"),
    app(EDITORS, "IntelliJ IDEA"),
    app(EDITORS, "PyCharm"),
    app(EDITORS, "WebStorm"),
    app(EDITORS, "Rider"),
    app(EDITORS, "CLion"),
    app(EDITORS, "Notepad++"),
    app(EDITORS, "Unity Hub"),
    cli(VCS, "Git", "git"),
    cli(VCS, "GitHub CLI", "gh"),
    app(VCS, "GitHub Desktop"),
    cli(LANGUAGES, "Node.js", "node"),
    cli(LANGUAGES, "Deno", "deno"),
    cli(LANGUAGES, "Python", "python"),
    cli(LANGUAGES, "Rust", "rustc"),
    asks(LANGUAGES, "Go", "go", "version"),
    asks(LANGUAGES, "Java", "java", "-version"),
    cli(LANGUAGES, ".NET SDK", "dotnet"),
    cli(LANGUAGES, "PHP", "php"),
    cli(LANGUAGES, "Ruby", "ruby"),
    cli(LANGUAGES, "Dart", "dart"),
    cli(LANGUAGES, "Flutter", "flutter"),
    cli(PACKAGES, "npm", "npm"),
    cli(PACKAGES, "pnpm", "pnpm"),
    cli(PACKAGES, "Yarn", "yarn"),
    cli(PACKAGES, "Bun", "bun"),
    cli(PACKAGES, "pip", "pip"),
    cli(PACKAGES, "uv", "uv"),
    cli(PACKAGES, "Cargo", "cargo"),
    cli(PACKAGES, "rustup", "rustup"),
    cli(PACKAGES, "Composer", "composer"),
    cli(PACKAGES, "winget", "winget"),
    cli(PACKAGES, "Scoop", "scoop"),
    cli(PACKAGES, "Chocolatey", "choco"),
    cli(BUILD, "CMake", "cmake"),
    cli(BUILD, "Ninja", "ninja"),
    cli(BUILD, "GCC", "gcc"),
    cli(BUILD, "Clang", "clang"),
    cli(BUILD, "Gradle", "gradle"),
    cli(BUILD, "Maven", "mvn"),
    cli(OPS, "Docker", "docker"),
    app(OPS, "Docker Desktop"),
    asks(OPS, "kubectl", "kubectl", "version --client"),
    cli(OPS, "Terraform", "terraform"),
    cli(OPS, "AWS CLI", "aws"),
    cli(OPS, "Azure CLI", "az"),
    cli(DATA, "PostgreSQL client", "psql"),
    cli(DATA, "MySQL client", "mysql"),
    cli(DATA, "Redis client", "redis-cli"),
    cli(DATA, "SQLite", "sqlite3"),
    app(DATA, "DBeaver"),
    cli(UTILITIES, "PowerShell 7", "pwsh"),
    asks(UTILITIES, "FFmpeg", "ffmpeg", "-version"),
    asks(UTILITIES, "Android Debug Bridge", "adb", "version"),
    app(UTILITIES, "Postman"),
    app(UTILITIES, "Insomnia"),
    app(UTILITIES, "Wireshark"),
    app(UTILITIES, "WinSCP"),
    app(UTILITIES, "PuTTY"),
];
