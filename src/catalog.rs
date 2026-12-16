pub enum Detect {
    Command(&'static str, &'static str),
    App(&'static str),
}

pub struct Tool {
    pub group: &'static str,
    pub name: &'static str,
    pub detect: Detect,
    pub package: Option<&'static str>,
}

impl Tool {
    const fn winget(self, package: &'static str) -> Tool {
        Tool {
            package: Some(package),
            ..self
        }
    }
}

const fn cli(group: &'static str, name: &'static str, command: &'static str) -> Tool {
    Tool {
        group,
        name,
        detect: Detect::Command(command, "--version"),
        package: None,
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
        package: None,
    }
}

const fn app(group: &'static str, name: &'static str) -> Tool {
    Tool {
        group,
        name,
        detect: Detect::App(name),
        package: None,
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
    cli(EDITORS, "VS Code", "code").winget("Microsoft.VisualStudioCode"),
    cli(EDITORS, "Cursor", "cursor").winget("Anysphere.Cursor"),
    cli(EDITORS, "Neovim", "nvim").winget("Neovim.Neovim"),
    cli(EDITORS, "Vim", "vim").winget("vim.vim"),
    app(EDITORS, "Visual Studio Community").winget("Microsoft.VisualStudio.2022.Community"),
    app(EDITORS, "Visual Studio Professional").winget("Microsoft.VisualStudio.2022.Professional"),
    app(EDITORS, "Visual Studio Build Tools").winget("Microsoft.VisualStudio.2022.BuildTools"),
    app(EDITORS, "Android Studio").winget("Google.AndroidStudio"),
    app(EDITORS, "IntelliJ IDEA").winget("JetBrains.IntelliJIDEA.Community"),
    app(EDITORS, "PyCharm").winget("JetBrains.PyCharm.Community"),
    app(EDITORS, "WebStorm").winget("JetBrains.WebStorm"),
    app(EDITORS, "Rider").winget("JetBrains.Rider"),
    app(EDITORS, "CLion").winget("JetBrains.CLion"),
    app(EDITORS, "Notepad++").winget("Notepad++.Notepad++"),
    app(EDITORS, "Unity Hub").winget("Unity.UnityHub"),
    cli(VCS, "Git", "git").winget("Git.Git"),
    cli(VCS, "GitHub CLI", "gh").winget("GitHub.cli"),
    app(VCS, "GitHub Desktop").winget("GitHub.GitHubDesktop"),
    cli(LANGUAGES, "Node.js", "node").winget("OpenJS.NodeJS"),
    cli(LANGUAGES, "Deno", "deno").winget("DenoLand.Deno"),
    cli(LANGUAGES, "Python", "python").winget("Python.Python.3.14"),
    cli(LANGUAGES, "Rust", "rustc"),
    asks(LANGUAGES, "Go", "go", "version").winget("GoLang.Go"),
    asks(LANGUAGES, "Java", "java", "-version").winget("EclipseAdoptium.Temurin.25.JDK"),
    cli(LANGUAGES, ".NET SDK", "dotnet").winget("Microsoft.DotNet.SDK.10"),
    cli(LANGUAGES, "PHP", "php").winget("PHP.PHP.8.4"),
    cli(LANGUAGES, "Ruby", "ruby").winget("RubyInstallerTeam.Ruby.3.4"),
    cli(LANGUAGES, "Dart", "dart").winget("Google.DartSDK"),
    cli(LANGUAGES, "Flutter", "flutter"),
    cli(PACKAGES, "npm", "npm"),
    cli(PACKAGES, "pnpm", "pnpm").winget("pnpm.pnpm"),
    cli(PACKAGES, "Yarn", "yarn").winget("Yarn.Yarn"),
    cli(PACKAGES, "Bun", "bun").winget("Oven-sh.Bun"),
    cli(PACKAGES, "pip", "pip"),
    cli(PACKAGES, "uv", "uv").winget("astral-sh.uv"),
    cli(PACKAGES, "Cargo", "cargo"),
    cli(PACKAGES, "rustup", "rustup").winget("Rustlang.Rustup"),
    cli(PACKAGES, "Composer", "composer"),
    cli(PACKAGES, "winget", "winget").winget("Microsoft.AppInstaller"),
    cli(PACKAGES, "Scoop", "scoop"),
    cli(PACKAGES, "Chocolatey", "choco").winget("Chocolatey.Chocolatey"),
    cli(BUILD, "CMake", "cmake").winget("Kitware.CMake"),
    cli(BUILD, "Ninja", "ninja").winget("Ninja-build.Ninja"),
    cli(BUILD, "GCC", "gcc"),
    cli(BUILD, "Clang", "clang").winget("LLVM.LLVM"),
    cli(BUILD, "Gradle", "gradle"),
    cli(BUILD, "Maven", "mvn"),
    cli(OPS, "Docker", "docker").winget("Docker.DockerCLI"),
    app(OPS, "Docker Desktop").winget("Docker.DockerDesktop"),
    asks(OPS, "kubectl", "kubectl", "version --client").winget("Kubernetes.kubectl"),
    cli(OPS, "Terraform", "terraform").winget("Hashicorp.Terraform"),
    cli(OPS, "AWS CLI", "aws").winget("Amazon.AWSCLI"),
    cli(OPS, "Azure CLI", "az").winget("Microsoft.AzureCLI"),
    cli(DATA, "PostgreSQL client", "psql").winget("PostgreSQL.PostgreSQL.17"),
    cli(DATA, "MySQL client", "mysql").winget("Oracle.MySQL"),
    cli(DATA, "Redis client", "redis-cli"),
    cli(DATA, "SQLite", "sqlite3").winget("SQLite.SQLite"),
    app(DATA, "DBeaver").winget("DBeaver.DBeaver.Community"),
    cli(UTILITIES, "PowerShell 7", "pwsh").winget("Microsoft.PowerShell"),
    asks(UTILITIES, "FFmpeg", "ffmpeg", "-version").winget("Gyan.FFmpeg"),
    asks(UTILITIES, "Android Debug Bridge", "adb", "version"),
    app(UTILITIES, "Postman").winget("Postman.Postman"),
    app(UTILITIES, "Insomnia").winget("Insomnia.Insomnia"),
    app(UTILITIES, "Wireshark").winget("WiresharkFoundation.Wireshark"),
    app(UTILITIES, "WinSCP").winget("WinSCP.WinSCP"),
    app(UTILITIES, "PuTTY").winget("PuTTY.PuTTY"),
];
