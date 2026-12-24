# Changelog

Notable changes to OMG (Oh My Gigabytes). Every release is a development preview; full notes are on the [releases page](https://github.com/akramcodez/oh-my-gigabytes/releases).

## 0.4.1 (2026-12-24)

- **Web notifications.** The OMG logo peeks over the right edge of the top notification. The scan bar pauses before closing and labels partial scans separately.
- **Web navigation.** Click anywhere on a folder row to open it. Shift-click to inspect it. Hover and selection now look distinct, and the local server responds to incoming requests without a fixed polling delay.
- **OMG Trash.** Scans leave sensitive application data and protected items in Findings for review. Web and terminal bulk reviews now handle eligible items consistently with individual review. Protected files still require separate review where supported.

## 0.4.0 (2026-12-23)

- **WSL browser launch.** `omg web` opens the Windows browser by default on WSL and falls back to `xdg-open` if Windows interop fails.
- **Web mode.** Run `omg web` for a full-window view of disk usage. Choose Folder ruler, Block map or Folder columns in Options. Overview and Browse now share folder rows and protection indicators.
- **Scanning.** The Web scan indicator changes pace with progress. Reloading after a scan shows the latest results. Startup housekeeping no longer looks like another running scan.
- **Cleanup safeguards.** Web and terminal reviews show the full list of protected files for a single folder. OMG refuses the exception if the list exceeds 2,000 files or an unreviewed protected file appears. Auto delete respects holds across nested entries and the waiting period of a saved child.
- **Review cancellation.** Interrupting a terminal review or reloading a Web review clears temporary entries while preserving previously saved items. Web mode marks space savings as estimates.
- **Playground.** Try Web mode from the website using sample data. The playground follows the website theme and has a link back to the homepage.

## 0.3.0 (2026-12-15)

- **`omg web`, the interface in a browser.** `omg web` serves the same interface on 127.0.0.1 only and prints a link: Overview, Browse, Findings, OMG Trash, Deleted and Options (auto trash, auto delete, theme, Docker). The link carries a one-time code that the page trades for a session token; every request must name this server in `Host` and `Origin`, and changes also need a JSON body and no cross-site request. Deleting uses the same confirmed plan and `delete_permanently` path as the terminal interface, and the page sends back only the plan's fingerprint. `--port N` picks a port and `--no-open` only prints the link.
- **A scan adds everything not refused to OMG Trash.** After a scan, every finding that is not protected is added to OMG Trash, including large files, old videos, duplicate copies, application data and conda environments, which 0.2.1 only listed. Adding deletes nothing: each item still needs a confirmed plan. Auto delete never takes those hand-only kinds (large files, media, copies, application data, unknown stores, Xcode archives, conda environments), whatever the permission, and OMG Trash tags them "left for you" or "delete by hand". Output of a project used in the last 7 days is still left out unless it is 500 MB or more.
- **More found.** Old videos of 10 MB or more unchanged for 90 days (macOS screen recordings saved by the system are no longer treated as application state), duplicate copies of downloads, stale Git worktrees made by coding agents (`.claude`, `.codex`, `.cursor`, `.gemini`), electron-builder `release` folders, named cache folders inside application data (suggested) and other large application data items (listed only).
- **Big build output is no longer hidden while its project is in use.** `target`, `node_modules` and the like of 500 MB or more are added to OMG Trash even when the project was worked on in the last 7 days. Auto delete still takes an item only after it sat unchanged in OMG Trash for the whole period, so output that keeps being rebuilt is never due.
- **`omg` starts after `npm i -g` under a 002 umask.** On Ubuntu and Linux Mint with a user-owned Node (nvm, a tarball), npm installed the binary as group-writable and the launcher refused it with "Binary cannot be group/world writable". The launcher now removes the group and other write bits from a binary the current user owns and then runs its signature and checksum checks as before; a group-writable binary owned by someone else is still refused.
- **Fixes.** A stale agent worktree is counted once instead of twice in the explained total, and OMG Trash rows name the actual warning (Git repository, application data, old project, iCloud) instead of calling every one "in a Git repo".
- **Update from Options.** When omg was installed with `npm install -g`, it asks npm once per start whether a newer release exists. If one does, the status line says so and Options (`m` in the terminal, the Options button in `omg web`) offers "Update to X", which runs `npm install -g oh-my-gigabytes@X` and asks you to restart omg. Nothing is shown when you are up to date. On Windows, and when npm's global folder needs `sudo`, Options shows the command to run instead. Only the package name goes to your npm registry; `OMG_NO_UPDATE_CHECK=1` turns the check off. Versions before 0.3.0 have no check, so update to 0.3.0 by hand once.
- **A folder with key or database files can be deleted on its own.** Deleting a folder that holds files protected by name (`.pem` and `.key` files, databases, disk images, unfinished downloads) used to report "Deleted 0 item(s)" with a skipped note. The review now refuses such a folder before anything runs and says why. Chosen alone in the terminal or browser interface, it offers "Delete it with the protected files…", lists those files and asks again. Bigger deletes, `omg clean` and auto delete still never take it, and protected folders such as `.ssh` or `.git` inside still refuse it. The "Deleted" message says why each item was skipped.
- **Interface.** OMG Trash and Findings rows are shorter (the first sentence of the reason, short tags), the active tab is its number underlined, and removing items or log lines drops them from the screen at once. The status line says "item(s) waiting in OMG Trash". Browse says "1 file" instead of "1 files", narrow browser rows stay aligned, and rolling back the catalog with no earlier import says so instead of failing with a database error.

## 0.2.1 (2026-11-29)

- **Big old downloads, copies, models and developer data go to OMG Trash.** After a scan, OMG now also adds these when they are unchanged for 30 days, on every platform: installers in `~/Downloads` from 10 MB and archives from 100 MB, older copies of release folders from 10 MB (the newest copy is kept), downloaded ML models from 1 GB, and developer data such as Simulator devices, Android system images and emulators, Vagrant boxes, .NET SDKs and editor caches from 1 GB. Disk images, Xcode archives and conda environments stay listed only. Nothing is deleted until you confirm, and auto delete takes these only if you also allowed repositories, application data and toolchains.
- **Secret files are refused.** Files such as `.netrc`, `.pypirc`, `.yarnrc.yml`, `credentials.json`, `client_secret.json`, the gh, gcloud, Terraform and Kaggle token files, `.env.local` and other `.env.*` files, loose `id_rsa`/`id_ed25519` keys, `.vault-token`, `.s3cfg`, `.htpasswd`, `~/.password-store` and key stores (`.p12`, `.pfx`, `.jks`, `.keystore`, `.kdbx`, `.ppk`) could be added to OMG Trash and deleted. They are now refused as a "credential or key file", on their own and inside an ordinary folder. A whole old project still goes with them: a Git repository untouched for 30 days, an old clone OMG adds to OMG Trash (an untracked `.env.local` or key no longer keeps it out), and a folder outside Git with a project file such as `package.json` and nothing changed for 30 days, which now gets a warning that its env files and keys go with it. Caches and `node_modules` stay deletable too.
- **Application data is listed, not suggested.** An application's folder unchanged for 5 months is now listed in Findings only from 1 GB (was 50 MB), and a scan no longer adds it to OMG Trash. It holds the application's own settings and files, so it is deleted only if you add it yourself. Folders a scan added with an earlier version leave OMG Trash on the next scan that adds suggestions; ones you added yourself stay. `omg clean` no longer accepts the `unused_apps` category.
- **Standard folders are refused on Windows and Linux too.** In 0.2.0, Browse offered to delete a whole `AppData`, `Documents`, `Desktop`, `~/.config` or `~/.local/share` after one confirmation, which would remove every app's settings and sign-ins. These folders are now refused as on macOS ("a standard Windows folder; choose what is inside it instead"); what is inside them is still judged item by item.
- **Git Bash on Windows.** In Git Bash's default mintty window the interface started but ignored the arrow keys and printed keys such as `2` on screen. It now says so and suggests `winpty omg.cmd`, Git Bash inside Windows Terminal, or PowerShell; commands such as `omg status` and `omg scan` work there as before.
- **Interface.** The "terminal too small" message wraps instead of being cut off, wrapped lines in dialogs keep their margin, and the header counts entries (files and folders) instead of calling them files.

## 0.2.0 (2026-11-27)

- **Docker build cache with several items.** Cleaning two or more build cache records failed with `Docker refused (400)` for each, because the engine accepts only one id per prune request. Each record is now pruned on its own, and an engine refusal shows Docker's reason.
- **Auto delete.** Off by default. From the options menu (`m`) or `omg auto-delete on --every 7`, after a permission screen, OMG deletes what has waited unchanged in OMG Trash for 1 day, 7 days, 1 month or 6 months, in the background after the computer starts and at most once a day. Changed items wait again, `K` keeps an item out, whole repositories, application data and toolchains need a second permission, and by default it runs only on mains power. A notification follows each run that deleted something, and the Deleted tab lists those items under "Auto-deleted". Turning it off takes effect at once, even during a run.
- **`D` empties OMG Trash.** After its one confirmation it deletes every listed item, whole repositories and application data included; their warnings are shown in the plan first. `omg clean` still never takes those two. Protected items, missing creation times and the checks before each removal are unchanged.
- **Removed suggestions come back.** A cache you took out of OMG Trash is suggested again once it has doubled or grown by 1 GB, or after 30 days. Suggestions removed with an earlier version return on the next scan.
- **`omg trash --add PATH` and `--remove PATH`** add a scanned path to OMG Trash or take it out from the shell, under the same rules as the interface. Nothing moves or is deleted.
- **The interface explains a partial scan.** It shows how many folders could not be read and, on macOS, which privacy setting to allow.
- **More developer leftovers.** Suggested: Poetry, PDM, Hatch, pipx and Yarn 2+ caches, Bazel output bases (Linux), SwiftUI preview data and watchOS, tvOS and visionOS device support files. Listed in Findings only: Simulator devices, Android system images, Vagrant boxes and user-installed .NET SDKs unchanged for 90 days, and VS Code and Cursor compiled code of older builds.
- **The Findings tab shows a total** at the top: how many items are listed and their size, like OMG Trash. Protected items are not counted in the size.
- **Why each item waits.** `omg auto-delete status --items` lists each item in OMG Trash as due, waiting (with the days left), kept, changed or left for you, and OMG Trash shows the same as a tag on each row while auto delete is on.
- **Auto delete in `omg doctor`**: whether it is on, the period, the last run and whether the job is registered. With `--state-dir`, doctor shows only jobs for that folder and no longer shows the default profile's service unit.
- **A job whose omg is gone is caught.** After `npm uninstall` or a Node version switch under nvm, the auto delete and daily scan jobs can point at a missing binary. `omg doctor`, `omg auto-delete status`, `omg schedule status` and the interface now say so; `omg auto-delete on` registers the job again at the current path.
- **Uninstall steps** in the README and `docs/release.md`: run `omg auto-delete off` and `omg schedule disable` before `npm uninstall`.
- **Fixes.** `omg tree` on an excluded folder (`~/.ssh`, `OneDrive`) reports its size as unknown (`null`), `excluded` and `incomplete: true` instead of 0 bytes. The Linux refusal of a link as the scan root names the link. The scan's `estimated_total` (the progress estimate) is the last scan's count for the same root, or the volume's only when the root is a whole volume, instead of the whole volume for any folder.
- **Small terminals.** Below about 60 columns the header drops the tagline and the less important scan numbers, long paths and messages end with "…" instead of being cut mid-word, the key bar shows only the keys that fit, tab names stay whole when there is room, and folder names in Browse get the space the bar used to take.
- **Scan animation.** While a scan runs, a small muncher eats the progress bar and leaves a quiet dotted trail behind it, in the interface and in `omg scan` on a terminal. Each scan shows one of eight labels for its whole run.
- **Clearer refusal from `omg clean`** for a whole project or application data: it says to delete it from OMG Trash in the interface.

## 0.1.0 (2026-11-21)

- Much wider detection: build output of more ecosystems, about 20 more tool caches, Xcode data, downloaded ML models, old toolchain, JetBrains and editor extension versions, old installers, older copies of build folders, logs and temp files on macOS and Windows, and unused Docker data removed through Docker itself.
- Old Git clones are offered only when every tracked file matches `.git/index` exactly and nothing is local.
- Old sessions of terminal coding assistants.
- `omg unexplained`, `omg grew` and `omg catalog draft PATH`.
- Interface themes, a Deleted view, `U` to clear a list, and deleting a selection around protected items inside it.
- `omg clean --category ...` with `--confirm FINGERPRINT`, and `omg schedule enable` for a daily scan on macOS and Windows.
- Locked items and cloud placeholders are refused before the question; APFS name folding cannot get around protection.

## 0.1.0-beta.2 (2026-11-08)

- Second public beta.

## 0.1.0-beta.1 (2026-11-08)

- First public beta: scanning on Linux, Windows and macOS, findings, OMG Trash and permanent delete after a confirmed plan.
