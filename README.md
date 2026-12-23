<p align="center">
  <img src=".github/banner.png" alt="OMG (Oh My Gigabytes): see where your disk went." width="100%">
</p>

<p align="center">
  <a href="https://www.npmjs.com/package/oh-my-gigabytes"><img alt="npm version" src="https://img.shields.io/npm/v/oh-my-gigabytes?color=c2410c"></a>
  <a href="https://github.com/akramcodez/oh-my-gigabytes/actions/workflows/check.yml"><img alt="CI status" src="https://github.com/akramcodez/oh-my-gigabytes/actions/workflows/check.yml/badge.svg"></a>
  <img alt="Linux, macOS and Windows" src="https://img.shields.io/badge/platforms-linux%20%7C%20macos%20%7C%20windows-1d1d1b">
  <a href="#license"><img alt="MIT or Apache-2.0 license" src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-1d1d1b"></a>
</p>

<p align="center">
  <a href="https://www.oh-my-gigabytes.com"><b>Website</b></a> ·
  <a href="https://www.npmjs.com/package/oh-my-gigabytes">npm</a> ·
  <a href="https://github.com/akramcodez/oh-my-gigabytes/releases">Releases</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="docs/safety.md">Safety rules</a>
</p>

**OMG (Oh My Gigabytes)** shows where your disk space went and helps you take it back. It scans file metadata on your machine, explains which caches, build folders and leftovers take space, and deletes only what you confirm. Nothing is uploaded.

## Features

- **Finds developer clutter:** package caches, build output, old toolchains and IDE versions, AI tool sessions, models, Docker leftovers and large files.
- **Explains every finding:** what it is, why it can go, and when it last changed.
- **You decide:** suggestions go to OMG Trash, a saved list. Nothing is deleted until you confirm.
- **Safe by default:** home folder only; `.git`, `.ssh` and active repositories are never deleted, and key or database files never go in a bulk delete.
- **Fast and local:** a Rust scanner reads names, sizes and times, never file contents.

## Quick start

Needs Node 22 or newer.

```sh
npm install --global oh-my-gigabytes
omg
```

The first launch scans your home folder. On macOS, give your terminal Full Disk Access in System Settings › Privacy & Security so it can read Desktop, Documents and Downloads.

<img src=".github/screenshot-light.png" alt="The OMG interface in the light theme: header with disk usage, tabs for Overview, Browse, Findings, OMG Trash and Deleted, and the biggest folders by size" width="100%">

<img src=".github/screenshot-dark.png" alt="The same OMG interface in the dark theme" width="100%">

## Web mode

To explore disk usage in your browser, run this command in a terminal.

```sh
omg web
```

Start in **Overview** to see free space, your largest folders and what grew since the last scan. Select a category such as **build artifacts** to review the files behind its total.

[Try Web mode with sample data](https://www.oh-my-gigabytes.com/playground/web.html#overview) · [Web mode guide](https://www.oh-my-gigabytes.com/docs#web-mode)

<img src=".github/web-light.jpg" alt="OMG Web Overview in Light mode showing disk usage, largest items, findings by category, growth and OMG Trash" width="100%">

<img src=".github/web-dark.jpg" alt="The same OMG Web Overview in Dark mode" width="100%">

The server listens only on `127.0.0.1`. Use `omg web --no-open` to open the one-time link yourself. Press `Ctrl+C` in the terminal to stop the server.

## Keys

| Key | Does |
| --- | --- |
| `1` to `5` | Overview, Browse, Findings, OMG Trash, Deleted |
| `↑` `↓` or `j` `k` | Move; `⏎` opens, `⌫` goes back |
| `␣` | Add to OMG Trash |
| `d` / `D` | Delete the selected item / everything in OMG Trash, after a confirmation |
| `r` | Scan again |
| `m` | Options: auto delete, Docker cleanup, suggestions, theme |
| `?` / `q` | All shortcuts / quit |

## Commands

```sh
omg scan --root ~/code               # scan a folder
omg status                           # totals
omg findings                         # what can be cleaned, and why
omg grew                             # folders that grew since the last scan
omg tree ~/Library                   # largest folders and files under a path
omg clean --category logs_and_temp   # preview; add --confirm <fingerprint> to delete
omg docker clean                     # unused Docker data, removed by Docker itself
omg doctor                           # health check
omg web                              # the interface in your browser (127.0.0.1 only)
```

`omg --help` lists every command.

On WSL, `omg web` tries the Windows default browser first. If you set `BROWSER` or Windows launch fails, OMG uses `xdg-open`.

When a newer release is on npm, Options (`m` in the terminal, the Options button in `omg web`) says so and offers Update, which runs `npm install -g oh-my-gigabytes@<version>`. Set `OMG_NO_UPDATE_CHECK=1` to turn the check off.

## Deleting files

- `d` deletes the selected item and `D` everything in OMG Trash, after a confirmation that shows the exact paths and size. **There is no undo.**
- omg re-checks each item right before deleting it and skips anything that changed.
- **Never deleted:** anything outside your home folder, `.git`, `.ssh` and other credential folders, cloud-synced folders, active Git repositories and VM disks.
- **Key, credential and database files** are skipped by every bigger delete. The folder holding them can go only on its own, after a second confirmation that lists them.
- **Auto delete** is off by default. Turn it on from the options menu (`m`) or with `omg auto-delete on --every 7`; it deletes only what stayed unchanged in OMG Trash for that long.

## Platforms

The full build enables permanent deletion on the filesystems below. It remains `development-unqualified` on every platform. OMG Trash saves items for review. Confirmed deletion bypasses the system Trash or Recycle Bin.

| System | Scans | Permanent delete | Verification limits |
| --- | --- | --- | --- |
| [Linux](docs/linux-qualification.md) x86_64 and ARM64, glibc 2.28+, kernel 5.6+ | ext4, XFS, Btrfs, tmpfs | ext4, Btrfs, tmpfs | Kernel 5.6 unverified. ARM64 and XFS scan-only behavior tested in CI. |
| [Windows](docs/windows-evidence.md) 11 x64 | NTFS, ReFS | NTFS | ReFS tested on hosted Windows Server. Windows 11 symlink retest pending. |
| [macOS](docs/macos-evidence.md) 15+ on Apple silicon | APFS, HFS+, exFAT, FAT | APFS | iCloud placeholders and physical external drives unverified. |

See [remaining release checks](docs/release.md#not-passed-yet) for the signed packages.

## Uninstall

```sh
omg auto-delete off
omg schedule disable        # macOS, Windows
omg service uninstall       # Linux
npm uninstall --global oh-my-gigabytes
```

## Development

Rust 1.95.0 and Node 22+:

```sh
cargo test --workspace --locked
cargo run -p omg-cli -- --state-dir /tmp/omg-state scan --root /path/to/dir
```

More in [CLAUDE.md](CLAUDE.md), [safety rules](docs/safety.md), [release process](docs/release.md) and [SECURITY.md](SECURITY.md).

## License

MIT OR Apache-2.0, at your option. Made by [@akramcodez](https://github.com/akramcodez).
