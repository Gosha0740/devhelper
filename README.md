# devhelper

A Windows toolbox that makes a developer's life easier: one exe, a hand-made TUI, no dependencies.
It is a Rust rewrite of [NodeCleaner](https://github.com/Gosha0740/NodeCleaner), and much more is planned.

## Cleanup

Finds `node_modules` and Rust `target` folders in one scan and deletes the ones you check.
The list fills in while scanning, biggest first, with each folder's size and the number of days
since the project around it last changed.

A `node_modules` with no lock file next to it may belong to an installed program. It is marked
with `!` and is never checked in bulk.
Deletion is permanent and asks for confirmation first.

It scans your user folder, skipping `AppData` and folders starting with a dot.
To scan another folder, pass it as an argument: `dh D:\Projects`.

## Planned

- Restore your tools after a system reinstall
- Keep installed software up to date

## Install

Download `devhelper.exe` from the [latest release](https://github.com/Gosha0740/devhelper/releases/latest) and run it.
From then on it updates itself: on start it checks for a new release, verifies the SHA-256
and replaces its own exe. The new version takes effect on the next start.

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
