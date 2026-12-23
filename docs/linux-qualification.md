# Linux qualification matrix

Status: **no profile is qualified.** This page records what was actually run, and what is still missing. Updated 2026-12-23. A profile moves to `qualified` only when every capability's native evidence below is recorded and reproducible. Until then `capability::permanent_delete` reports `development-unqualified` for ext-family, tmpfs and Btrfs, and `os_trash` is `unsupported`.

## Capabilities

| Capability | Meaning | Current status |
| --- | --- | --- |
| Analysis | Metadata scan, index, TUI/CLI browsing, findings | Development; tested on tmpfs and Btrfs |
| Permanent delete (D15) | Home-only, confirmed plan, revalidated, not recoverable | `development-unqualified` on ext-family, tmpfs, Btrfs |
| OS Trash | Reversible move to the freedesktop Trash | `unsupported` (see `the OS Trash investigation (Git history)`) |
| Service | Optional scan-only systemd user unit | Development; Linux-only tests pass here; desktop notifications broken on this host |

## 0.4.0 development checks (2026-12-23)

[CI at `884d4d5`](https://github.com/akramcodez/oh-my-gigabytes/actions/runs/51267639324) ran `scripts/qualify-delete.py` with the 0.4.0 debug binary. Seven terminal scenarios and the Web API cancel, confirm and rescan scenario passed with no skips on ext-family disks (6.8.0-1077-azure and 7.0.0-1018-aws x86_64, 7.0.0-1020-azure aarch64). The old `stat` output did not distinguish ext4. On 7.0.0-1018-aws, `bash scripts/check-linux-filesystems.sh target/debug/omg` also passed all eight scenarios on both tmpfs and Btrfs and verified XFS scan-only behavior. These were hosted tests.

[PR #109](https://github.com/akramcodez/oh-my-gigabytes/pull/109) reports Web launch and terminal startup and quit on WSL2, 258 workspace tests passed with three skips and 72 CLI tests passed on rerun with one Btrfs skip. The exact local revision, kernel, architecture and filesystem were not recorded. Final signed tests on native Linux remain outstanding.

## Profiles

| Profile | Host | Analysis | Permanent delete | Birth time | Result |
| --- | --- | --- | --- | --- | --- |
| Fedora 44, kernel 7.2.9-201, x86_64, Btrfs `/home` | Owner's desktop | Scan and CLI tests passed (native, prior session; ignored Btrfs tests not re-run after cleanup in this session) | Unit and integration tests run on tmpfs; not run on this Btrfs home | Reported by `stat -c %w` on 2026-10-15 | Development only |
| tmpfs (`/tmp`) on the same host | Same | Full test suite passed (2026-10-15) | Full cleanup suite passed (16 tests, including race barriers and hard-link oracle) | Reported | Development only |
| ext4 (loop image, `scripts/ext4-sandbox.sh`, kernel 7.2.9) | Owner's host, 2026-10-15 | Scanner suite: 9 passed, 1 ignored (Btrfs-only) | Cleanup suite: 16 passed (race barriers, hard-link oracle, partial removal, interrupted attempt) | Not captured in that run; `up` now prints it | Development: passed on ext4 |
| WSL2 ext4 (Ubuntu 24.04.3, kernel 5.15.167.4, glibc 2.39, x86_64; `/` and `/tmp` are ext4) | Owner's PC, 2026-10-18 | Full workspace suite passed: scanner 9, rollup 5, policy 3, planning 1, CLI 10, core unit 16, migrations 4, service 20 | Cleanup suite 19 passed in the default build; the analysis-only build (the one released) passed too | Not recorded | Development: passed on WSL2 ext4. Same host, kernel 5.15 also confirms `openat2` works on 5.15 |
| Linux ARM64 GNU (GitHub `ubuntu-24.04-arm`, Ubuntu 24.04, aarch64) | Hosted runner, 2026-10-18 and 2026-10-19 | Full workspace suite passed in the default and analysis-only builds (run 39111223427); a `st_nlink` type error on aarch64 was found and fixed | Cleanup suite passed in the default build | Not recorded | Development: hosted-runner evidence only |
| Ubuntu 22.04 (GitHub `ubuntu-22.04`, glibc 2.35, x86_64) | Hosted runner | Full suite passed | Passed | Not recorded | Development: hosted-runner evidence only |
| Distro userlands in containers (`ubuntu:20.04`, `22.04`, `24.04`, `debian:11`, `12`, `almalinux:8`, `9`, `fedora:latest`, `amazonlinux:2023`) | Owner's PC, Docker 29.1.3, 2026-10-18 | The glibc 2.28 release binary ran `--version`, `scan`, `status` and `doctor` on a bind-mounted ext4 folder in each | Not run | — | Passed. All containers share the WSL kernel 5.15, so this tests the C library and userland, not kernels. `alpine:3.20` cannot run the binary (no glibc), as intended |
| glibc floor | Release build, 2026-10-19 (run 39111562168) | Built in `manylinux_2_28` for x86_64 and aarch64; `scripts/check-glibc.sh` found a maximum of `GLIBC_2.28` in both | — | — | Passed |
| Signed 0.1.0 release package (`linux-x64-gnu`, `Release build` run 44874343258, production key) on WSL2 ext4 (Ubuntu 24.04.3, kernel 5.15.167.4, x86_64) | Owner's PC, 2026-11-21 | Package SHA-256 equals `SHA256SUMS`; `verify-release.js` verifies all four targets and refuses a wrong target; `npm install --ignore-scripts` into a private prefix; `--version` and `doctor` (`development-unqualified`). Refused: `/proc`, a symlink root, `/mnt/c` (drvfs), a 0755 state folder. Home scan complete: 1,098,354 entries, 0 errors, 15,861 excluded, 13.7 s, peak memory 178 MiB, 64.0 GiB indexed, index 248 MiB, 171 findings, all paths inside the root. A `chmod 000` folder makes the scan partial, and with `--accept-gaps` it shows `unknown`. `service status` with a private home: not registered, nothing written. One appended byte: "Binary integrity verification failed" | `test_terminal.py` with the release binary: 5 of 5; `qualify-delete.py` in a throwaway home: 7 of 7 (Esc keeps, "Yes" deletes only the confirmed file, `.pem` refused, 220-item folder, link not followed, hard link, replaced file skipped). A home that is itself a Git repository is refused for delete, as intended | Not recorded | Passed on WSL2. Not done: native Linux hardware, `linux-arm64-gnu` beyond its signature |
| 0.2.0 CI binary before signing (`linux-x64-gnu`, `Release build` run 45944007561 on `06919e2`, unsigned) on WSL2 ext4 (Ubuntu 24.04.3, kernel 5.15.167.4, x86_64) | Owner's PC, 2026-11-27 | Binary SHA-256 `6c8f3875...8939` equals the build's `SHA256SUMS`; `CLEANUP` says `development-unqualified`; `--version` prints `omg 0.2.0`; `doctor` says `development-unqualified` and "auto delete: off; job not registered", and with `--state-dir` no longer prints the real systemd unit path. Refused: `/proc`, `/mnt/c` (drvfs), and a symlink root with "... is a symbolic link; give the real path". Home scan complete: 1,097,857 entries, 0 errors, 15,861 excluded, 28.5 s cold, 12.0 s and 12.1 s warm (0.1.0 on the same home the same day: 14.5 s and 15.4 s), peak memory 174 MiB, 63.8 GiB indexed, index 248 MiB, 143 findings (49.7 GiB), no absolute paths. `status`, `tree`, `findings`, `trends`, `history`, `grew`, `unexplained` exit 0. `tree ~/.ssh`: sizes `null`, `excluded`, `incomplete: true`. `estimated_total` of a 3-entry root: 0 on the first scan, 3 on the next. `auto-delete status`: off, not registered, nothing due; `--items` prints `[]`. `service status` with a private home: never run | `test_terminal.py` (from `06919e2`) with the CI binary: 5 of 5; `qualify-delete.py` in a throwaway home: 7 of 7, none skipped | Not recorded | Passed on WSL2. Not done: the signed 0.2.0 package (launcher, signature, tamper), turning auto delete on and off, the interface by hand |
| Oldest supported kernel (openat2, Linux 5.6) | **Not available** | Not run | Not run | — | **Missing**. Lowest kernel observed: 5.15. The error for a kernel without `openat2` is unit-tested only for its wording, not exercised on such a kernel |
| Service: desktop delivery contract | Owner's PC, 2026-10-19 | `notify::deliver_with` run against a stand-in `notify-send` script: argument list is exactly `--app-name=omg`, `--`, the title and the text; text with shell metacharacters is not executed; a missing program is reported, not fatal | — | — | Passed. Delivery to a real desktop is **not** verified: the owner's `notify-send` has a library error and WSL has no notification daemon |
| Service: second account | Owner's PC, Docker (root in `ubuntu:24.04`, client as `nobody`), 2026-10-19 | A connection from another user to a deliberately world-connectable socket got no answer, `rejected_peers` was 1 and the request was never handled (`a_connection_from_another_user_is_dropped_without_an_answer`); also runs in CI on `ubuntu-24.04` with `sudo -u omgother` | — | — | Passed |
| Kernel without `openat2` (simulated) | Owner's PC, 2026-10-19 | `scripts/check-no-openat2.sh`: with `openat2` returning `ENOSYS` through a seccomp filter, `omg scan` stops with "openat2 is unavailable: omg needs Linux 5.6 or newer" and creates no database | — | — | Passed as a simulation on kernel 5.15. A real kernel older than 5.6 is still untested |
| Delete qualification through the interface (`scripts/qualify-delete.py`, debug build of the branch) | GitHub `ubuntu-22.04` (kernel 6.8), `ubuntu-24.04` and `ubuntu-24.04-arm` (kernel 7.0), ext4 runner disk; Btrfs loop image (`scripts/fs-sandbox.sh btrfs up`) on `ubuntu-24.04`; run 43678086940, 2026-11-15 | Not part of this run | 7 of 7 on each: Esc keeps the file; "Yes" deletes only the confirmed file; a `.pem` is refused with no question; a 220-item folder is deleted whole; links inside a deleted folder are removed as links and their targets keep their content; deleting one name of a hard-linked file keeps the other; a file replaced between the question and "Yes" is skipped | Btrfs: reported | Passed on hosted runners. Runs in CI on every Linux leg |
| XFS (loop image) | [Hosted Ubuntu 24.04](https://github.com/akramcodez/oh-my-gigabytes/actions/runs/51267639324/job/158364724971) | Scan passed | Web API rejected delete preparation and both files remained intact | No separate check | Debug build passed. Repeat with signed release. |
| FUSE, cloud, network mounts (sshfs, rclone, gvfs) | Not tested | Expected to be refused by root acquisition (filesystem allowlist); not verified | Not run | — | **Missing** |

## Requirements observed (not yet proven minimums)

- `openat2` with `RESOLVE_NO_SYMLINKS | BENEATH | NO_XDEV` is used for every root and descendant walk. The oldest kernel that provides it has not been tested.
- The state directory must be owned by the current user with mode 0700 (checked on every open).
- Release binaries are built in a glibc 2.28 container and need glibc 2.28 or newer (measured, see above). A development build made on a newer distro needs that distro's glibc.
- Filesystem families accepted for scanning: ext2/3/4 (`0xef53`), XFS (`0x58465342`), tmpfs, Btrfs. All others are refused at root acquisition. Permanent delete is never offered on XFS.

## Known limits in this matrix

- Birth time is reported on tmpfs and Btrfs here, and by `stat -c %w` on the ext4 root of this WSL2 host (2026-10-15). Where birth time is missing, OMG refuses to save or delete the item; it no longer falls back to identity alone (WP05).
- Btrfs shared extents and snapshots mean freed space can be smaller than the indexed size. The UI and docs say so; Btrfs deletion is not qualified.
- Service: `notify-send` on this host fails with a libnotify symbol error (`undefined symbol: notify_notification_get_activation_app_launch_context`). The D-Bus notification server itself accepted a test message, so the failure is in the local `notify-send` binary. Service desktop notifications are therefore **not verified**.
- WSL2 virtual disks: reclaiming space after deletion is an explanatory note only. OMG never compacts disks.

## What would move a profile to qualified

1. Native ext4 host: full test suite, the cleanup race suite and the ignored Btrfs-style suites run against an ext4 root, with results recorded.
2. Each enabled capability's race and failure tests (WP05) passing on that profile.
3. A reviewed constant or table entry that maps the profile to `qualified`, tied to this document.
4. The release manifest and `omg doctor` updated in the same change (`assemble-release.js`, `verify.js`, `release.test.js`).

## Auto delete

Auto delete (D16, [evidence.md](evidence.md)) registers the systemd user units `omg-auto-delete.service` and `.timer` and notifies through `notify-send`. The unit contents are tested with a fake `systemctl` (`tests/scheduled.rs`) on the Linux CI runners only; no timer run, desktop notification or battery check has been seen on a real Linux machine.
