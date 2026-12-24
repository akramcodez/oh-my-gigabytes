# Evidence

What was verified for behaviour that is not specific to one platform. Platform pages: [Linux](linux-qualification.md), [macOS](macos-evidence.md), [Windows](windows-evidence.md). The earlier phase, planning and research pages were removed to keep the repository small; they are in Git history at `970809b`.

## Web playground URL (2026-12-24)

On macOS 27.2.1 arm64 with Node 22.23.4, from `website/`, `node --test scripts/playground.test.mjs` passed both tests. `npm run lint`, `npm run typecheck` and `NEXT_TELEMETRY_DISABLED=1 npm run build` passed. Against `node_modules/.bin/next start -H 127.0.0.1 -p 43841`, `curl -sSI http://127.0.0.1:43841/playground/web` returned 200 with HTML. `curl -sSI 'http://127.0.0.1:43841/playground/web.html?from=share'` returned 308 to `/playground/web?from=share`. The homepage and docs linked to the clean path. The script, stylesheet and both theme icons returned 200. Browser navigation with an existing fragment was not tested.

## 0.4.1 signed release (2026-12-24)

The [public release](https://github.com/akramcodez/oh-my-gigabytes/releases/tag/v0.4.1) points to `e7136c7`. From the local release folder, `node registry.cjs` (a session-only script) checked that all five npm packages had `latest` set to 0.4.1 and compared each downloaded tarball byte for byte with the signed release files. All five matched. On macOS arm64, `npm install -g --prefix "$PWD/npm-check" --ignore-scripts --prefer-online oh-my-gigabytes@latest` installed two packages. `npm-check/bin/omg --version` printed `omg 0.4.1` and `npm-check/bin/omg --state-dir "$PWD/state" doctor` reported `development-unqualified`.

Commit `e7136c7` passed [Checks](https://github.com/akramcodez/oh-my-gigabytes/actions/runs/51505166084). [Release build](https://github.com/akramcodez/oh-my-gigabytes/actions/runs/51506561541) produced four binaries and a dependency inventory. Each binary passed `gh attestation verify "$binary" --repo akramcodez/oh-my-gigabytes --source-digest e7136c7fe5db61a437eafb7a5513d4086675638d --signer-workflow akramcodez/oh-my-gigabytes/.github/workflows/release.yml`. All 13 GitHub draft asset digests matched the local files.

On macOS 27.2.1 arm64 (APFS, Node 22.23.4), with `d` set to the release folder, these commands tested the signed offline build.

```sh
npm install --global --prefix "$d/mac" --ignore-scripts --offline "$d"/signed/offline/*darwin*.tgz
python3 scripts/qualify-delete.py --binary "$d/mac/lib/node_modules/oh-my-gigabytes/vendor/darwin-arm64/omg" --root "$d" --report "$d/mac.json"
```

The launcher reported `omg 0.4.1`. All eight scenarios passed in disposable homes. [Install smoke test](https://github.com/akramcodez/oh-my-gigabytes/actions/runs/51507449817) ran with `source=release`, `release_tag=v0.4.1` and `previous_tag=v0.4.0`. All seven runners passed. Ten reports recorded 73 passes, no skips and no failures, including one scan and refusal check on XFS. Every report and the local run matched its signed binary SHA-256. The [remaining platform checks](release.md#not-passed-yet) still apply.

On the same Mac, the built-in browser showed the logo rising above the right side of a notification after adding a disposable file to OMG Trash in `omg web --no-open`. In `website/`, `npm ci --no-audit --no-fund`, `npm run lint`, `npm run typecheck` and `NEXT_TELEMETRY_DISABLED=1 npm run build` passed.

## Web toast and scan animations (0.4.1)

On macOS 27.2.1 arm64 with Rust 1.95.0, `node --check crates/omg-cli/src/web/assets/app.js` and `cargo test --locked -p omg-cli` passed (58 unit and 11 integration tests). These checks do not verify motion in a browser. Cross-platform checks and signed release tests remain pending.

## Earlier 0.4.1 candidate

Based on `caf2696` after [all 13 PR checks](https://github.com/akramcodez/oh-my-gigabytes/pull/115/checks) passed. On macOS 27.2.1 arm64 with Node 22.23.4, `cargo fmt --all -- --check` and `cargo build --offline -p omg-cli --locked` passed. `target/debug/omg --version` reported `omg 0.4.1`. `cargo test --offline -p omg-cli --locked` passed 69 tests. With the build directory linked at `target`, `node --test packages/oh-my-gigabytes/test/release.test.js` passed 24 tests including the native offline installation. One test requires Linux x64. Candidate CI, release artifacts, production signing and signed release smoke tests remain pending.

## Web folder navigation (0.4.1)

On macOS, `cargo build --offline --locked -p omg-cli` and `cargo test --offline -p omg-cli --locked` passed (69 tests). In `omg web --no-open`, the built-in browser showed the primary hover colour, single-click navigation at the row centre and chevron, Shift-click inspection and parent navigation. A local timing probe (`python3 ../dirbench.py "$CARGO_TARGET_DIR/debug/omg"`, session-only script) made four sequential GETs to `/api/dir` for each of five directories in a 651,006-entry index. Median response time including JSON decoding went from 45 to 8.5 ms. This excludes browser rendering. Windows and Linux remain unverified for this change.

## Trash suggestions and bulk review (unreleased)

On macOS 27.2.1 arm64, APFS, Rust 1.95.0 with a canonical private TMPDIR, `cargo test -p omg-core --locked --test cleanup --test suggestions --test windows --test scanner --test rollup` passed 99 tests (zero Windows tests ran). `cargo test -p omg-cli --locked` passed 69 tests. A mixed plan deleted two disposable old session transcripts and a dependency tree while preserving a recent transcript, memory, project manifest and source. The same three targets passed individual review. A home rescan reported one saved test cache, matching both interfaces despite dismissed suggestions. Coverage includes manual application data saves, separate protected-folder review and a refused parent selected before or after an eligible child. `cargo fmt --all -- --check` and `cargo clippy --locked -p omg-core -p omg-cli --all-targets -- -D warnings` passed, including Clippy with `--no-default-features`.

After `cargo build --locked -p omg-cli`, `python3 -I scripts/qualify-delete.py --binary "$PWD/target/debug/omg" --root "$TMPDIR" --report "$root/result.json"` passed all eight disposable terminal and Web scenarios with root set to the scratch directory. No native Linux or Windows verification for these changes.

## Linux directory boundary checks (2026-12-23)

Tested against base `5af99e2` with Rust 1.95.0. On a disposable Linux arm64 VM (6.8.0-117-generic, ext4), built with `cargo test --locked -p omg-core --test cleanup --test scanner --test rollup --no-run` and ran each resulting test binary with `--quiet` as an ordinary user. 93 passed. The mount and Btrfs tests were ignored by default. In a private mount namespace in that VM, ran `sudo unshare --mount --propagation private "$cleanup_test" --ignored --exact linux_directory_boundaries` on the reviewed test binary. The extra test passed. Both automatic and confirmed deletion skipped the folder, both files remained and a fresh scan excluded the mount. Btrfs and older kernels remain untested for this change.

On macOS 27.2.1 arm64, APFS, `cargo test --locked -p omg-core --test cleanup --test scanner --test rollup` passed 96 tests with a canonical TMPDIR. `cargo clippy -p omg-core --all-targets --locked -- -D warnings` passed on both systems and additionally with `--no-default-features` on Linux. No production-signed build tested.

## Permanent deletion release checks (2026-12-23)

On Apple silicon, macOS 27.2.1 (Darwin 27.2.0), APFS, Rust 1.95.0 and Node 22.23.4, tested the CLI sources at `cf982a8` with a canonical `TMPDIR`, `OMG_REQUIRE_DISK_IMAGES=1` and `OMG_NO_UPDATE_CHECK=1`. Ran `cargo fmt --all -- --check`, `node --check crates/omg-cli/src/web/assets/app.js`, `cargo clippy -p omg-cli --all-targets --locked -- -D warnings` and `cargo test -p omg-cli --locked`. Repeated Clippy and tests with `--no-default-features`. Both passed, with 68 and 64 tests respectively. After `cargo build -p omg-cli --locked`, `python3 -I -m unittest discover -s tests -p 'test_*.py' -v` passed five terminal tests and skipped three Windows tests.

Used `scripts/assemble-release.js` with `--variant full --target darwin-arm64 --version 0.4.0`, the debug binary and a disposable signing key. Packed and installed the private offline wrapper with npm into a temporary prefix containing spaces. The launcher printed `omg 0.4.0`. Ran `python3 -I scripts/qualify-delete.py --binary "$prefix/lib/node_modules/oh-my-gigabytes/vendor/darwin-arm64/omg" --root "$q" --report "$q/signed.json"` in disposable homes. All eight scenarios passed with no skips, including Web API cancel, confirm and rescan. Binary SHA-256 was `03be45541f2bf7741dc8e2c55f36614b01876cd2c8a935012f936b22d1c00874`. Browser rendering, the final production-signed install, upgrade and [hardware checks](release.md#not-passed-yet) remain outstanding.

## Web mode default theme (2026-12-23)

On macOS 27.2.1 with Node 22.23.4, ran `node --check crates/omg-cli/src/web/assets/app.js`. A one-off Node VM check of `theme()` and `applyTheme()` passed eight combinations of light and dark system preferences with no saved choice, Light, Dark or Auto. It checked the theme attribute, icon URL and toggle title. In `website`, ran `node scripts/web-playground.mjs` and `node --test scripts/playground.test.mjs` (2 passed). Browser rendering was not tested for this change.

## Web mode README screenshots (2026-12-23)

Captured Overview in both themes at 1776 by 1032 using the public playground and sample data. On macOS 27.2.1 arm64 with Node 22.23.4, used `node scripts/assemble-release.js` for a private `darwin-arm64` 0.4.0 build with a disposable test key. Ran `npm pack --offline --ignore-scripts` on the standard wrapper, offline wrapper and platform package. For all three, `tar -xOf "$file" package/README.md | cmp - packages/oh-my-gigabytes/README.md` matched. The public npm page will reflect the new README after publication.

## 0.4.0 candidate (2026-12-23)

On Apple silicon with macOS 27.2.1, APFS, Rust 1.95.0 and Node 22.23.4, the local candidate reported `omg 0.4.0`. The [cleanup and interface fixes](https://github.com/akramcodez/oh-my-gigabytes/actions/runs/51250880202) passed nine platform jobs and the supply-chain check before the version change.

With a canonical `TMPDIR`, `OMG_REQUIRE_DISK_IMAGES=1` and `OMG_NO_UPDATE_CHECK=1`, ran `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked --no-fail-fast` and `cargo build -p omg-cli --locked`. Repeated Clippy, tests and build with `--no-default-features`. Formatting and Clippy passed. Rust passed 239 tests by default and 150 in analysis-only mode. Local CLI smoke checks passed 26 and 24 respectively with unchanged fixtures.

Using the default debug build in isolated test directories, `python3 -I -m unittest discover -s tests -p 'test_*.py' -v` passed five terminal tests and skipped three Windows tests. `python3 -I scripts/qualify-delete.py --binary "$q/checked" --root "$q" --report "$q/results.json"` passed seven of seven APFS scenarios in a disposable directory. `node --test packages/oh-my-gigabytes/test/release.test.js` passed 24 and skipped one. The signed candidate packages and the [hands-on Mac checks](mac-final-check.md) remain outstanding. Cleanup remains `development-unqualified`.

## Playground navigation and shared theme (2026-12-23)

On macOS 27.2.1 arm64 with Node 22.23.4, ran `node --check crates/omg-cli/src/web/assets/app.js` and in website ran `node --test scripts/playground.test.mjs`, `npm run lint`, `npm run typecheck`, `npm run build` and `cmp public/playground/app.css ../crates/omg-cli/src/web/assets/app.css`. Both tests passed and 38 pages built. With `npm run dev -- --hostname 127.0.0.1 --port 4328`, followed the homepage link to the Web mode guide, the sample playground and back. Checked light and dark changes from each side with eight same-origin tabs after reloading older pages. Viewed the generated headers at 320 and 431 CSS pixels in local frames. Other browser engines were not tested.

## Release review after the Web playground (2026-12-23)

Tested on Apple silicon, macOS 27.2.1, APFS, Rust 1.95.0 and Node 22.23.4. Started from PR 104 at `515f109`. The [nine platform jobs and supply-chain checks](https://github.com/akramcodez/oh-my-gigabytes/actions/runs/51248058099) passed there **before** these fixes. The combined local Rust changes at `c0a8226` passed 239 default and 150 analysis-only tests. The release version was still 0.3.0.

```sh
export TMPDIR=$(cd "$TMPDIR" && pwd -P)
export OMG_REQUIRE_DISK_IMAGES=1 OMG_NO_UPDATE_CHECK=1
cargo fmt --all -- --check
git diff --check 515f109
node --check crates/omg-cli/src/web/assets/app.js
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --locked --no-default-features -- -D warnings
cargo test --workspace --locked --no-fail-fast
cargo test --workspace --locked --no-default-features --no-fail-fast
cargo build -p omg-cli --locked --no-default-features
cargo build -p omg-cli --locked
python3 -I -m unittest discover -s tests -p 'test_*.py' -v
python3 -I scripts/qualify-delete.py --binary "$q/checked" --root "$q" --report "$q/results.json"
node --test packages/oh-my-gigabytes/test/release.test.js
(cd website && node --test scripts/playground.test.mjs && npm run lint && npm run typecheck && npm run build && cmp public/playground/app.css ../crates/omg-cli/src/web/assets/app.css)
```

Used a shared Cargo target directory and a private scratch directory `$q`. Copied the default binary to `$q/checked` and to the test trees' `target/debug/omg`. Five Unix PTY tests passed and three ConPTY tests skipped. All seven APFS scenarios passed. The launcher passed 24 tests including offline install, scan, reinstall and uninstall using a throwaway key. One Linux x64 test skipped. Both playground tests passed and the site generated 38 pages.

Before the fixes, isolated tests reproduced deletion of a newly added protected file after single-folder review, removal of a held child via its parent in an automatic run, and a temporary saved entry left after interrupting a terminal review. The corresponding regressions passed after the fixes. The cleanup suite passed 80 tests. The Web tests include cancellation, an expired plan, mismatched identity and shutdown. A private CLI smoke script ran 26 commands on the default build and 24 on analysis-only, checking that the sample tree was unchanged and no jobs were registered.

With a disposable HOME, XDG_CONFIG_HOME and state directory, ran `omg --state-dir "$q/state" web --no-open`. In the built-in browser, a cancellation preserved the 55 MiB fixture and a confirmed deletion removed only that folder and recorded it in history. During the fix, a second confirmation refused a changed folder and the protected files matched the backup. Reload cancelled a pending review. The final analysis-only Web build scanned 65,839 entries with zero errors, offered no permanent delete in Trash and retained scan 1 after scan 2 was cancelled. Verified the stopped database with `sqlite3 "file:$q/readonly-web/index.sqlite?immutable=1" 'select id,state from scans; select * from active;'`. In a separate PTY run, cancelling a rescan retained scan 1 and retry published scan 3.

The patched Linux and Windows builds, real scheduler registration, forced process termination, live Docker removal, external drives, iCloud and production-signed artifacts remain unverified in this pass. Permanent deletion remains development-unqualified.

## Dropdowns and interface cleanup (2026-12-23)

On macOS 27.2.1 arm64 with Node 22.23.4, repeated the commands below with `TMPDIR=$(cd "$TMPDIR" && pwd -P) cargo test -q -p omg-cli --bin omg --locked` for all 54 binary tests and ran `cargo clippy -p omg-cli --all-targets --locked -- -D warnings`. All passed, including both playground tests and the 38-page production build. With npm lifecycle hooks disabled, the first CSS comparison exposed a stale demo. Running the generator directly in the dev and build commands fixed the build comparison.

In the built-in browser at 350 CSS pixels, checked both themes, category clicks, tier selection with ArrowDown and Enter, and Escape in the Browse layout picker. Old tool versions with Review showed two items totalling 237.90 MiB. Other browser engines and native platform jobs were not tested in this pass.

In an isolated worktree based on `de41ba0` with a canonical `TMPDIR`, repeated the checks below with `cargo test -q -p omg-cli --bin omg --locked` and `cargo test -q -p omg-cli --bin omg --locked --no-default-features` in place of the Web filter. The default and analysis-only runs passed 54 and 51 tests respectively. Both playground tests passed, the site generated 38 pages and the generated CSS matched the embedded stylesheet.

## Website playground and shared folder rows (2026-12-23)

On macOS 27.2.1 arm64 with Node 22.23.4, the following checks passed. The 10 Web tests include a comparison of the top rows and root folder response on a sample scan. Both playground tests passed and the production website build generated 38 pages.

```sh
cargo fmt --all -- --check
TMPDIR=$(cd "$TMPDIR" && pwd -P) cargo test -p omg-cli --bin omg --locked web::
cargo build -p omg-cli --locked
node --check crates/omg-cli/src/web/assets/app.js
cd website
node --test scripts/playground.test.mjs
npm run lint
npm run typecheck
npm run build
cmp public/playground/app.css ../crates/omg-cli/src/web/assets/app.css
```

With `npm run dev -- --hostname 127.0.0.1 --port 4328`, the built-in browser opened the playground from the homepage. Checked the sample scan, five views, three Browse layouts, selection and confirmation for a 4.31 GiB sample folder, and refresh resetting its log. Checked the compact footer at 320 CSS pixels with the six-month warning enabled. Checked Overview rows at 381 and 1320 CSS pixels, including pointer hover, keyboard focus and opening a folder on the narrow screen. After unifying Overview hover and focus, reran the Web and playground tests (10 and 2 passed), the CLI build, the CSS comparison, `node --check crates/omg-cli/src/web/assets/app.js` and `cd website && npm run predev`. Verified one highlighted row across Largest items, Findings by category and Freed by OMG. At 419 CSS pixels the category highlight matched the folder tint and 8 px radius. Opening logs and temp showed one 212.40 MiB finding. The website simulates a subset of commands and uses in-memory data. These checks do not exercise native cleanup, operating system jobs or a deployed site.

## Web and terminal review checks (2026-12-22)

Ran on macOS 27.2.1 arm64, APFS, Rust 1.95.0 and Node 22.23.4 from a clean worktree based on `0a37aec`, with the project build directory reused. The private sample home, state directories and test logs were under `$q`. The system temp path was resolved before running tests.

```sh
export TMPDIR=$(cd "$TMPDIR" && pwd -P)
export OMG_REQUIRE_DISK_IMAGES=1
cargo fmt --all -- --check
node --check crates/omg-cli/src/web/assets/app.js
git diff --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --no-default-features --locked -- -D warnings
cargo test --workspace --locked --no-fail-fast
cargo test --workspace --no-default-features --locked --no-fail-fast
cp -c target/debug/omg "$q/omg-analysis"
cargo build -p omg-cli --locked
python3 -I -m unittest discover -s tests -p 'test_*.py' -v
node --test packages/oh-my-gigabytes/test/release.test.js
python3 scripts/qualify-delete.py --binary target/debug/omg --root "$TMPDIR" --report "$q/qualification.json"
wc -c crates/omg-cli/src/web/assets/*
```

The default and analysis-only suites passed 236 and 150 tests respectively, each with one ignored screen preview. Five Unix PTY tests passed and three Windows-only tests skipped. The launcher suite passed 22 and skipped three. All seven throwaway APFS scenarios passed. The four embedded assets totalled 83,156 bytes. These checks do not qualify permanent deletion for release.

Before and after the fixes, ran `cargo test -p omg-cli --locked --bin omg -- protected_paths_scroll review_lists_every_protected` and `cargo test -p omg-core --test cleanup --locked a_folder_with_more_protected_files`. All three failed before and passed after. The browser listed 50 of 60 paths and the terminal showed only six. The browser now lists all 60. Page Up and Page Down reach both ends of the terminal list while keeping Cancel selected. A folder containing 2,001 protected files no longer qualifies for the single-folder exception.

With `HOME="$q/sample"`, `XDG_CONFIG_HOME="$q/config"` and `OMG_NO_UPDATE_CHECK=1`, ran `target/debug/omg --state-dir "$q/verified-state" scan --root "$HOME"` and `target/debug/omg --state-dir "$q/verified-state" web --no-open`. Repeated with `"$q/omg-analysis"` and `"$q/readonly-state"`. The final sample had 696 entries, eight findings and no unreadable folders. A local smoke script (`python3 -I "$q/exercise.py"`) checked 35 CLI invocations including dry runs, history, paging, mark and unmark, refused targets, themes, doctor and job status. It compared file names, sizes and modification times before and after and exercised the five terminal tabs, help and Options at 50 × 16, 80 × 24 and 140 × 40, plus the warning at 49 × 15.

In the built-in browser the five views had no horizontal page overflow at widths of 320, 390, 768, 1,023, 1,512 and 2,560 CSS pixels. Checked both themes, three layouts, a reload, Unicode names, empty and excluded folders, keyboard selection, rescan and cancellation of single and bulk reviews. All findings reset both filters. The last of the first 500 entries stayed visible after resizing. For the same 503-child folder, `omg tree Lots --offset 500` returned the last three. Both auto-delete permission reviews were cancelled. `omg doctor --json` with the private state showed no registered job and auto delete off. No real schedule, Docker removal or live update was exercised. Windows and Linux browser rendering was not tested locally.

On [the first Windows Server 2022 run](https://github.com/akramcodez/oh-my-gigabytes/actions/runs/51017392302/job/157508520230), the Browse test raced startup housekeeping for the scan lock. The test now scans its fixture before starting the server. On the same Mac, `cargo test -p omg-cli --locked --bin omg -- housekeeping_is_not_another_scan browse_distinguishes_excluded_folders_from_empty_ones` reproduced a separate false “Another scan is running” message when only the lock was held. Both tests passed after checking for a running scan, including 50 repetitions of the test binary with the same filters. The scanner still owns the exclusive lock. A local parallel cleanup test also saw a busy lock between successive deletions. It now waits for that lock in the fixture. The final full suites passed with both fixes.

In a separate analysis-only profile, ran `"$q/recheck-analysis" --state-dir "$q/scan-check" scan --root "$PWD/target/debug/incremental" --full --no-suggest` from the project root, then `"$q/recheck-analysis" --state-dir "$q/scan-check" web --no-open`. With five synthetic deletion history rows, cancelled Clear log and verified all five remained. A rescan completed with 63,326 entries and no unreadable folders. Stopped the next scan at 50,215 entries. The browser kept the previous total and a read-only check of the private index confirmed scan 2 remained active and scan 3 was cancelled.

## Full-height folder browser in `omg web` (2026-12-22)

On macOS 27.2.1 arm64 with Rust 1.95.0 and Node 22.23.4, the following checks passed.

```sh
export TMPDIR=$(cd "$TMPDIR" && pwd -P)
cargo fmt --all -- --check
node --check crates/omg-cli/src/web/assets/app.js
git diff --check
cargo clippy -p omg-core -p omg-cli --all-targets --locked -- -D warnings
cargo clippy -p omg-core -p omg-cli --all-targets --no-default-features --locked -- -D warnings
cargo test -p omg-cli --bin omg --locked --quiet
cargo test -p omg-cli --bin omg --no-default-features --locked --quiet
cargo build -p omg-cli --locked
wc -c crates/omg-cli/src/web/assets/*
```

The default build passed 50 unit tests and the analysis-only build passed 47. Both skipped the ignored terminal screen preview. The seven web tests include reopening the index after a layout change, rejecting invalid and mixed settings requests, and distinguishing excluded directories from empty ones. The four embedded files total 75,066 bytes before compression.

With `s` a private temporary directory, `HOME="$s/home"`, `XDG_CONFIG_HOME="$s/config"` and `OMG_NO_UPDATE_CHECK=1`, ran `target/debug/omg --state-dir "$s/full" scan --root "$HOME"` and `target/debug/omg --state-dir "$s/full" web --no-open`. The sample contained 67 entries and eight findings. Checked all five views, both themes, category filtering, the three Browse layouts under Options and a reload. Opened and cancelled a one-item deletion review. No deletion was confirmed.

In the built-in browser, Browse filled the window without horizontal page overflow at widths from 320 to 2,560 CSS pixels. At 1,512 × 900 the header began at y = 0 and the footer ended at y = 900. At widths 390 and 1,512 the Developer button and list item had identical bounds. Hit tests over the folder icon, middle, chevron and right edge resolved to that same button. Double-click opened the folder and the left arrow returned to its row.

With a separate synthetic home containing 501 sample projects and a nested long path, ran `HOME="$s/stress" target/debug/omg --state-dir "$s/stress-state" web --no-open` and used Start scan. The list showed the first 500 items. Its last selected row stayed visible through layout switches and resizes from 390 × 813 to 2,560 × 1,440. This was a functional check. Frame times, other browsers, native Linux and Windows, and permanent deletion were not tested in this pass.

For the subsequent Overview capacity ruler and animated footer folder on the same Mac, reran `node --check crates/omg-cli/src/web/assets/app.js`, `git diff --check`, `TMPDIR=$(cd "$TMPDIR" && pwd -P) cargo test -p omg-cli --bin omg --locked web::` (7 passed), `cargo build -p omg-cli --locked` and `wc -c crates/omg-cli/src/web/assets/*` (76,977 bytes). Reopened the private profile with the same web command. Checked light and dark themes. At 320, 557 and 1,512 CSS pixels wide, visible labels aligned with the scale to the nearest pixel. At 1,512 × 900 the fill covered 16.5004% of the scale for 16.5008% reported usage. The footer icon moved while the status text stayed at x = 60.83 px. The reduced-motion rule was reviewed in source only.

The footer now uses the box, tilted lid and three blocks from OMG's logo. On the same Mac, `git diff --check`, `TMPDIR=$(cd "$TMPDIR" && pwd -P) cargo test -p omg-cli --bin omg --locked web::` (7 passed) and `cargo build -p omg-cli --locked` passed. `wc -c crates/omg-cli/src/web/assets/*` reported 77,615 bytes. With the same private profile and web command, checked the icon in both themes in the built-in browser. At 652 × 776 the status text still began at x = 33 px to the nearest pixel. The logo and blocks had 1.8 s loops and the eyes a 3.6 s loop. Reduced motion was not tested on the device.

For the smaller header wordmark on the same Mac, `git diff --check`, `TMPDIR=$(cd "$TMPDIR" && pwd -P) cargo test -p omg-cli --bin omg --locked web::` (7 passed) and `cargo build -p omg-cli --locked` passed. With the same private profile and web command, the built-in browser measured a 52.7 px mark inside the original 62 px link at 1,512 × 900. The gap before Overview grew from 33.3 to 42.6 px and the tab stayed at x = 136.1 px. At 390 × 818 the mark measured 40.8 px inside the original 48 px link. Scan completed with 67 entries and no unreadable folders before the first progress check. The longer animation preview used simulated counts. Other browsers were not tested.

For the adaptive scan mascot, reran the command block above on the same Mac. The default build passed 51 unit tests and the analysis-only build passed 48, each with one ignored terminal preview. The eight web tests include checking the final state, count and time returned for completed, partial and cancelled scans. Embedded assets totaled 81,855 bytes.

With the same private profile and web command, clicked Scan in the built-in browser at 320 × 663 and 1,512 × 900. The 67-entry scan finished with no unreadable folders. During the finish animation the fill ended at x = 84 and 466 px respectively, inside the logo bounds of 72 to 100 and 455 to 482 px. The scan strip then disappeared. A replay with simulated counts measured 0.8 s walking and 0.34 s running cycles. On a first scan the replay showed a moving marker without a fill or percentage. A temporary check (`node "$s/scan-pace.cjs"`) exercised the page functions with simulated progress, including changes of pace, boundary turns, dismissal, reduced motion and skipping the finish animation after cancellation, partial results or failure. Long scans, cancellation and the system reduced-motion setting were not exercised live.

## A folder with key or database files deleted on its own (2026-12-13)

Deleting `~/omg-release/beta2` reported "Deleted 0 item(s)" with "1 skipped: contains a protected item (.../release-public.pem)". The review only looked for protected folder names, so the plan looked deletable and the delete then refused the key file inside. Now:

- The review (`Index::protected_inside`) finds every protected entry inside a plain folder or old project before anything runs, and refuses it up front with the reason.
- When the only protected entries are files protected by name (`policy::SECRET_FILE`, `policy::DATA_FILE`), the reason says to delete the folder on its own, and the item is listed in `DeletePlan::alone` (new JSON fields `alone`, `with_protected`, `protected`; the browser's plan also has `protected_count`).
- Chosen alone, the terminal interface offers "Delete it with the protected files…" and the browser `POST /api/delete/alone`. Both call `Index::prepare_delete_alone`, whose plan lists the protected files before the last question and deletes with `Kind::Alone` (owner decision D18 in [safety.md](safety.md)). Plans with more items, `omg clean` and auto delete never get it.
- The "Deleted" message in both interfaces says why items were skipped and, for these folders, to delete each on its own (`tui::skipped_note`).
- Links and special files inside a folder are not counted as protected items by the review, as the delete removes them without following them.

Verified on macOS 27 (APFS, Apple silicon): `a_folder_with_key_or_database_files_is_refused_up_front_and_deletable_on_its_own`, `folders_with_protected_files_selected_together_are_all_kept`, `other_protected_items_inside_still_refuse_a_folder_on_its_own` and the updated `copilot_cursor_and_gemini_sessions_come_from_store_rules` (`tests/cleanup.rs`, 77 passed), the interface tests `a_folder_with_protected_files_offers_a_delete_on_its_own_and_lists_them`, `several_folders_with_protected_files_do_not_offer_it` and `skipped_items_say_why_and_how_to_delete_them`, `cargo fmt`, `cargo clippy` (both builds), `cargo test --workspace` in both builds with `OMG_REQUIRE_DISK_IMAGES=1`, the PTY tests and `release.test.js` (22 passed). In `omg web` on a private copy of the folder: "Delete all" with a second item deleted that item and showed the reason for beta2; beta2 alone showed "Protected files inside", then the plan listing `signed/release-public.pem`, and was deleted. Not checked: Linux and Windows (CI only).

## Update from Options (2026-12-13)

Owner decision D19 in `docs/safety.md`. `crates/omg-cli/src/update.rs` runs `npm view oh-my-gigabytes@latest version` and `npm root -g` on a background thread when `OMG_NPM_ROOT` is set (the npm launcher now sets it), and `npm install -g oh-my-gigabytes@<version>` when the user chooses Update; npm runs with a 600 s timeout, 64 KiB of output kept, and its update notifier, fund and audit messages off. The install is checked by reading the new version from the package's `package.json`. The terminal interface shows the note in the status line and the Options menu (first choice "Update to X"); `omg web` serves `GET`/`POST /api/update` behind the same session token, `Origin` and `Host` checks, and Options gets an Update row with a dot on the Options button.

Verification on macOS (Apple silicon), default build: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked` (new tests: version comparison including a current pre-release, no check without the launcher, a fake npm for a global install, a copy outside the global folder, npm refusing to write, the same release; the Options menu offers Update only when npm can install it; the web routes need the token and refuse a POST with nothing to update). By hand with a private state folder, a fake `npm` on `PATH` reporting 9.9.9 and `OMG_NPM_ROOT` pointing at its global folder: in `omg web` (built-in browser) the toast and Options row appeared, Update showed "Updating to 9.9.9..." then "Updated to 9.9.9. Quit and start omg again to use it." and npm received `install -g oh-my-gigabytes@9.9.9`; in the terminal interface (PTY) the status line, the menu's first choice and the same two messages appeared. Not verified: a real install from the npm registry (no newer release than 0.3.0 exists yet), Linux (CI only) and Windows, where omg shows the command instead of installing.

## `omg web`: the interface in a browser (2026-12-06)

Owner decision of 2026-12-06 in `docs/safety.md`. `omg web [--port N] [--no-open]` (`crates/omg-cli/src/web/`) serves a page in the website's style (Overview, Browse, Findings, OMG Trash, Deleted, Options) from a small HTTP/1.1 server in the binary: one request per connection, 16 KiB of headers and 64 KiB of body at most, no chunked bodies, 10 s timeouts, at most 32 connections. The page, script, style and icon are compiled in with `include_str!`; there are no new runtime dependencies besides `getrandom` (already in the lock file through `tempfile`). The server shares the terminal interface's worker helpers (`worker::summary`, `row_marks`, `stage_delete`, `grant_auto_delete`, `auto_delete_off`) and holds one `Index`, so delete plans it issues are the only ones it accepts.

Verification on macOS (Apple silicon), default build: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (also `--no-default-features`), `TMPDIR=$(cd "$TMPDIR" && pwd -P) cargo test -p omg-cli --bin omg web::` (4 tests: wrong `Host` or `Origin` refused, the link code works once, the API needs the token, a change needs `Origin`, JSON and a same-origin fetch, a forged fingerprint is refused, auto delete periods are checked). By hand against a private state folder and a test folder in the home folder, with `curl`: the second use of the link code was refused; adding to OMG Trash, a delete review then cancel (the item left OMG Trash again and nothing was deleted), a delete review then confirm (the folder was removed, the Deleted log and freed total updated), replaying that fingerprint (refused) and a scan started and finished from the page all behaved as in the terminal interface; responses carried the security headers. Not verified: Linux and Windows (CI builds and runs the unit tests only), browsers other than the one used by hand, and Docker removal from the page.

## Every unprotected finding goes to OMG Trash; shorter interface text (2026-12-06)

Owner decision of 2026-12-06 in `docs/safety.md`. `Index::suggest` now skips only protected findings and project output under 500 MB worked on within 7 days; `aged_suggestion`, `AGED_SUGGESTION_DAYS` and `ARCHIVE_EXTENSIONS` are gone. Auto delete gives `Standing::ByHand` to items of `LISTED_ONLY_CATEGORIES` and `AGED_LISTED_ONLY` whatever the permission, so a scan adding them never lets an automatic run delete them.

Interface: OMG Trash rows lost the "suggested by scan" tag and the bracketed explanations ("left for you", "delete by hand"); Findings rows show only the first sentence of a reason without parentheses or the size floor (`brief` in `tui/render.rs`; the details view keeps the whole text); the active tab is shown by its number, underlined, instead of a dot that sat below the line in some fonts; the status line says "item(s) waiting in OMG Trash". Removing a line from the Deleted log (`u`, `U`) or an item from OMG Trash now drops the rows at once instead of after the worker's refreshed summary arrives, which had left them on screen for a moment after the message said they were gone.

Verification on macOS (Apple silicon), default build: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` (also `--no-default-features`), `TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked` (all pass). Fourteen tests in `tests/cleanup.rs` that expected listed-only kinds to stay out of OMG Trash now expect every unprotected finding (`unprotected` helper); the TUI test for `u`/`U` checks the rows leave the list before the worker replies. Linux and Windows run in CI only.

## Full feature pass: worktree totals and OMG Trash warning tags (2026-12-03)

Environment: macOS on one Apple silicon Mac, a debug build, a throwaway home folder and a private state directory (fixture: Electron app caches and `IndexedDB`, old and fresh videos, a screen recording, duplicate copies, a stale `.claude/worktrees/agent-a1` with `target`, an electron-builder `release`). Every CLI command (`scan`, `status`, `tree`, `findings --offset`, `trash --add/--remove/--refresh`, `ignores`, `cleanup --dry-run`, `history`, `clean`, `grew`, `unexplained`, `trends`, `doctor`, `catalog status/draft`, `theme`, `schedule status`, `auto-delete status`, `docker`, `prune`) and every interface view (Overview, Browse, Findings with details, OMG Trash, Deleted, options menu, shortcuts) were run through a pseudo-terminal.

Two bugs fixed:

- A stale agent worktree was counted twice: its `target` became a `stale_dependencies` finding before the worktree itself was found, so the worktree finding contained it and the explained total in `omg status`, Overview and Findings was too high (473.01 MiB explained for 413 MiB of data in the fixture). `Index::findings_in` now finds agent worktrees before stale dependencies; the fixture reports 413.01 MiB. Test: `a_stale_agent_worktree_is_one_finding_and_its_output_is_not_counted_again` (fails on the previous code).
- OMG Trash rows tagged every warned item "in a Git repo", including application data, old projects and iCloud folders. The tag now follows the warning (`warning_tag` in `tui/render.rs`, unit tested).

Commands: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` (default and `--no-default-features`), `TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked`, the PTY tests and `node --test packages/oh-my-gigabytes/test/release.test.js`. Not verified here: Linux and Windows (CI only), Docker removal (no engine running).

## Old videos, duplicate files, agent worktrees, release output, application caches (2026-12-03)

Owner decision 2026-12-03 in `docs/safety.md`. New discovery kinds in `catalog/media.rs`:

- `old_media` (listed only): videos of 10 MB+ unchanged 90 days directly in the home folder, in Desktop, Documents, Downloads, Movies or Videos and Pictures, and on macOS in the screen recordings folder; never inside an app package such as a Photos library or a hidden folder. `policy::private_library` no longer protects files directly in `group.com.apple.screencapture/ScreenRecordings`.
- `duplicate_files` (listed only): files of the same size whose names match after removing ` (n)`, ` copy` and ` copy n`; the one outside Downloads, then the oldest, then the shortest path is kept.
- `agent_worktrees` (listed only): Git worktrees (a `.git` file at the root) under `.claude`, `.codex`, `.cursor` and `.gemini`, unchanged 30 days. Build output inside an agent worktree is now found even though a parent folder is hidden.
- `project_build_output` also takes `release` beside `package.json` when it holds `builder-debug.yml` or `builder-effective-config.yaml` (electron-builder output), even in an active repository.
- `app_data_caches` (category `app_caches`, suggested): named cache folders inside application data, deleted as a cache. `app_data_items` (category `app_data`, listed only): other direct items of 100 MB+ of an app folder; on macOS every path in `Application Support` gets a warning.
- Findings of `old_media`, `duplicate_files` and `large_file` say how long they have been unchanged. The macOS partial-scan hint names the Photos and Photo Booth libraries and Full Disk Access.

Not added: project `.cache` folders of downloaded data, because nothing in a listing proves they are only a cache.

Tests (`tests/cleanup.rs`): `old_videos_in_personal_folders_are_listed_deletable_and_never_suggested`, `copies_of_a_download_are_listed_keeping_the_one_outside_downloads`, `old_agent_worktrees_are_listed_and_build_output_inside_them_is_found`, `electron_builder_release_folders_are_build_output_even_in_an_active_repository`, `application_caches_go_to_omg_trash_and_other_app_data_is_listed_with_a_warning`; `tests/suggestions.rs` checks the ten listed-only categories.

Environment: macOS 27.2.1 (Darwin 27.2.0), Apple silicon, APFS, Rust 1.95.0, Node 22. Verification: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo test --workspace --locked` all pass (`tests/cleanup.rs` 73); `python3 -m unittest discover -s tests -p 'test_*.py'` OK (3 skipped); `node --test packages/oh-my-gigabytes/test/release.test.js` 21 passed. A read-only release build run against the owner's home folder with a private state directory found a 2.6 GB `target` in an agent worktree, a 1.1 GB electron-builder `release` folder, application caches of 0.4 to 1.2 GB, application data items with `flow.sqlite` still protected, screen recordings as deletable and both Downloads copies of a video kept elsewhere in the home folder.

Not passed yet: no video on that Mac was 90 days old, so `old_media` was seen only in tests; Linux and Windows run only in CI.

## Auto delete checks every finding for the wider permission (2026-11-29)

Since #65, downloads, copies, models and developer data in OMG Trash wait for the wider permission (`include_risky`) before auto delete takes them. `toolchain_paths` in `cleanup/auto.rs` decided which items those are from `findings_in(1000, 0, false, home)`, so it missed any such item that ranked past the first 1000 findings, or whose finding the user had ignored. Such an item was `Due` and auto delete would have deleted it without the wider permission. Never released: #65 is not in a published version.

- `toolchain_paths` now reads every page of findings, ignored ones included (the full list is memoized, so the extra pages cost nothing).

Verified on WSL2 (Ubuntu 24.04.3, kernel 5.15.167.4, ext4, Rust 1.95.0):
- New test `an_ignored_download_in_omg_trash_still_needs_the_wider_permission` (`tests/cleanup.rs`): an old installer added to OMG Trash by hand with its finding ignored. Before the fix its standing was `Due`; now `NeedsPermission`, `auto_run` deletes nothing and the file stays.
- A one-off reproduction, not committed because it needs about 12 GB: 1001 old 12 MB installers and one 11 MB installer in `Downloads` (reserved with `fallocate`), the 11 MB one added by hand. `findings_in` returned 1000 findings without it, and its standing was `Due`; with the fix it is `NeedsPermission`.
- `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `cargo test --workspace --locked` and `--no-default-features`, all pass (`tests/cleanup.rs` 65); `python3 -m unittest discover -s tests -p 'test_*.py'` (8, 3 skipped).

Not verified: the over-1000 case as a committed test (too much disk for CI); macOS and Windows outside CI.

## What a scan adds, written down (2026-11-28)

Owner decision D17 in `docs/safety.md` states the three groups: refused (only what would break the system or cannot be replaced), listed only, and added by a scan. `cleanup::LISTED_ONLY_CATEGORIES` (`app_leftovers`, `container_storage`, `growth`, `large_files`, `unrecognized`, `unused_apps`) is new, and `Index::suggest` checks it before the other two sets, so a category is never suggested while it is in it. `AGED_LISTED_ONLY` is now public.

Test: `every_catalog_category_is_suggested_aged_or_listed_only_on_purpose` (`tests/suggestions.rs`, every platform, both builds) parses `catalog/bundled.toml` and checks that the three sets are disjoint, that the listed-only set is exactly the six above, that the categories the catalog uses equal their union (18), and that `xcode_archives` and `conda_envs` belong to an aged category. It does not compile against main's source (the constant is new).

Environment: macOS 27.2.1 (Darwin 27.2.0), Apple silicon, APFS, Rust 1.95.0, Node 22. Verification: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `cargo test --workspace --locked --no-fail-fast` 200 passed; `cargo test --workspace --no-default-features --locked --no-fail-fast`, all tracked targets passed; `python3 -m unittest discover -s tests -p 'test_*.py'` OK (3 skipped); `node --test packages/oh-my-gigabytes/test/release.test.js` 21 passed.

Not passed yet: the Linux and Windows legs were not run locally; they run in CI.

## Big old downloads, copies, models and developer data suggested (2026-11-28)

Owner decision: big items in four listed-only categories should go to OMG Trash once unused for 30 days, on every platform. `cleanup::aged_suggestion` lets `Index::suggest` add a finding of `AGED_CATEGORIES` (`old_downloads`, `duplicates`, `ml_models`, `developer_data`) when:

- its newest change is at least `AGED_SUGGESTION_DAYS` (30) old: the subtree's `newest` from a complete rollup for a folder, the modification time for a file; an incomplete rollup never qualifies;
- its estimate is at least 1 GiB for `ml_models` and `developer_data`, 100 MB for an archive (`.zip`, `.tar`, `.tgz`, `.tar.gz`, `.tar.xz`, `.tar.bz2`, `.7z`, `.rar`) in `old_downloads`, and 10 MB otherwise;
- it is not `xcode_archives` or `conda_envs` (`AGED_LISTED_ONLY`), and the usual `suggest` rules hold (not protected, so `.dmg` images are never added; not output under 500 MB of an active project; a removed suggestion returns only after doubling, 1 GiB growth or 30 days).

Auto delete treats these like toolchains: `toolchain_paths` includes the four categories, so `standing_of` gives `NeedsPermission` without `include_risky`. The interface menu, `omg auto-delete` help, the website and the D16 bullet in `docs/safety.md` name them.

Tests (`tests/cleanup.rs`): `big_downloads_and_models_unchanged_30_days_are_suggested_but_auto_delete_needs_the_wider_permission` (a 40-day 20 MB `.pkg` and a 1 GiB+ LM Studio model are suggested; a fresh `.pkg`, a 40-day 20 MB `.zip` under the archive floor and a 60 MB Ollama folder are listed only; with auto delete on and the narrow permission both report `NeedsPermission` and a run deletes nothing) fails on main's source. `older_copies_of_release_folders_are_listed_and_suggested_after_30_days_but_never_the_newest` now expects the 60-day copy suggested and the 20-day copy and the newest not; `old_installers_in_downloads_are_listed_and_small_archives_and_disk_images_never_suggested` still expects nothing suggested.

Environment: macOS 27.2.1 (Darwin 27.2.0), Apple silicon, APFS, Rust 1.95.0, Node 22, `TMPDIR` canonical, `OMG_REQUIRE_DISK_IMAGES=1`. Verification: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `cargo test --workspace --locked --no-fail-fast` (`tests/cleanup.rs` 67); `cargo test --workspace --no-default-features --locked --no-fail-fast`; `python3 -m unittest discover -s tests -p 'test_*.py'`; `node --test packages/oh-my-gigabytes/test/release.test.js`.

Not passed yet: the Linux and Windows legs were not run locally; they run in CI. No measured Simulator, Android or .NET folders on a real machine were checked against the 1 GiB floor.

## Secret files refused (2026-11-28)

Owner decision: credentials and private keys must never be deletable (S03). Probing `omg trash --add` on a scratch home showed that names without a protected folder or extension were accepted with no warning. `policy::hard_protection` now refuses, as "credential or key file":

- exact folded names in `policy::SECRET_FILES` (18): `.netrc`, `_netrc`, `.pypirc`, `.yarnrc`, `.yarnrc.yml`, `.vault-token`, `.s3cfg`, `.boto`, `.htpasswd`, `credentials.json`, `credentials.toml`, `credentials.tfrc.json`, `client_secret.json`, `application_default_credentials.json`, `kaggle.json`, `id_rsa`, `id_ecdsa`, `id_ed25519`;
- any `.env.*` name (`.env.local`, `.env.production`; `.env.example` too, on the safe side) and `gh/hosts.yml`;
- the `.password-store` folder, and the suffixes `.p12`, `.pfx`, `.jks`, `.keystore`, `.kdbx`, `.ppk`.

Owner decision, same day: an old project must still go as a whole with its own env and key files. `policy::project_secret` holds these names (everything above except `.password-store`, which stays protected everywhere), and `cleanup::blocks` decides per `Kind` whether a protected descendant stops the target:

- `Kind::Plain` (an ordinary folder, or a project changed in the last 30 days): any protected descendant blocks, secrets included.
- `Kind::StaleProject` (new): a folder outside Git with one of `cleanup::PROJECT_FILES` (`package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod` and 16 more) whose subtree is unchanged for `STALE_DAYS` (30). Only a `SECRET_FILE` descendant is let through; a database, `.git` or anything else protected still blocks. `verdict` warns that its env files and keys go with it, and it is `one_at_a_time` like a stale repository (left out of scripted `omg clean`, and auto delete needs `include_risky`).
- `Kind::Cache` and `Kind::StaleRepo`: unchanged, only `ALWAYS_SENSITIVE` names block.
- `Index::matches_checkout` treats an untracked `project_secret` file like `CLONE_NOISE`, so an old clone whose only local files are `.env.local` or a key is still an `unused_clone` and is suggested.

The target itself is still refused when it is a secret file. Not covered: generic names such as `service-account.json`, and secrets under names OMG cannot recognize (content is never read).

Test: `known_secret_files_and_key_stores_are_protected` (`tests/policy.rs`) lists 26 protected paths and four ordinary ones (`id_rsa.pub`, a `hosts.yml` outside `gh`, `service-account.json`, `credentials.txt.bak`), and checks the new names are not `always_sensitive`. It fails on main's source. `old_projects_go_with_their_env_and_key_files_but_nothing_else_does` (`tests/cleanup.rs`) checks that the secret files alone are refused, that an old `package.json` project with `.env.local`, `config/credentials.json` and `certs/dev.p12` is deleted after the warning, that a recent project, an old plain folder with `.env.local` and an old project with `app.db` are kept, and that `node_modules` with `.env.local` goes. `an_old_clone_with_only_its_env_and_key_files_untracked_is_still_suggested` checks that a 61-day clone with only `.env.local` and `config/credentials.json` untracked is suggested and deleted, and one that also has `draft.md` is not. Two older clone tests used `.env` and `.env.backup` as their example of local work and now use plain file names. A re-run of the `trash --add` probe refuses every file it accepted before except `service-account.json`.

Environment: macOS 27.2.1 (Darwin 27.2.0), Apple silicon, APFS, Rust 1.95.0, Node 22, `TMPDIR` canonical, `OMG_REQUIRE_DISK_IMAGES=1`. Verification: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `cargo test --workspace --locked --no-fail-fast` 197 passed (`tests/cleanup.rs` 66); `cargo test --workspace --no-default-features --locked --no-fail-fast`, all tracked targets passed; `python3 -m unittest discover -s tests -p 'test_*.py'` OK (3 skipped); `node --test packages/oh-my-gigabytes/test/release.test.js` 21 passed.

Not passed yet: the Linux and Windows legs were not run locally; they run in CI.

## Application data listed only (2026-11-28)

Owner decision: an application's own folder holds its settings, sign-ins and offline files, so a scan must not add it to OMG Trash, and only big ones are worth listing. Changes:

- `unused_app_data` lists a folder only from `APP_DATA_MIN_BYTES` (1 GiB allocated, was the shared 50 MB `SUGGEST_MIN_BYTES`). Every other condition is unchanged: unchanged for 150 days, nothing protected inside, not a system name, not overlapping a known cache or toolchain. Toolchains, app caches and build output keep 50 MB.
- `unused_apps` left `cleanup::SUGGESTED_CATEGORIES`, so `Index::suggest` never adds application data, and `omg clean --category unused_apps` is refused like any other listed-only category. Rows a scan added before stay `source='auto'` and are dropped by the existing "no longer suggested" step of the next `suggest`; rows the user added stay.
- Adding the folder by hand still works on every platform: `verdict` gives it the application data warning and the confirmed plan deletes it. Auto delete still needs `include_risky` for it (`one_at_a_time`).
- Rule `dev.unused.app-data` revision 2: explanation and warnings say 1 GB and "listed only".

Tests: `apps_untouched_for_five_months_are_listed_from_1_gib_never_suggested_and_deletable_by_hand` (`tests/cleanup.rs`, Linux and macOS) writes real data (the floor counts allocated bytes, which a sparse file lacks): three folders just over 1 GiB (old, recent, old with a database) and three of 60 MB (old, `Trash`, hidden). It checks that nothing is suggested, that Findings lists only the old 1 GiB folder, and that a hand-added plan with a build folder deletes both with the warning. Against main's source it fails: the old 1 GiB and the old 60 MB folders were suggested. `appdata_is_listed_from_1_gib_but_only_toolchains_are_suggested_and_both_are_deletable` (`tests/windows.rs`) checks the same under `AppData\Local`, with an unused `.rustup` still suggested.

Environment: macOS 27.2.1 (Darwin 27.2.0), Apple silicon, APFS, Rust 1.95.0, Node 22, `TMPDIR` canonical, `OMG_REQUIRE_DISK_IMAGES=1`. Verification: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `cargo test --workspace --locked`, all passed (`tests/cleanup.rs` 64); `cargo test --workspace --no-default-features --locked --no-fail-fast`, all tracked targets passed; `python3 -m unittest discover -s tests -p 'test_*.py'` OK (3 skipped); `node --test packages/oh-my-gigabytes/test/release.test.js` 21 passed.

Not passed yet: the Linux and Windows legs, including the rewritten `tests/windows.rs` test, were not run locally; they run in CI.

## Interface: small terminals, dialog margins, entry count (2026-11-28)

Found by driving the released 0.2.0 interface through a PTY (WSL2) and ConPTY (Windows 11) with text snapshots of the screen:

- Below 50×16 the interface shows "OMG! Terminal too small: resize to at least 50×16 (q quits)." on one line, so at 40 columns it read "resize to at le". The message now wraps.
- In dialogs (the auto delete permission screen, the delete question), wrapped lines started at the border while the first line had a one-space margin, because the margin was a leading space in the text. The body is now drawn one column in from each border.
- The header said "N files" for `status.entries`, which counts folders too: a home of 7 files read "19 files". It now says "N entries", the word the status line already uses.

Verified on WSL2 (Ubuntu 24.04.3, ext4, Rust 1.95.0): `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `cargo test --workspace --locked` and `--no-default-features`, all pass; `python3 -m unittest discover -s tests -p 'test_*.py'` (8, 3 skipped). New test `wrapped_dialog_lines_keep_their_margin`; `every_view_renders_at_standard_sizes_without_an_index` now checks that "50×16" is readable at 40×10, and `small_terminals_drop_the_tagline_and_cut_lines_with_an_ellipsis` expects "entries". All three fail on the old `render.rs` and pass now. A PTY run of the debug build shows the permission screen with an even margin, the wrapped message at 40×16 and "22 entries" in the header.

Not changed: at widths below about 85 columns, two Overview lines (the snapshot note and the Findings summary) still wrap to the left edge.

## Standard home folders refused on Windows and Linux (2026-11-28)

Found while checking the released 0.2.0 by hand on the owner's Windows 11 PC and WSL2: in Browse, `d` on `~\AppData` or `~\Documents` (Windows) and `~/.config` or `~/Documents` (Linux) offered "Yes, delete permanently" with no warning, and in a throwaway profile "Yes" removed the whole `AppData` folder, including app settings and a browser cookie database. Only macOS refused standard folders (`standard_mac_folder`).

- `cleanup::target_checks` now refuses the folder itself on every platform, from a per-platform `STANDARD_FOLDERS` list compared after `policy::folded` (case-insensitive, components joined with `/`). Windows: `AppData`, `AppData\Local`, `AppData\LocalLow`, `AppData\Roaming`, `AppData\Local\{Microsoft,Packages,Programs,Temp}`, `AppData\Roaming\Microsoft`, `Desktop`, `Documents`, `Downloads`, `Music`, `Pictures`, `Videos`, `Favorites`, `Contacts`, `Links`, `Saved Games`, `Searches`, `3D Objects`, `OneDrive`. Linux: `.cache`, `.config`, `.local`, `.local/{bin,share,state}`, `Desktop`, `Documents`, `Downloads`, `Music`, `Pictures`, `Public`, `Templates`, `Videos`. The macOS list is unchanged. What is inside each folder is judged as before, so caches, app data folders and files inside them are still offered.
- The refusal reads "a standard Windows folder; choose what is inside it instead" (Linux: "a standard home folder"; macOS unchanged). Because `gate` uses the same check, Browse shows the folder with a lock and `d` or space refuses it before any question.

Verified on WSL2 (Ubuntu 24.04.3, kernel 5.15.167.4, ext4, Rust 1.95.0): `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` and with `--no-default-features`; `cargo test --workspace --locked` and `--no-default-features`, all pass (`tests/cleanup.rs` 61); `python3 -m unittest discover -s tests -p 'test_*.py'` (8, 3 skipped on Linux). New test `standard_home_folders_are_refused_but_what_is_inside_is_judged` (Linux, `tests/cleanup.rs`) fails on the old code (".config must be refused") and passes now. On Windows 11 25H2 natively (NTFS, Rust `1.95.0-x86_64-pc-windows-gnu` with WinLibs MinGW copied to a path without spaces): `cargo test -p omg-core --test windows --locked`, 18 passed, including the new `standard_windows_folders_are_refused_but_what_is_inside_is_judged`; the ConPTY tests with the new debug `omg.exe`, 3 of 3. Through the interface in throwaway homes (PTY and ConPTY): `AppData`, `Documents` and `.config` show a lock in Browse, `d` gives the refusal and nothing is deleted.

Not verified: the macOS build of this change outside CI; localized or redirected folders (a Documents folder moved elsewhere, XDG user directories with other names), which are not in the lists.

## Auto delete status, doctor and missing jobs; 0.1.0 known issues (2026-11-26)

- **Per item.** `omg auto-delete status --items` prints each item in OMG Trash with its `Standing` (`due`, `waiting` with the time it becomes due, `held`, `needs_permission`, `changed`, `unknown`) and a sentence. `Preview::standings` gives the interface a tag per row while auto delete is on: next run, in N days, kept, left for you, changed, not fully scanned.
- **Doctor.** `diagnose` reads the auto delete settings from its read-only connection (`cleanup::auto::diagnosis`: on, period, wider permission, plugged in only, last run). The CLI adds the auto delete job and, on macOS and Windows, the daily scan job. With a `--state-dir` that is not the default profile, a job is shown only when it passes that folder, and the Linux service unit is not shown.
- **Missing binary.** `scheduled::State` gains `executable`, `state_dir` and `executable_missing`, read back from the registered job: the plist's `ProgramArguments`, the unit's `ExecStart` (systemd quoting undone) or `schtasks /Query /XML`. Doctor prints a warning line, the interface shows one at launch while auto delete is on, and `omg auto-delete on` rewrites the job at `current_exe()`.
- **Known issues fixed.** `Index::subtree` marks an excluded folder `incomplete`, and `omg tree` prints `excluded` and `null` sizes for it. The Linux root refusal maps `ELOOP` to "PATH is a symbolic link" (the first link component), and `ENOENT`, `ENOTDIR`, `EACCES` and `EXDEV` to their own messages. `scanner::estimate_entries` uses the last complete or partial scan's `entry_count` for the same root, then the volume's inode count only for a volume root, and unknown (0) otherwise.

Verified on macOS 27.2.1 (APFS, Apple silicon), with `TMPDIR` canonical and `OMG_REQUIRE_DISK_IMAGES=1`: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `cargo test --workspace --locked` (all pass, `tests/cleanup.rs` 64, `tests/cli.rs` 11) and `cargo test --workspace --no-default-features --locked`; the pseudo-terminal tests (8, 3 skipped); `node --test packages/oh-my-gigabytes/test/release.test.js` (21). New tests: `auto_delete_status_items_explains_each_item` (`tests/cli.rs`), `a_job_whose_omg_is_gone_is_reported` (`tests/scheduled.rs`), `plist_and_systemd_arguments_read_back_exactly` and `task_xml_arguments_split_like_task_scheduler` (`tests/scheduled_parse.rs`), `a_link_as_the_root_is_named_in_the_refusal` (Linux, `platform.rs`); `tree_reports_subtree_sizes_and_rejects_escapes` now covers an excluded `.ssh`, `explicit_partial_publication_is_labelled_and_opt_in` the estimate, and the Linux doctor test the `--state-dir` case. A smoke run of `omg doctor`, with and without `--state-dir`, prints the auto delete line.

Not verified: the Windows `/Query /XML` read-back against a real Task Scheduler (only a parsed sample), the Linux link message outside CI, the interface tags and launch warning by eye, and a real npm uninstall or nvm switch with a registered job.

## Auto delete (2026-11-26)

Owner decision D16 ([safety.md](safety.md)) amends S01 and S02: a standing permission, given once after a permission screen, lets OMG permanently delete what has waited unchanged in OMG Trash for 1 day, 7 days, 1 month or 6 months. Off by default and only in builds with permanent delete.

- **Storage.** Migration 015 adds `marked.hold` and `marked.added_bytes` (the indexed size when the item was added, at least the size the caller showed). Settings live under the `auto_delete` key of `settings` (strict JSON, `deny_unknown_fields`). Deleted-log rows of a run carry `source='auto'` and are kept 200 days.
- **Eligibility** (`cleanup/auto.rs`, `Index::auto_standing`). Due only when the item has been listed the whole period, is not held (`K`), the last scan read all of it, its newest change time is not after it was added, and it has not grown by more than half or by 1 GiB. A changed item restarts its wait at its new size. Without the wider permission, whole repositories, application data (`one_at_a_time`) and toolchains are left out.
- **Run** (`omg auto-delete run`, `Index::auto_run`). At most once per 20 hours, by default only on mains power (`alert::on_battery`: `pmset -g batt`, `GetSystemPowerStatus`, Linux power supply), after a scan of the saved root that is complete or partial. Due items go through `classify`, `issue` and `delete_with_control`, the same checks as a manual delete. A watcher reads the setting every 250 ms and stops the run before its next item once auto delete is turned off. A notification (`alert::notify`: osascript, a PowerShell toast, notify-send) reports counts and sizes only.
- **Jobs** (`scheduled::Job::AutoDelete`). launchd agent `dev.omg.auto-delete` at load and every 6 hours; Task Scheduler `omg\auto-delete` every 6 hours; systemd user units `omg-auto-delete.service` and `.timer` (10 minutes after start, every 6 hours, persistent). Each runs only `omg auto-delete run`, carries omg's marker and is only overwritten or removed when it does. The scan-only service is unchanged.
- **Interface.** Options menu entry "Auto delete" with the four periods, a permission screen ("Yes, I give permission", Cancel first), and when on: turn off now, change the period, the battery rule, and the wider permission (asks again). OMG Trash shows the next run and "kept from auto delete"; the Deleted tab lists "Auto-deleted" above "Deleted by you". The report of the last run is shown once at launch.

Verified on macOS 27.2.1 (APFS, Apple silicon), with `TMPDIR` canonical and `OMG_REQUIRE_DISK_IMAGES=1`: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `cargo test --workspace --locked` (all pass, `tests/cleanup.rs` 64) and `cargo test --workspace --no-default-features --locked`; the pseudo-terminal tests (8, 3 skipped); `node --test packages/oh-my-gigabytes/test/release.test.js` (21). New tests: `auto_delete_takes_only_unchanged_items_that_waited_the_whole_period`, `auto_delete_waits_again_for_items_with_newer_files_and_stops_when_revoked`, `auto_delete_leaves_whole_repositories_unless_the_wider_permission_was_given` (`tests/cleanup.rs`), `auto_delete_cannot_be_turned_on_from_a_script` (`tests/cli.rs`), the systemd timer and separate launchd agent tests (`tests/scheduled.rs`), and the job and notification unit tests. A CLI smoke run against a private state folder: `auto-delete status` reports it off, `auto-delete run` does nothing while off, and an unsupported period is refused.

Not verified: a real scheduled run after login on any platform, notifications as shown by each desktop, the battery check on real hardware, a withdrawal that lands in the middle of a run (the watcher is exercised only by its setting check), and Linux and Windows outside CI.

## More developer leftovers, Findings total (2026-11-26)

- Store rules with discovery `tool_caches` (category `app_caches`, suggested): `dev.bazel.output-base` (Linux, `{cache}/bazel/*/*`, 30 days, 50 MB), `dev.xcode.previews` (`~/Library/Developer/Xcode/UserData/Previews`, 30 days), `dev.xcode.other-device-support` (watchOS, tvOS, xrOS and visionOS DeviceSupport, one folder per device and version, 30 days), `dev.poetry.cache` (`cache` and `artifacts` only, never `virtualenvs`), `dev.pdm.cache`, `dev.hatch.cache`, `dev.pipx.cache` (each with a Windows variant under its documented `Cache` folder; Hatch's Windows data folder is not used) and `dev.yarn-berry.global-cache`. Caches need 50 MB.
- New store kind `developer_stores` (category `developer_data`, never suggested): `dev.xcode.simulator-devices` (`~/Library/Developer/CoreSimulator/Devices/*`, 90 days, 100 MB; only folder times are read, never the device plist), `dev.vscode.cached-data` and `-linux` (older builds' `CachedData`, 30 days, 20 MB), `dev.vagrant.boxes`, `dev.dotnet.sdks` (`~/.dotnet/sdk/*`, `$DOTNET_ROOT/sdk/*`) and `dev.android.system-images` (90 days, 100 MB).
- `check_store` admits `~` roots under `Library/Developer/`, `Library/Android/` and `Android/Sdk/` in addition to dot folders; `~/Library/Preferences`, `~/Library/Developer` itself and `~/Android/Other` are still refused (tested). The catalog has 89 rules (was 72).
- Bazel's macOS default output root (`/private/var/tmp/_bazel_$USER`) is outside the home folder and not covered.
- Findings tab: the first line shows the number of listed items and their size (protected items not counted), followed by the tier filter. Checked in `tests/test_terminal.py` and `tests/test_terminal_windows.py`.

Verification (macOS 27, Apple silicon, Rust 1.95.0): `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked` 176 passed; `cargo test --workspace --no-default-features --locked` 109 passed; `python3 -m unittest discover -s tests -p 'test_*.py'` OK (3 skipped, Windows only); `node --test packages/oh-my-gigabytes/test/release.test.js` 21 passed. New test `more_developer_leftovers_are_suggested_or_listed_by_kind` checks which items are suggested and which only listed.

Not passed: the rules are tested with folders laid out as each tool documents them, not with the tools' own output. The Linux and Windows layouts are checked by CI only.

## `omg trash --add/--remove`, partial-scan hint, changelog (2026-11-26)

- `omg trash --add PATH` and `--remove PATH` take a path that is absolute or relative to the working directory, refuse one outside the scanned root or with `..`, and call the same `Index::mark` and `unmark` as the interface (so `verdict`, the home-only rule and the creation-time check apply). Links are not resolved. The size saved is the folder's `dir_totals` total, or the file's own size.
- When the interface opens after a partial scan it says how many folders could not be read, with the macOS privacy hint; the header reads `partial (N unreadable folders)`.
- `omg clean`'s refusal for a whole project or application data now points to the interface. The website no longer says `D` skips them. `CHANGELOG.md` added.

Verification: `trash_adds_and_removes_scanned_paths_from_the_shell` (crates/omg-cli/tests/cli.rs) adds a folder by a relative path and a file by an absolute one, checks size and source, refuses `/etc`, `../escape`, a missing path and the root itself, removes one, and checks nothing on disk changed. Run with the full suite below on macOS 27.2 (Apple silicon).

Not passed: the partial-scan message and header were not checked in a real terminal; Linux and Windows run in CI only.

## `D` takes everything listed; removed suggestions return (2026-11-26)

- Owner decision 2026-11-26: the interface's `D` deletes every item in OMG Trash after its one confirmation, whole repositories and application data included. `one_at_a_time` now applies to scripted plans (`omg clean`) only. Every other gate is unchanged: `cleanup::verdict` denials, protected or sensitive items inside a folder, missing creation times, and the revalidation in `delete_permanently`. Repository and application data warnings stay on their plan items.
- A suggestion removed from OMG Trash used to stay out forever (`marked.dismissed=1`), so caches that refill on their own (npm `_cacache`, `.cargo/registry`) disappeared from the list for good. `unmark` now stores the removal time in `dismissed`, and `suggest` re-adds the item once it has doubled or grown by 1 GiB since removal (`SUGGESTION_RETURN_GROWTH`), or after 30 days (`SUGGESTION_RETURN_DAYS`). Rows removed before this change hold 1 and so return on the next scan. No migration: `dismissed` was already an integer.

Verification: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked` on macOS 27.2 (Apple silicon), 174 passed. `scans_suggest_regenerable_caches_but_never_large_files_and_respect_dismissal` covers return by growth, by age and for old rows; `delete_everything_takes_projects_and_transcripts_together` and the application data test cover `D` with a repository and with application data.

Not passed: Linux and Windows run in CI only. The interface was not driven by hand for this change.

## Closing the gaps of the clone and build output work (2026-11-19)

- Same-second edits: `policy::Tracked` now also keeps the nanoseconds of each index entry and compares them when Git stored them (Git writes 0 without nanosecond support; a stored value of 0 is not compared). `Index::matches_checkout` also refuses a tracked file modified at or after the index was written, which Git itself calls racily clean and checks by content. Together they cover a same-size edit within the second of the index write. A clone whose times moved only by nanoseconds while Git ignored them is now kept out; that only loses a suggestion.
- `CARGO_TARGET_DIR` is tested end to end through the binary, so the variable stays in a child process: `a_shared_cargo_target_folder_is_found_only_where_cargo_target_dir_points` (found under a hidden folder when the variable names it and it holds `CACHEDIR.TAG`; a relative value, another tagged folder and the folder without its tag are not).
- `catalog.rs` (3,731 lines) is split: `catalog/projects.rs` (clones, project output, project activity), `catalog/toolchains.rs` (toolchains, old versions, editor extensions, conda), `catalog/apps.rs` (application caches, data and leftovers, logs and temp), `catalog/downloads.rs` (installers, older copies) and `catalog/stores.rs` (store rules, unrecognized stores, rule drafts). `catalog.rs` keeps parsing, signing, findings assembly and ignores (1,674 lines). Items keep their paths through `pub use`; a line count of the moved code shows only the new module lines and formatting changed.
- Measured on the development home folder (macOS 27.2.1, Apple silicon, release builds, 582,607 entries, a partial scan with 438 folders the terminal may not read): `omg findings` took 0.23 s real, 0.15 s user with both `main` (`feab704`) and this branch, three runs each after a first cold run of `main` at 1.07 s. This branch found one more `project_build_output` item, a 441 MiB `coverage` folder of a JavaScript project. Three calls to `Index::findings` in one process took 154 ms, then 0.45 ms and 0.37 ms from the 60 second memo.

Verification: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked` (174 passed). `local_changes_older_than_the_last_index_write_keep_a_clone_out` gained a `retimed` clone (same-size edit, time put back within the same second); with the nanosecond comparison disabled it was suggested.

Not passed: the racily clean rule has no test of its own, because a test cannot set a file's change time and the change-time check already covers every edit a test can make. Linux and Windows run in CI only.

## Clones checked against Git's index, more build output, faster findings (2026-11-19)

- `unused_clone` false positive fixed. `policy::pristine_clone` relied on change times after the last index write, so a file edited, added or removed before Git last wrote its index (for example before a `git pull` or `git status`) could leave a clone with real local work suggested for deletion. It now also parses `.git/index` (versions 2, 3 and 4, SHA-1 and SHA-256, bounded to 64 MiB) and returns the tracked files; `Index::matches_checkout` requires the scanned listing to match it exactly: every tracked file present, of the indexed kind, size and modification second, and no other file except tool output (`CLONE_NOISE`). Entries marked assume-valid, skip-worktree, intent-to-add or in a merge stage, and split or sparse indexes, keep a clone out. Only Git's own metadata is read, and Git is never run.
- A scripted `omg clean --category unused_clones` no longer deletes a repository when it is the only match: `one_at_a_time` now applies to every scripted plan, not only to plans of several items. The interface still deletes one repository at a time after its own confirmation.
- `project_build_output` also recognizes `.vite` and `.nyc_output` beside `package.json`; `coverage` beside `package.json` only with `lcov.info`, `coverage-final.json` or `lcov-report` inside (a report without them may be committed); `.vs` beside a `.sln` or `.slnx`; `Carthage/Build` beside `Cartfile` or `Cartfile.resolved`; `.swiftpm` beside `Package.swift` without a `configuration` folder (registry and mirror settings are the user's); `dist` and `build` of a monorepo package that has no `.git` of its own, when `.git` and `pnpm-workspace.yaml`, `lerna.json`, `turbo.json`, `nx.json` or `rush.json` are up to four folders above; and the folder an absolute `CARGO_TARGET_DIR` names when it holds Cargo's `CACHEDIR.TAG`, judged by its own newest change because it belongs to no one project. `policy::REGENERABLE` gained `.vite`, `.nyc_output` and `.vs`; `cleanup::proven_build_output` gained `Carthage/Build` and `.swiftpm`.
- Maintainability and cost: four copies of the entry lookup in `findings_in` now call `Index::entry_at`. `unused_toolchains` reads `dir_totals` once for all toolchains' project folder names instead of once per name. `findings_in` keeps the last full list for 60 seconds, keyed by the published scan, catalog digest, ignores, arguments, home and SQLite's `data_version` (so a scan by another process invalidates it); a delete clears it. This saves repeated work in the interface, which lists findings after every change; a single CLI call is unchanged.

Verification (macOS 27.2.1, Apple silicon, Rust 1.95.0): `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked` (173 passed); `cargo test --workspace --no-default-features --locked` (107 passed); the PTY smoke tests with a canonical `TMPDIR` (OK, 3 skipped); `node --test packages/oh-my-gigabytes/test/release.test.js` (21 passed). New tests: `local_changes_older_than_the_last_index_write_keep_a_clone_out` (an edited, an untracked and a removed file each keep a pulled clone out; a pristine clone and one with a version 4 index are suggested; a skip-worktree entry keeps a clone out; with the new check disabled the first three were suggested), `a_scripted_clean_leaves_a_whole_repository_for_review_even_when_it_is_the_only_match`, `test_coverage_bundler_caches_and_ide_state_are_found_with_their_project_file` (the new folders are found and delete; a committed-looking coverage report, `.swiftpm` with `configuration` and a package without a workspace file are not).

Not passed: the clone check compares sizes and modification seconds as Git's own racy-clean check does, so a same-size edit within the second of the index write is not seen (the change-time check still applies). `CARGO_TARGET_DIR` is not covered by a test, because setting an environment variable in the shared test process would affect other tests. The cost of findings on a large home was not measured for this change. Linux and Windows run in CI only. The section above closes these gaps.

## Deeper detection: project activity, removed apps, growth, unexplained space (2026-11-18)

Findings cover more languages and kinds of developer data, and say how recently a project was worked on. Nothing here grants deletion: every item still goes through `cleanup::verdict`, a confirmed plan and `delete_permanently`, and only home-folder paths are considered.

- Project activity: findings of project output (`project_build_output`, `stale_dependencies`) carry `activity` (`source`, `build`, `git`, Unix seconds) from the project's own listing: newest modification time of its files and folders, of its build and dependency folders, and of `.git`. The explanation says "project last worked on N days ago: files N days, last build N days, Git N days". `Index::suggest` does not add output under 500 MB (`ACTIVE_OUTPUT_MIN_BYTES`) of a project worked on within 7 days (`PROJECT_ACTIVE_DAYS`); it is still listed. Output of 500 MB or more is added even then (owner decision 2026-12-06), and auto delete still waits until it has been unchanged in OMG Trash for the whole period. Test: `big_project_output_is_suggested_with_proof_of_its_owner_and_a_size_floor_and_500_mb_even_in_use` (a 512 MB `node_modules` of a project changed today is suggested, a 60 MB `target` of one is not); it fails on the previous source.
- More project output, each only beside the file of the tool that writes it: `bin` and `obj` (`*.csproj`, `*.fsproj`, `*.vbproj`), `vendor` (`composer.json`), `vendor/bundle` (`Gemfile`), `renv/library` (`renv.lock`), `deps` and `.elixir_ls` (`mix.exs`), `.terraform` (`*.tf`), `.terragrunt-cache`, Unreal `Intermediate`, `Binaries` and `DerivedDataCache` (`*.uproject`), Unity `Library`, `Temp` and `Obj` (`ProjectSettings/ProjectVersion.txt`), `.godot`, sbt `.bloop`, `.metals` and `.bsp`, `.cpcache`, `.shadow-cljs`, `_opam`, `.cxx`, `.externalNativeBuild` and `.kotlin` (Gradle), `vcpkg_installed`, `.output`, `storybook-static`, `.pnpm-store`, `.docusaurus`, `.serverless`, `bower_components`, `elm-stuff`, `out` (Next.js or Electron Forge config), Gatsby `.cache` and `public`, `.direnv` (`.envrc`), Python caches beside `pyproject.toml`, `target` beside `build.sbt` or `project.clj`, `dist` and `build` beside an Xcode project, and any folder holding `pyvenv.cfg` (a virtualenv of any name). `policy::REGENERABLE` gained 22 names so they warn rather than lock inside a repository.
- New kinds: `go_modules` (`GOMODCACHE`, else `GOPATH`/pkg/mod; category `package_caches`), `xcode_archives` (macOS), `android_avd` and `conda_envs` (category `developer_data`, review, never suggested; conda environments need `conda-meta`, 50 MB and 90 days unchanged), `jetbrains_old_versions` (older versions of each JetBrains IDE and Android Studio, 30 days unchanged once the newest is a day old; category `old_tool_versions`), `app_leftovers` (macOS: folders of 1 MB or more in `Library/Application Support`, `Saved Application State`, `HTTPStorages` and `WebKit`, 90 days unchanged, whose name matches no application bundle in `/Applications`, `/System/Applications`, `~/Applications` or one level below; only folder names are compared, never a bundle's contents; when in doubt the app counts as installed; category `app_leftovers`, never suggested; `Library/Containers` is not looked at because policy protects it), `fast_growing` (folders that grew by 256 MB or more between the last two scans and no other kind explains; category `growth`, info) and the store rule `dev.julia.compiled`. The catalog has 72 rules (was 64).
- Go's module cache is read-only. Inside a cache root, `delete_permanently` on Linux and macOS makes a read-only folder owned by the user writable before removing its contents; elsewhere a read-only folder stays and the removal is partial, as before. Windows already ignores the read-only attribute.
- `omg unexplained [--limit N]`: the biggest folders (256 MB or more) that no finding explains, each with its size and the part left after the findings inside it, followed down while one subfolder holds at least 80% of what is left. JSON only, from the published index.

Verification (macOS 27, Apple silicon, Rust 1.95.0): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds, `TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked` (170 passed) and with `--no-default-features`, the PTY tests with a canonical `TMPDIR`, and `node --test packages/oh-my-gigabytes/test/release.test.js` (21 passed). New tests in `tests/cleanup.rs`: `output_of_more_languages_needs_its_project_file_beside_it`, `read_only_go_modules_are_found_and_deleted_whole` (a read-only folder outside a cache is kept), `emulators_old_environments_and_old_ide_versions_are_listed_but_not_suggested_on_their_own`, `data_of_removed_apps_is_listed_and_data_of_installed_ones_is_not` (macOS), `fast_growth_and_unexplained_space_are_reported_from_metadata`; `big_project_output_is_suggested_with_proof_of_its_owner_and_a_size_floor` now also checks that output of a project worked on today is listed with its activity and not suggested. On the development home folder (release build, private state): scan 7.6 s, `omg findings` 0.24 s, `omg unexplained` named folders such as a build folder inside a hidden worktree and `Library/Application Support`.

Not passed: the new kinds are tested with folders laid out as each tool documents them, not with the tools' own output. App leftover matching compares names only, so an app installed somewhere else, or named unlike its data folder, may be listed; the kind is never suggested and each item carries a review warning. Linux and Windows run in CI only.

## Wider developer detection (2026-11-18)

Findings now cover more of what development leaves behind. As before, nothing here grants deletion: every item goes through `cleanup::verdict`, a confirmed plan and `delete_permanently`.

- `project_build_output` recognizes output beside the file of the tool that writes it: `.next`, `.nuxt`, `.svelte-kit`, `.turbo`, `.parcel-cache`, `.angular`, `.expo` beside `package.json`; `dist` and `build` only beside `package.json` together with `.git`, or beside a Gradle build file, `pubspec.yaml`, `CMakeLists.txt` or `setup.py`; `target` also beside `pom.xml`; `.gradle`, `.dart_tool`, `.tox`, `Pods` (Podfile), `.build` (Package.swift), `.stack-work`, `dist-newstyle`, `_build` (mix.exs, dune-project), `zig-cache`, `.zig-cache`, `zig-out`, `cmake-build-debug`, `cmake-build-release`. The hidden-folder check now looks at the parents only, so hidden output names such as `.next` count. `policy::REGENERABLE` gained the new names, so they warn rather than lock inside a repository.
- 19 tool-cache store rules (category `app_caches`, 30 days unchanged, one item per package or version where the layout allows): Gradle wrapper distributions, Cargo Git checkouts, pub, NuGet, CocoaPods spec repositories, minikube, Terraform providers, Ivy, Coursier, Cypress, Electron, pre-commit, ccache, sccache, conda packages, npx, Android build caches, node-gyp headers; and Gradle daemon logs (`tool_logs`, 7 days, 1 MB). Not added: the Bazel repository cache (its root contains a hash, which store roots cannot match), Go modules and Bazel output (read-only files), Vagrant boxes, Android emulators and Podman (user data).
- `old_installers` (`os.downloads.old-installer`, review, category `old_downloads`, never suggested): `dmg`, `pkg`, `iso`, `msi`, `exe`, `AppImage`, `deb`, `rpm`, `zip`, `tar.gz` and similar of 10 MB or more in Downloads and its subfolders, 30 days unchanged.
- `superseded_copies` (`dev.copies.superseded`, review, category `duplicates`, never suggested): among sibling folders of 10 MB or more in the user's own folders (not hidden folders, `Library`, `AppData`, repositories or build output), a folder whose files are mostly build or release files (archives, packages, binaries, checksums) and whose relative file names, with versions such as `1.2.0-beta.1` folded to one token, overlap at least 60% with a newer sibling of similar size. The newest copy is never listed. Bounded to 300 parent folders, 12 siblings each, 5,000 files a folder and 300,000 listed files in all.

Verification (macOS 27, Apple silicon, Rust 1.95.0): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds, `TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked` (165 passed). New tests: `build_output_of_more_ecosystems_is_found_beside_its_project_file` (found, suggested and deleted together; same names without their project file are not), `older_copies_of_release_folders_are_listed_but_the_newest_and_personal_files_are_not`, `old_installers_in_downloads_are_listed_but_never_suggested`, `tool_caches_of_more_ecosystems_come_from_store_rules`, `versions_fold_to_one_name`. On the development home folder (593,256 entries, release build): four older release copies and a `.next` folder were found that were not before, and `omg findings` took 0.14 s user time, the same as before the change (a first version listed copy folders with an `OR` range that missed the index and took 1.6 s).

Not passed: the new cache rules are tested with folders laid out as each tool documents them, not with the tools' own output. Copy detection compares names and sizes only, never contents. Linux and Windows run in CI only.

## Store rules and unrecognized stores (2026-11-18)

Owner decision 2026-11-18: signed catalog rules may describe where a tool keeps its own items, so a new tool can be supported by a catalog update without a new omg build. A rule never grants deletion: every item still goes through `cleanup::verdict`, a confirmed plan and `delete_permanently`.

- `catalog::Store` (`[rules.store]`), allowed only for the kinds `tool_sessions`, `tool_caches` and `tool_logs`. `parse` rejects roots outside the home folder's tool areas (`~/.<tool>`, the per-user data, config and cache areas, or an absolute environment variable), `..`, `.`, empty parts, character classes, more than 8 roots or 6 levels, and unknown fields. `store_root` checks again on the machine (`tool_root_allowed`, inside home).
- Matching walks one level per pattern by key (`parent=?`), so its cost follows the store, not the index. A search stops after 200,000 listed entries.
- Bundled store rules: Claude Code (`dev.ai-tool.session`, revision 2), Pi, Codex, GitHub Copilot CLI (`~/.copilot/session-state/<id>`, a folder), Cursor agent CLI (`~/.cursor/chats/<hash>/<id>`, a folder), Gemini CLI (`~/.gemini/tmp/<project>/chats/*.json*`). Each: 7 days unchanged, 1 MB or more, linux and macOS.
- `unrecognized_store` (`dev.unrecognized.store`, tier `info`, category `unrecognized`, never suggested): folders of 100 MB or more, up to 4 levels below the home folder's hidden folders, the application data areas and the cache area, found through `dir_totals` (only folders of 100 MB or more are listed), unchanged 30 days, with nothing protected inside, not at or around a known root or finding, and either named like a cache, log or temporary folder or holding 10 or more old files of one of `jsonl`, `ndjson`, `json`, `log` totalling 100 MB. At most 50.
- `omg catalog draft PATH` prints a rule for a store folder from folder listings only (no file contents, links skipped, at most 2,000 entries per listing and 20 subfolders), checked with `parse`. It needs a real source, fixtures and a signature before it can be imported.

Verification (macOS 26, Apple silicon, Rust 1.95.0): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked` pass. New tests: `strict_catalog_and_tier_contract` (store rejections, glob, root resolution), `copilot_cursor_and_gemini_sessions_come_from_store_rules` (folder targets, one plan for all three), `big_old_stores_no_rule_knows_are_shown_but_never_suggested`, `catalog_draft_describes_a_store_from_folder_listings`. Timing: release build, a home folder of 511,500 entries, `omg findings` 0.15 s (three runs).

Not passed: store rules are tested with fake folders laid out as each tool's documentation describes, not with the tools' own output. The signed update channel (fetching new catalogs) is not built; catalogs are still imported by hand with `omg catalog import`. Store rules are not enabled on Windows.

## Session transcripts in one delete, Pi and Codex transcripts (2026-11-18)

Owner decision 2026-11-18: old session transcripts may be deleted together with other items. Scans add them to OMG Trash, but `D` refused every one of them (`one_at_a_time`), so they had to be deleted one by one. `one_at_a_time` now covers only whole repositories and application data. `ai_tool_sessions` also finds the transcripts of two more tools that keep one plain `.jsonl` file per session, at exactly the depth each writes them: Pi (`~/.pi/agent/sessions/<folder>/*.jsonl`) and Codex (`$CODEX_HOME` or `~/.codex`, `sessions/<year>/<month>/<day>/rollout-*.jsonl`). The age and size limits are the same (7 days, 1 MB). Not added: OpenCode (all sessions in one SQLite database), nanocoder (session files listed in a `sessions.json` index that a deleted file would leave stale), and Antigravity (undocumented per-conversation databases with a shared summary database).

Verified on macOS 27 (APFS): `projects_are_only_deleted_on_their_own_and_transcripts_go_together` and `pi_and_codex_transcripts_are_found_only_where_the_tools_write_them` (`tests/cleanup.rs`), and `cargo clippy` and `cargo test --workspace` with `OMG_REQUIRE_DISK_IMAGES=1`. Not checked: real Pi and Codex installs (none on the test machine), Linux and Windows (CI only).

## Delete around protected items, clearing lists, credentials in package code (2026-11-17)

Three problems found while testing 0.1.0 on the owner's Mac:

- `D` in OMG Trash, after "Delete everything except the protected items", planned only the folders that had protected items inside and dropped the rest of the selection. `DeletePlan` now carries `requested` (the OMG Trash ids it was made from, new JSON field) and `Index::prepare_delete_keeping_protected` takes the whole selection: folders with protected items are split into pieces, the other items stay as they were, and the same checks run on everything.
- The pieces of a folder deleted around protected items were each logged as their own line, and the folder kept its old size in OMG Trash. The Deleted log now has one line per folder (pieces add their size to it), and the folder's listed size is updated from the index after the delete.
- A folder or file named `credentials` was protected everywhere, which also caught package and test code (gRPC test sources in Cargo build-script output, `google-auth` in Python and Node packages). `credentials` is now not sensitive inside third-party trees only: `node_modules`, `site-packages`, `dist-packages`, uv's `archive-v*` folders, and `target/[triple/]profile/build/crate/out` (`policy::third_party_tree`, `policy::sensitive_name`). The same rule is used by `policy::hard_protection`, the descendant checks before a delete (Unix and Windows) and `Index::sensitive_inside`. Every other protected name (`.ssh`, `.aws`, `.gnupg`, `.git`, ...) and the key, database and `.env` suffixes stay protected inside those trees, and `credentials` stays protected everywhere else, including the rest of `target`.

The interface also gained `U` in OMG Trash (remove everything from the list, after a confirm; nothing is deleted) and, in Deleted, `u` (remove one line) and `U` (clear the log after a confirm), through `Index::forget_deleted`. The website demo has the same keys.

Verified on macOS 27 (APFS): `deleting_around_protected_items_keeps_the_rest_of_the_selection_and_logs_one_line_per_folder` and `credentials_folders_in_package_and_build_output_are_not_protected` (`tests/cleanup.rs`), `credentials_is_package_code_only_inside_third_party_trees` (`tests/policy.rs`), `capital_u_asks_then_clears_the_trash_list_or_the_deleted_log` (interface unit tests), and `cargo fmt`, `cargo clippy` (both builds) and `cargo test --workspace` (155 passed, with `OMG_REQUIRE_DISK_IMAGES=1`). Not checked: Linux and Windows (CI only).

## Interface themes (2026-11-15)

The interface has three themes: `auto` (default), `dark` and `light`. The choice is saved in the local `settings` table (`Index::theme`, `Index::set_theme`, no migration) and changed from the options menu (`m`, "Theme") or with `omg theme [auto|dark|light]`; `OMG_THEME` overrides it for one run. `auto` keeps the terminal's own background and picks the palette from `COLORFGBG` or, on Unix, by asking the terminal for its background colour (OSC 11) followed by a device-attributes request, reading `/dev/tty` without blocking for at most 400 ms before the interface starts, so a terminal that ignores the colour query leaves nothing behind as keystrokes. Windows without `COLORFGBG` uses dark. `dark` and `light` paint their own background in true-colour terminals; in 16-colour terminals they only change the text colours, and `NO_COLOR` stays monochrome. Themes change only how the interface is drawn. Verified on macOS 27 (APFS): `theme_cycles_and_a_chosen_light_theme_paints_the_screen` and `background_reply_picks_the_palette` (interface unit tests), the setting checks in `scans_suggest_regenerable_caches_but_never_large_files_and_respect_dismissal` (`tests/cleanup.rs`), the full workspace tests in both builds, the pseudo-terminal tests, and a pseudo-terminal run where a reply of a white background made `auto` draw the light palette. Not checked: real terminals other than the one used for development, Linux and Windows (CI only).

## Deleted log in the interface (2026-11-15)

Key `5` opens a fifth view, Deleted: a plain text record of what omg deleted (each fully removed target of a permanent delete, and each Docker item the engine removed) with its date and estimated size. Lines older than 20 days (`index::DELETED_LOG_DAYS`) are dropped when the log is written or read. It lives in a new table `deleted_log` (migration 014, schema 14); the `operations` audit trail, `omg history` and the freed total are unchanged. The log only records; nothing in it can be acted on. Verified on macOS 27 (APFS): `deleted_items_are_logged_with_size_and_dropped_after_twenty_days` (`tests/cleanup.rs`), `removed_docker_items_go_in_the_deleted_log_and_skipped_ones_do_not` (`tests/docker.rs`), `deleted_log_lists_date_size_and_escaped_path` and `key_five_opens_the_deleted_log` (interface unit tests), the schema 1..14 upgrade tests, and the pseudo-terminal test `test_a_cache_holding_a_protected_folder_is_deleted_around_it`, which now opens the log after a real delete and finds the removed folder and its size. Not checked: Linux and Windows (CI only), and a real Docker engine.

## Home scope needs a real home folder (2026-11-15)

Before this change an empty or `/` `HOME` (or `USERPROFILE`) made every scanned path count as inside the home folder, so `omg clean` and the interface could delete a project's `node_modules` anywhere on the volume. `platform::home` now refuses a home that is not absolute or is the filesystem root, and `cleanup::target_checks` denies every target when the home it is given fails the same check (`platform::usable_home`). Verified on macOS 27 (APFS): `HOME= omg clean ...` and `HOME=/ omg clean ...` against a fixture outside the home folder now stop with an error and delete nothing; new test `an_empty_relative_or_root_home_puts_nothing_in_scope` in `tests/cleanup.rs`.

## Catalog categories are fixed per discovery kind (2026-11-15)

`catalog::parse` used to accept any listed category for any discovery kind, so a signed catalog (or an edited `catalog_releases` row, which `Index::catalog` parses again without the signature) could file `large_file` or `huggingface_hub` under `package_caches`. Scans would then add those items to OMG Trash and `omg clean --category package_caches` would select them. `catalog::category_of` now gives the one category of each kind, and `parse` rejects a rule whose category differs. Verified on macOS 27: `strict_catalog_and_tier_contract` rejects the bundled catalog with `large_file` moved to `package_caches`, `build_artifacts` or `logs_and_temp`, and checks that every kind in `DISCOVERIES` has a category; the bundled catalog still parses.

## Delete qualification on each filesystem (2026-11-15)

`scripts/qualify-delete.py --binary PATH [--root DIR] [--report FILE]` runs seven delete scenarios through the real interface with any built binary, in throwaway home folders on the filesystem that holds `DIR`. CI runs it on ext4, Btrfs, NTFS and APFS; results per platform: [Linux](linux-qualification.md), [Windows](windows-evidence.md), [macOS](macos-evidence.md). Not done: release binaries on the owner's Linux and Windows machines, and XFS, where delete is refused by design.

## Old toolchain versions, logs and temp files, scripted clean, what grew, daily scans (2026-11-14)

Owner request (1.0 list items 5 to 12, without a release). Implemented:

- `toolchain_old_versions` (category `old_tool_versions`, suggested): direct folders of rustup `toolchains`, nvm `versions/node` and pyenv `versions`, grouped by line (Node major, Python major.minor, Rust release or nightly per target triple). The newest of a line is kept and must be a day old; an older one must be unchanged for 30 days. Channel toolchains, two-part versions and pyenv versions with `envs` are never listed.
- `home_logs_and_temp` (category `logs_and_temp`, suggested, macOS and Windows): direct items of `~/Library/Logs`, `AppData/Local/Temp` and `AppData/Local/CrashDumps`, 1 MB or more, modified at least 7 days ago. Removal goes through the same `verdict`, `prepare_delete` and `delete_permanently`.
- `omg clean --category C [--older-than N[d]] [--confirm FP]`: `select_for_clean` lists unprotected findings of the categories with a fingerprint over their finding ids; `clean_selection` refuses a different fingerprint and then marks, plans and deletes through the single deletion path. Whole repositories and session transcripts stay one at a time and end up denied.
- `freed_total_bytes` in `omg status` and "freed so far" in the interface: the sum of completed deletions and Docker removals in `operations`.
- `omg grew` and a "Grew" line in Overview: migration 013 adds `size_snapshots`; each complete scan stores folders of 1 MB or more (top 2000) and keeps two per root.
- `omg schedule enable|disable|status` (`scheduled.rs`): macOS launchd agent or Windows Task Scheduler task running only `scan --accept-gaps --no-suggest`; the executable must be a regular file not writable by others; only a file carrying omg's marker is replaced or removed. Linux keeps `omg start`.
- `OUTPUT_SCHEMA` 1 in `status` and `doctor`, with the promise in [compatibility.md](compatibility.md); a reviewer guide in [review.md](review.md).

Verified on the owner's Apple silicon Mac (macOS 27.2, Rust 1.95.0):

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings                       # also --no-default-features
TMPDIR=$(cd "$TMPDIR" && pwd -P) OMG_REQUIRE_DISK_IMAGES=1 cargo test --workspace --locked   # also --no-default-features: all pass
python3 -m unittest discover -s tests -p 'test_*.py'                                  # 8 run, 3 skipped (Linux only)
node --test packages/oh-my-gigabytes/test/release.test.js                            # 21 pass
```

New tests: `toolchain_version_folders_group_by_line_and_skip_channels` (catalog), `replaced_toolchain_versions_are_suggested_and_channels_and_envs_are_kept`, `old_home_logs_are_suggested_item_by_item` and `scripted_clean_selects_by_category_and_age_and_deletes_only_a_confirmed_selection` (`tests/cleanup.rs`), `grew_names_the_innermost_folder_that_grew_between_the_last_two_scans` (`tests/scanner.rs`), `scheduled` unit tests and `tests/scheduled.rs` (fake `launchctl`, macOS), and the output contract in the CLI status test. A smoke run of `scan`, `grew`, `status`, `clean`, `schedule status` and `doctor` against a private state directory behaved as described.

Not passed yet: the launchd job has not been loaded by the real `launchctl`, and the Task Scheduler path has run only as compiled code on CI, not against a real task. Logs and temp files on Windows rely on CI. The reviewer guide asks for an outside review of `cleanup.rs` and `docker.rs`, which has not happened.

## Xcode, ML models, more tool caches and editor extensions (2026-11-13)

Owner request after public beta feedback. New discoveries in `catalog::DISCOVERIES`, each a directory root resolved by `catalog::discovery_root` and then `tool_root_allowed` (so an environment override never takes in the home folder or a personal folder), and treated as a cache root at deletion:

- Every platform: Bun (`BUN_INSTALL_CACHE_DIR`, else `$BUN_INSTALL` or `~/.bun`, `/install/cache`), Maven `~/.m2/repository`, Puppeteer (`PUPPETEER_CACHE_DIR` or `~/.cache/puppeteer`), Hugging Face (`HF_HUB_CACHE`, else `$HF_HOME` or `~/.cache/huggingface`, `/hub`), Ollama (`OLLAMA_MODELS` or `~/.ollama/models`), LM Studio `~/.lmstudio/models`, and the overrides `DENO_DIR`, `PLAYWRIGHT_BROWSERS_PATH`, `COMPOSER_CACHE_DIR`.
- macOS: `~/Library/Developer/Xcode/DerivedData`, `~/Library/Developer/Xcode/iOS DeviceSupport`, `~/Library/Developer/CoreSimulator/Caches`, `~/Library/Caches/{deno,CocoaPods,ms-playwright,JetBrains}`. Linux: the XDG cache `{deno,composer,ms-playwright,JetBrains}`. Windows: `%LOCALAPPDATA%\{deno,Composer,ms-playwright}`; JetBrains is left out there because Toolbox installs IDEs in that folder.
- `editor_old_extensions`: in `~/.vscode/extensions` and `~/.cursor/extensions`, folders named `publisher.name-x.y.z[-platform]` are grouped by lowercased id and platform suffix; all but the numerically newest are suggested once the newest folder's modification time is more than a day old (a window opened before an update may still use the old one). Deletion stays `Kind::Plain`.
- Hugging Face, Ollama and LM Studio use the new category `ml_models`, which `Index::suggest` does not add: last use of a model cannot be told from metadata, and Ollama shares blobs between models (the rule points to `ollama rm`). Maven warns that `mvn install` artifacts must be rebuilt; Xcode and JetBrains rules say to quit the app first.
- The interface's finding details show "Last built" (build output) or "Last changed" from the subtree's newest modification time; `omg findings` already reported it in `subtree.newest`.

Left out on purpose: Xcode Archives (they hold app bundles, which are protected, and dSYMs that cannot be recreated), Simulator runtimes (outside the home folder) and Simulator devices (they hold app data; `xcrun simctl delete unavailable` is the right tool).

Verification on the development Mac (macOS 27.2, Rust 1.95.0): unit tests `extension_folder_names_split_into_id_version_and_platform` and `new_tool_folders_use_each_tools_documented_default`; `tests/cleanup.rs` `older_editor_extension_versions_are_suggested_once_the_newest_has_settled` (numeric order, per platform suffix, case-insensitive ids, a just-installed newest keeps the older one, the suggested folder deletes through a confirmed plan) and `large_tool_caches_and_models_are_found_and_only_caches_are_suggested`. Full suite results are in the pull request.

Not passed yet: no real Xcode, Ollama, LM Studio or JetBrains folders were scanned; Linux and Windows locations are covered only by CI and by the documented defaults.

## Unused Docker data (2026-11-12)

Owner request. Docker's disk is never deleted (one file holds every image, container and volume); instead `omg docker` and the interface (`m` › Clean unused Docker data) ask the engine itself.

- Reached only locally: `DOCKER_HOST` if it is `unix://` or `npipe://` (anything else is refused), otherwise the known per-user sockets (Docker Desktop, Colima, OrbStack, Rancher Desktop, `/var/run/docker.sock`, rootless Docker and Podman) or `\\.\pipe\docker_engine` on Windows. A socket must be owned by the current user or root.
- Read: `GET /system/df`. Suggested by default: dangling images (no tag, no container) created 7 or more days ago and build cache not in use and unused for 30 or more days. Opt-in: tagged images no container uses and stopped containers, created 30 or more days ago. Never: volumes, running or paused containers, anything in use, or anything without a date.
- Removal: a fingerprinted plan the user confirms (the interface dialog defaults to Cancel; the CLI needs `--confirm <fingerprint>`). `Engine::remove` refuses if the plan is older than 15 minutes or if Docker no longer reports exactly the reviewed items, re-reads Docker before each item, and removes with `DELETE /images/<id>?force=false`, `DELETE /containers/<id>?v=false&force=false` or `POST /build/prune` filtered by one id and `inuse=false` (one request per record: the engine refuses several values for one filter with "filters expect only one value"; `multiple_build_cache_items_are_pruned_one_by_one` in `tests/docker.rs`). `check_request` refuses every other request. Each removal is recorded in `operations` (kind `docker`) before it starts.

Verification on the development Mac (macOS 27.2, Rust 1.95.0): unit tests (request allowlist, remote hosts refused, HTTP chunked and sized bodies, RFC 3339 dates, classification and ages) and `crates/omg-core/tests/docker.rs` against a fake engine on a Unix socket (only planned items removed and without force; nothing removed when Docker changed or the confirmation is wrong; an item that comes into use mid-removal is skipped; opt-in kinds never include running containers). `cargo test --workspace` in both builds and clippy `-D warnings` pass.

Hostile engine replies (2026-11-15): a local socket answering `/system/df` with a build cache date of `2020-01-01T00:00:00+0é:00` made `omg docker` panic on a string slice, and image or volume sizes of `i64::MIN` or `i64::MAX` overflowed the size arithmetic (a panic in debug builds, a wrapped total in release). Dates are now read with checked slices, and sizes subtract and add with saturation. A tool output of more than 2000 bytes from `launchctl` or `schtasks` is also cut on a character boundary instead of panicking. Verified on macOS 27 against a fake engine on a Unix socket with all three replies (no panic, sizes saturate), and by the unit tests `dates_from_docker_are_read_exactly`, `extreme_sizes_from_an_engine_saturate_instead_of_overflowing` and `long_tool_output_is_cut_on_a_character_boundary`.

Not passed yet: a real Docker engine on any platform (no Docker was running on the development Mac), the Windows named pipe (compiled in CI only), and Podman's compatibility API.

## Unused applications and toolchains (2026-11-08)

Requested by the owner after a Windows scan where `AppData` held 45 GiB of 62 GiB and `.rustup` 6 GiB. Two discoveries, on Linux, macOS and Windows, fed `Index::suggest` (categories `unused_apps`, `unused_toolchains`; since 2026-11-28 only `unused_toolchains`, see "Application data listed only"); listing authorizes nothing and every item still goes through a confirmed plan.

- `unused_app_data`: a direct subfolder of `%USERPROFILE%\AppData\{Local,LocalLow,Roaming}` (plus `LOCALAPPDATA`/`APPDATA`), `~/Library/Application Support`, or `~/.local/share`, `~/.config`, `~/.cache` (plus the XDG overrides); 50 MB or more; newest modification time in the subtree older than 150 days; no unreadable part; `dir_totals.protected = 0`, so a folder with a database, key or other protected item is never suggested (docs/safety.md, "Databases: deny parent removal that contains them"); not hidden, not `com.apple.*`, not a system/desktop/VM name (`Microsoft`, `Packages`, `Programs`, `Temp`, `Docker`, `wsl`, `Trash`, `keyrings`, `flatpak`, `containers`, `omg`, ...); and not overlapping a known cache, a toolchain or the AI tool's folders. At deletion it stays `Kind::Plain` (every descendant checked) and carries a warning that the app's settings and sign-ins go with it.
- `unused_toolchain`: `.rustup` (with `.cargo`), nvm (with `.npm`), pyenv, SDKMAN! (with `.gradle`, `.m2`), the Android SDK (with `.gradle`, `.android`), at the default location and any absolute override; 50 MB or more; it and its related folders unchanged for 150 days; and no folder named `target`, `node_modules`, `__pycache__`/`.venv`/`venv` or `build`/`.gradle` anywhere in the scan changed in that time. Toolchains are cache roots at deletion.

Limits: "unchanged" is the newest modification time, not last use. An app that only reads its folder looks unused; a build outside the scanned folder is not seen. Both rules say so in their warnings.

Environment: WSL2 (Linux 5.15.167.4-microsoft-standard-WSL2), ext4, Rust 1.95.0. Verification: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` in both builds; `cargo test --workspace --locked` and `--no-default-features`, all passed; `python3 -m unittest discover -s tests -p 'test_*.py'` (8 run, OK, 3 skipped); `node --test packages/oh-my-gigabytes/test/release.test.js` (21 passed). New tests: `apps_untouched_for_five_months_are_suggested_with_a_warning_and_can_be_deleted` and `a_toolchain_unused_for_five_months_is_suggested_unless_something_used_it` in `tests/cleanup.rs` (recent app, database inside, small, `Trash`, hidden, recent build, recent `.cargo`, recent toolchain are all left out; the suggested folder is deleted through a confirmed plan), and `appdata_and_toolchains_unused_for_five_months_are_suggested_and_deletable` in `tests/windows.rs`. A scan of the WSL home (all of it younger than 3 months) produced no such suggestion, as expected.

Windows, natively on the owner's laptop (NTFS, Rust 1.95.0 `x86_64-pc-windows-gnu` with MinGW, `TMP` outside any repository): `cargo test -p omg-core --test windows --locked`, 17 passed, including the new test. A scan of the real profile (`omg --state-dir <private> scan --root "C:\Users\<owner>" --no-suggest`: 1,082,642 entries, 0 errors, 28.5 s debug build) then `omg findings` listed 9 `unused_apps` folders, 2.13 GiB in all, the largest 0.65 GiB (`AppData\Roaming\discord`). `.rustup` (6 GiB) was correctly not listed: toolchains in it had been used that day. Nothing was deleted; the copy, build output and state were removed afterwards.

Not passed yet: the macOS leg of `tests/cleanup.rs` was not run locally (no Mac here); it runs in CI. The MSVC Windows build was not run locally (no C++ build tools on the laptop); CI builds with MSVC.

## Index size (2026-11-07)

The index stored every path twice and a parent copy twice, and its file never shrank: deleted scans left free pages, so after one rescan it stayed about twice the size of its data. Changes:

- Schema 12 keys `entries` by `(scan_id, parent, name)` in a `WITHOUT ROWID` table, with `path = parent||name`. The `entry_identity` and `entry_parent` indexes and the separate primary-key index are gone. Migration 012 copies only the published scan and then runs one `VACUUM`.
- New databases use `auto_vacuum=INCREMENTAL`; `Index::prune_stale_locked` hands free pages back in the same bounded slices as pruning, so it runs after every scan, at interface launch and in `omg prune`. `journal_size_limit` caps a kept write-ahead log at 32 MiB.
- The latest unpublished scan keeps its record and issues but no longer its entries and folder totals, which nothing read.
- `omg status` reports `index_bytes`. The release profile uses fat LTO, one codegen unit and strip.

Environment: Apple M5 Pro Mac, macOS 27.2, Rust 1.95.0, analysis-only release build. Old code is `e6d9d1b`, built from a clean export.

| Measurement | Before | After |
| --- | --- | --- |
| `/Applications`, 147,874 entries, after three scans | 150.0 MB | 30.4 MB |
| Synthetic tree, about 612,000 entries, first scan | 208 MB | 87 MB |
| Same tree, after three scans | 421 MB | 88 MB |
| Same tree, scan time (first, then rescans) | 2.77 s, about 3.45 s | 2.31 s, about 3.25 s |
| Existing 157.3 MB index, migrated on first open | n/a | 27.4 MB in 0.82 s |
| Release binary, macOS arm64 (gzip) | 4.85 MB (2.20 MB) | 3.76 MB (1.88 MB) |

Entry count and unique totals in `omg status` were identical between the old and new builds on the synthetic tree; `tree` output was identical between a fresh and a migrated index on `/Applications`.

Verification on that Mac: `cargo fmt --check`; clippy `-D warnings` in both builds; `cargo test --workspace --locked` and `--no-default-features` (analysis-only 77 passed, 0 failed, 1 ignored), with `OMG_REQUIRE_DISK_IMAGES=1`; PTY tests 7 run, OK, 5 skipped; `release.test.js` 18 passed, 3 skipped. New tests: exact non-UTF-8 path bytes through the migration, siblings such as `a.b` staying outside a subtree, the file shrinking after pruning, and the latest unpublished scan keeping only its record.

Not passed yet: these query changes in the delete path have run on macOS only (`crates/omg-core/tests/cleanup.rs`, see [macos-evidence.md](macos-evidence.md), "Permanent delete"), not on Linux or Windows; `tests/service.rs` and `tests/windows.rs` do not run on a Mac. A rescan still holds two generations until it publishes, so the peak during a rescan is about twice the final size (keeping the previous valid index requires this; the peak was not measured). Hard-link checks on Windows now sort instead of reading an index, and that cost has not been measured on a Windows profile. No scan above about 612,000 entries was measured, so the pruning budget at larger sizes is unverified.

## More suggestions from a scan (2026-11-07)

Requested by the owner after reviewing what took space on the development Mac. New discoveries, each a fixed kind in `catalog::DISCOVERIES`: `project_build_output`, `app_caches`, `ai_tool_old_versions`, `ai_tool_sessions`, `colima_vm`, `docker_desktop_vm`. The first four feed `Index::suggest`; listing in OMG Trash authorizes nothing, and every item still goes through a confirmed plan. Tier and action remain `review` or `info`, `action = "info"`.

Decisions:

- Build output needs proof: `target` beside `Cargo.toml`, `node_modules` beside `package.json`, a virtualenv with `pyvenv.cfg`. A folder merely called `target` is not suggested and stays an ordinary folder at deletion.
- Session transcripts cannot be recreated, so they carry a warning, need 7 days of age and 1 MB, and only `projects/<project>/*.jsonl` matches, never anything deeper such as memory.
- Container and virtual machine disks are refused by `policy::hard_protection` (docs/safety.md, "VM/container storage"). Before this change a `.colima` disk could be selected and deleted. The owner asked for these in the suggestions; they are shown as findings with the `docker system prune` route instead, because one disk holds every image, container and volume.
- `Index::auto_trash` is on by default on every platform (owner decision 2026-11-07); a user's "off" is kept. A scan fills the list, and deleting still needs a separately confirmed plan (S01, S02).
- `unused_clone` (owner request, 2026-11-07) suggests a whole repository only when `policy::pristine_clone` proves it: a remote, every branch equal to its remote branch, no loose objects (a clone keeps fetched objects in packs, so these mean a commit, a staged change or a pull), no stash, loose tag, submodule, worktree or operation in progress, no change time in the working tree after the index was written (except tool output such as `node_modules`), no unreadable folder, and 30 days untouched. This reads Git's own config and references, which is the one exception to metadata-only scanning; Git itself is never run. It can miss files that Git ignores if they were created before the index was last written, and a repository that was pulled may not qualify. No check shows that the remote still exists.
- A plan of several items refuses whole repositories (`Kind::StaleRepo`) and session transcripts with the reason "delete it on its own" (owner decision 2026-11-08), so "delete everything listed" never takes them; a plan of one item still can. Enforced in `prepare_delete`, not in the interface.
- `.dmg` files stay protected as disk images, so downloaded installers are not suggested.

Verification on the development Mac (macOS 27.2, Rust 1.95.0): `cargo test --workspace --locked` in both builds, clippy `-D warnings`, the PTY tests and `release.test.js`. New tests in `tests/cleanup.rs` cover proof and size floors, container disks, tool versions and transcripts; these run on Linux and macOS, and the application cache test on macOS only. Read-only on the real index of that Mac: `omg findings` lists the new rows.

Not passed yet: no measured use on Linux or Windows beyond the test suites; session transcripts on a real index (none on that Mac were old enough); Docker Desktop's folder, which was not present on that Mac.

## Apple and Windows signatures in the signing step (2026-11-13)

`scripts/platform-sign.js`, used by `sign-release.js` through `--apple-identity` with `--notary-profile`, and `--windows-signer`. Off by default; a release signed without them is unchanged. The platform signature is applied to a copy before the Ed25519 manifest, which covers the final bytes. An Apple identity without a notary profile is refused, as is a Developer ID signature without the hardened runtime or a timestamp, notarization that is not `Accepted`, and a Windows signer that leaves no certificate table.

Verification on the development Mac (macOS 27.2): `node --test packages/oh-my-gigabytes/test/release.test.js` (a fake Windows signer, a signer that signs nothing, Apple identity without notarization, certificate table parsing); an ad-hoc identity on a real `omg` binary was refused as "not a Developer ID Application certificate".

Not passed yet: no Developer ID certificate or Windows code-signing certificate exists, so real notarization, `spctl`, `Get-AuthenticodeSignature` and a signed binary passing `omg`'s own launch verification are untested. Releases stay unsigned by Apple and Microsoft until then.

