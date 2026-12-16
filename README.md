# devhelper

A Windows toolbox that makes a developer's life easier: one exe, a hand-made TUI, no dependencies.
It is a Rust rewrite of [NodeCleaner](https://github.com/Gosha0740/NodeCleaner), and much more is planned.

## Cleanup

The scan starts when you first open the section. It finds build and dependency folders:

| Group   | Folders                                        | Only when                         |
|---------|------------------------------------------------|-----------------------------------|
| Node.js | `node_modules`                                 | always                            |
| Node.js | `.next`, `.nuxt`, `.turbo`, `.angular`         | next to `package.json`            |
| Rust    | `target`                                       | next to `Cargo.toml`              |
| Python  | `venv`, `.venv`                                | contains `pyvenv.cfg`             |
| Java    | `target`, `build`                              | next to a Maven or Gradle file    |
| .NET    | `bin`, `obj`                                   | next to a C#, F# or VB project    |

It also finds package manager caches (npm, Yarn, pnpm, Bun, Deno, Cargo, pip, uv, Poetry, Go, Gradle, Maven,
NuGet, Composer), groups them by language and deletes the ones you check.
Deletion is permanent and asks for confirmation first.

Projects are searched in your user folder, skipping `AppData` and folders starting with a dot.
To search another folder, pass it as an argument: `dh D:\Projects`. Caches are looked up in their
default locations.

Each row shows the size and the number of days since the project around the folder last changed.
Installed software is left out of the scan: `Windows`, `Program Files`, `ProgramData`, the public
profile and the tools and SDKs found on your `PATH`. Flutter and Android SDKs are recognised even when they are not on it.

Checking everything at once (`a`, `g`, `o`) only picks folders that are safe to delete. The rest are
marked with `!`, explain why under the cursor and have to be checked one by one:

- a `node_modules` with no lock file, or a `venv` with no requirements file;
- a project changed in the last 7 days;
- `.cargo\git` and the Maven repository, which may hold things that can no longer be downloaded;
- anything already in the Recycle Bin.

## Software

Shows which developer tools are installed and their versions: editors, languages, package managers,
build tools, containers, databases and utilities. Command line tools are looked up on your `PATH`,
desktop applications in the list of installed programs. Press `m` to also see what is missing.

The latest version of each tool comes from `winget`: installed tools show whether an update exists,
missing ones show which version you can get.

Press `Enter` on a tool to install or update it. After you confirm, `winget` runs in the same window,
so you see its progress and answer its questions yourself.

The list lives in [`src/catalog.rs`](src/catalog.rs), one line per tool.

## Planned

- Restore your tools after a system reinstall
- Keep installed software up to date

## Install

Run this in PowerShell, no administrator rights needed:

```powershell
irm https://github.com/Gosha0740/devhelper/releases/latest/download/install.ps1 | iex
```

Then type `dh`. The script downloads the latest release, verifies its SHA-256 and adds the commands.

You can also download `devhelper.exe` from the [latest release](https://github.com/Gosha0740/devhelper/releases/latest) and run it.
From then on it updates itself: on start it checks for a new release, downloads it with a progress
bar, verifies the SHA-256, replaces its own exe and starts the new version.

## Terminal commands

On first run the app copies itself to `%LOCALAPPDATA%\devhelper`, adds that folder to your user `PATH`
and creates the `devhelp` and `dh` commands. They work in a new terminal.

## Controls

| Keys              | Action       |
|-------------------|--------------|
| ↑↓, j/k           | move         |
| Enter, →, Tab     | open section |
| Enter, Space      | check item   |
| a                 | check all    |
| g                 | check group  |
| r                 | rescan       |
| o                 | check old    |
| d, then y         | delete       |
| Esc, ←, Tab       | back         |
| q, Ctrl+C         | quit         |

## Development

```powershell
cargo run
```

`dev` is the main branch, `master` always matches the releases.
To release: Actions → Release → Run workflow.

## License

[MIT](LICENSE)
