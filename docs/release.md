# Development distribution, authenticity and installation

The latest published version is `0.4.0`. The candidate for the next development preview is `0.4.1`. See [Current state](#current-state) for the published packages and verification results. Every release is a development preview for Linux, Windows and macOS whose binaries include permanent delete, declared `development-unqualified` (macOS since the owner's decision of 2026-11-07, APFS only). See [Releasing a version](#releasing-a-version) and [Not passed yet](#not-passed-yet). The analysis-only variant (`--no-default-features`, delete compiled out) is still built and tested in CI. OS Trash is not implemented.

## What exists

- `packages/oh-my-gigabytes`: Node 22+ launcher with `omg` bin, no runtime dependencies/download/install scripts.
- `scripts/assemble-release.js`: builds exact-version platform package, wrapper with optional dependency, and self-contained offline wrapper from an explicitly supplied binary and maintainer-controlled Ed25519 key pair.
- `scripts/verify-release.js`: offline verification using an independently trusted public key, expected target and version.
- `scripts/sbom.js`: CycloneDX 1.5 dependency inventory from locked Cargo metadata; validate against the CycloneDX schema and review licenses before production release.
- `.github/workflows/release.yml`: builds the binaries for all four targets (Linux x64 and arm64 in a `manylinux_2_28` container, Windows x64 with a static C runtime and macOS arm64, all with the default features and so with permanent delete; Intel Macs are not released), checks that each reports the cleanup capability its target is meant to have, records that value in a `CLEANUP` file next to the binary, attests their provenance and uploads them as workflow artifacts. It never signs, creates a release, publishes to npm or installs a service.
- `scripts/sign-release.js`: the owner's step. Verifies the CI binaries (recorded digest and `gh attestation verify`), signs them with the offline key through `assemble-release.js` (the signed cleanup capability comes from each build's `CLEANUP` file, so a manifest cannot claim less or more than its binary reported; a missing or unknown value stops the signing), and writes the npm tarballs, offline bundles, `SHA256SUMS`, the public key and its fingerprint.
- `.github/workflows/smoke.yml`: installs the signed packages on seven clean runners (`dry-run` signs with a throwaway key made inside the run; `release` installs real release assets and checks the key fingerprint you pass in).
- `scripts/build-manylinux.sh`, `scripts/check-glibc.sh`, `scripts/validate-sbom.py`: the Linux build recipe, the glibc ceiling check and the CycloneDX 1.5 schema validation.

## Local build and signed assembly

Prerequisites for maintainers: pinned Rust/Cargo 1.95.0 with compiler/native build tools, Node 22+, and an externally managed Ed25519 key pair. **End users do not need Rust/compiler tools.** Never generate production private keys in the workspace or include them in packages. Public-key fingerprints must be authenticated independently of the artifact being verified.

From repository root, build the Linux development binary:

```sh
cargo build --release --locked -p omg-cli
```

The assembly output parent must already exist; output itself must not exist. Example using a maintainer-selected local output directory and externally stored keys:

```sh
node scripts/assemble-release.js \
  --binary target/release/omg \
  --target linux-x64-gnu \
  --version 0.4.1 \
  --public-key /trusted/key-location/omg-release-public.pem \
  --private-key /private/key-location/omg-release-private.pem \
  --out /existing/output-parent/omg-0.4.1
```

Private keys must match the explicitly supplied public root and have restrictive permissions on Unix. The source trust file contains **no trusted key** and cannot launch unsigned payloads. Assembly pins the supplied public key only in generated packages, reports its SHA-256 SPKI fingerprint, verifies the final artifact and refuses to overwrite existing output. Binary ELF64/PE/Mach-O architecture is checked against the target; ABI/OS minimum versions still require native tests.

Generated output:

```text
oh-my-gigabytes/                   # wrapper + exact-version optional native dependency
oh-my-gigabytes-linux-x64-gnu/     # example native package; artifact/omg + manifest + signature
offline-oh-my-gigabytes/           # same public package name, embedded verified native artifact
```

Other supported *assembly identifiers*: `linux-arm64-gnu`, `darwin-arm64`, `win32-x64`. An Intel Mac (`darwin-x64`) is not a target and the launcher reports it as an unsupported platform. This is packaging recognition, not native support certification. Only GNU/glibc Linux packages are recognized; musl fails with a useful message. GNU toolchain binaries need a tested libc/runtime baseline; wrapper checks GNU presence, not minimum symbol compatibility.

## Manifest contract

Ed25519 signs `OMG-BINARY-MANIFEST-V1\0` followed by the **exact UTF-8 manifest bytes**. The signature is raw 64-byte `manifest.sig`. Schema 1 contains only:

- `schema`, application `version`, platform `target`, Rust `triple`.
- Fixed `file` (`omg` or `omg.exe`), exact `size`, SHA-256 `sha256`, pinned `keyId`.
- `capabilities`: Linux analysis and service `development-linux`; Windows analysis `development-windows` and service `disabled`; macOS analysis `development-macos` and service `disabled`. Permanent delete is `development-unqualified` in full builds on every target, which is what releases ship (`disabled` for the analysis-only variant). The binary refuses unknown filesystems, and on Windows everything except NTFS. OS Trash is not implemented and is not declared. The manifest field is still named `cleanup`; its value is the permanent-delete capability. The packages still never register or start a service; registration is the user's explicit `omg start`/`omg service install`.

The launcher rejects unsupported fields/schema/capabilities, unsigned/untrusted metadata, signature tampering, mismatched version/target, traversal file names, oversize/redirected files and changed or wrong-format binary payloads. It re-verifies **every launch** and spawns the absolute packaged binary with inherited stdio/argv, no shell or PATH replacement. Signals/exit codes are forwarded. No automatic network fallback.

This trust boundary assumes installed wrapper/binary directories remain user-controlled. It is not a defense against a fully compromised account replacing both the trust root and application or racing a pathname after verification. Native handle-bound execution/installer ACL hardening, artifact ancestor redirection and signing-key governance remain production gates. A signed manifest authenticates bytes and declared identity, not correctness, minimum OS compatibility or safety certification.

## Offline/manual verification

Given an already trusted public key and transferred artifact directory:

```sh
node scripts/verify-release.js \
  --artifact /offline/bundle/oh-my-gigabytes-linux-x64-gnu/artifact \
  --public-key /trusted/key-location/omg-release-public.pem \
  --target linux-x64-gnu --version 0.1.0
```

Transfer the verifier and trust material through a trusted channel along with artifacts; do not blindly trust a public key contained in a download. A verifier runs without network. After successful verification, the native `omg` binary can be installed into a trusted user-owned PATH location and run without Node/Rust. Exact copy/permissions commands depend on the platform; do not overwrite an unrelated executable or alter VHD/system data.

For offline npm use, pack the **self-contained offline wrapper** on a connected/build machine:

```sh
npm pack /offline/bundle/offline-oh-my-gigabytes --ignore-scripts
npm install --global --ignore-scripts --offline /transfer/oh-my-gigabytes-0.1.0.tgz
omg --version
omg doctor
```

The normal wrapper tarball with unresolved optional dependencies is not a complete offline bundle. Generated native/wrapper tarballs are private/unpublished and require distribution from a trusted maintainer. No production name-ownership/key fingerprint or public download URL exists yet.

`omg doctor` now avoids creating/migrating state and performs read-only version/schema/integrity diagnosis when an index exists. Read-only SQLite queries may use WAL shared-memory machinery; this does not claim the OS makes no metadata/SHM changes. Detailed diagnostic errors can still contain paths and need final redaction review.

## Upgrade and uninstall

Use a verified matching-version package, retain readable user state and allow application schema migration only through normal index opening. Local reinstall tests cover same-version package replacement, not all historical/future schema upgrades. Supported old schema tests and backups remain release gates.

```sh
npm uninstall --global oh-my-gigabytes
```

Uninstall removes the launcher/platform package; it **preserves the local index/history/preferences**. The packages install no service or job by themselves, and npm lifecycle hooks are not relied on, so remove what you turned on **before** uninstalling, or the registrations stay behind and point at a binary that is gone: `omg auto-delete off` (all platforms), `omg schedule disable` (macOS, Windows) and `omg service uninstall` (Linux). `omg doctor` reports a service or job whose binary no longer exists, and the interface warns when auto delete is on but its job's binary is missing. After a Node version switch under nvm, `omg auto-delete on` registers the job again at the current path. Uninstall never cleans scanned user files or Trash. State removal is a separate explicit scoped user decision.

## Releasing a version

Everything below runs on a commit that has passed `Checks`. Steps marked **owner** need the owner's key, account or explicit go; nothing is automatic.

1. **Build.** Run the `Release build` workflow on the commit (`gh workflow run release.yml --ref main`, or push a `v*` tag, which is an owner action). It uploads `omg-<target>` artifacts and an SBOM.
2. **Download.** `gh run download RUN_ID --dir ci-artifacts`.
3. **Sign (owner).** With the production key kept outside the repository and `gh` 2.49 or newer:

   ```sh
   node scripts/sign-release.js --artifacts ci-artifacts --version 0.4.1 \
     --public-key /safe/release-public.pem --private-key /safe/release-private.pem \
     --out signed --repo akramcodez/oh-my-gigabytes
   ```

   Add `--publishable` only for the build you intend to put on npm; without it the packages stay `private` and npm refuses to publish them.
4. **Check locally.** Install `signed/offline/oh-my-gigabytes-offline-<target>-<version>.tgz` on your machines (WSL and PowerShell) and run `omg --version`, `omg doctor` (all must print `permanent delete: development-unqualified`), `omg scan`. Because these builds can delete, delete one throwaway file under a folder you created for the purpose (use a separate `HOME`/`USERPROFILE` if in doubt) before publishing, and check that Cancel leaves it alone. `node scripts/verify-release.js` verifies an artifact directory offline.
5. **Draft release (owner).** Create a draft GitHub Release and upload `signed/tarballs/*`, `signed/offline/*`, `SHA256SUMS`, `release-public.pem`, `KEY-FINGERPRINT.txt` and the SBOM. Publish the key fingerprint somewhere independent of the release (the README, `SECURITY.md`, a post).
6. **Smoke.** Run `Install smoke test` with `source=release`, the release tag and the trusted fingerprint (and `previous_tag` for an upgrade check). Download the `deletion-*` reports from that run. They cover the installed offline binary in disposable homes via the terminal and Web API. Compare each binary SHA-256 with its signed manifest and record the release commit, run ID and any skips. A dry run uses a temporary key.
7. **npm (owner).** `npm publish` each tarball with the platform packages first and `oh-my-gigabytes-<version>.tgz` last. A stable version such as `0.1.0` goes to `latest`, so a plain `npm install oh-my-gigabytes` selects it; a pre-release such as `0.1.0-beta.2` needs `--tag beta` (npm refuses a pre-release on `latest` without an explicit tag). Afterwards `npm dist-tag ls oh-my-gigabytes` must show `latest` on the new version. Names `oh-my-gigabytes` and `oh-my-gigabytes-<target>` were unclaimed on 2026-10-18.
8. **Publish the release**, record the run ids under [Not passed yet](#not-passed-yet), and set `VERSION` in `website/lib/site.ts` to the new version (the website shows it).

### Apple and Windows signatures (optional, not used yet)

A binary installed through npm carries no quarantine mark or Mark of the Web, so Gatekeeper and SmartScreen do not check it. A binary downloaded in a browser is checked: on macOS it is blocked until it is allowed in System Settings, and on Windows SmartScreen may warn. `sign-release.js` can sign the macOS and Windows binaries before the Ed25519 manifest is made, so the manifest covers the signed bytes. Without these options nothing changes.

- **macOS** (on a Mac): `--apple-identity "Developer ID Application: NAME (TEAMID)" --notary-profile PROFILE`. Needs an Apple Developer Program membership, a Developer ID Application certificate in the login keychain, and a profile saved once with `xcrun notarytool store-credentials PROFILE`. The binary gets the hardened runtime and a secure timestamp, is submitted for notarization and must come back `Accepted`. A bare binary cannot be stapled, so Gatekeeper fetches the ticket online when a download is first opened.
- **Windows**: `--windows-signer PROGRAM`, the owner's own script that signs the file it is given (signtool, jsign or a cloud signing service; code-signing keys must be on hardware or a cloud service). omg runs it without a shell and refuses the result if it has no certificate table. A new certificate may still get SmartScreen warnings until it has reputation.
- The CI binary in the download folder is never changed; a signed copy is made in the work folder. The `signatures` field of the output says what each target got (`none`, `developer-id-notarized`, `authenticode`).
- Check by hand on the signed copy: `codesign --verify --strict --verbose=2 omg`, `spctl --assess --type install -vv omg` (expects "Notarized Developer ID"), and on Windows `Get-AuthenticodeSignature omg.exe` (expects `Valid`).

A user verifies a manual download with `sha256sum -c SHA256SUMS` in the download folder, compares `KEY-FINGERPRINT.txt` with the fingerprint published elsewhere, and installs with `npm install --global --ignore-scripts --offline <offline tarball>`. On macOS a binary downloaded in a browser carries a quarantine mark and is not notarized; the npm path avoids that, and `xattr -d com.apple.quarantine` clears it for a manual copy.

## Current state

Published: `0.4.0` (npm `latest` and [GitHub Release `v0.4.0`](https://github.com/akramcodez/oh-my-gigabytes/releases/tag/v0.4.0), 2026-12-23), `0.3.0` (2026-12-15), `0.2.1` (2026-11-29), `0.2.0` (2026-11-27), `0.1.0` (2026-11-21), `0.1.0-beta.2` (npm `beta`) and `0.1.0-beta.1`. `0.3.0` declares `cleanup: development-unqualified`. It adds `omg web`, the update option, adding every finding that is not protected to OMG Trash, and deleting one folder with the key or database files inside after a second confirmation (`CHANGELOG.md`).

`0.3.0` was built by `Release build` run 49215568536 on `ed2b00f` and signed with the production key, fingerprint (`KEY-FINGERPRINT.txt`) `01deacfe588025e045419b57c4f39abd9f151294c8310e0a0dd28a18c9d9adc0`, unchanged since `0.1.0`. The dependency updates merged after that commit (ctrlc, getrandom, rusqlite) are not in it. Checks:
- Mac: the signed package installed and run, with refusals, deletes in a throwaway home, a tampered binary and a home scan ([macos-evidence.md](macos-evidence.md)).
- `Install smoke test` run 49249144894 with `source=release`, `v0.3.0`, the fingerprint and `previous_tag=v0.2.1`: passed on all eight jobs.
- After publishing, the five packages on npm matched the signed files by checksum, and `npm install -g oh-my-gigabytes@latest` ran `omg 0.3.0` on the Mac with no update message.

npm took several minutes to make each package available after `npm publish` returned. Wait until `npm view oh-my-gigabytes-<target>@<version> version` answers for all four platform packages before publishing the main one, and do not publish a version again while it is processing (npm answers `E409`).

Not done for `0.3.0`: the signed packages by hand on Windows and WSL2 (covered by the smoke test only), `qualify-delete.py` with the signed binary, the Mac items that need Full Disk Access, an iCloud placeholder, a real external drive or a real terminal app ([mac-final-check.md](mac-final-check.md)), and turning auto delete on and off with the real launchd, Task Scheduler or systemd.

Known issue: `.dmg` files stay protected as disk images, so old installers in that format are listed but never offered for deletion.

## Not passed yet

Permanent deletion remains `development-unqualified` on every platform. The [0.4.0 checks](https://github.com/akramcodez/oh-my-gigabytes/actions/runs/51256774635) used debug binaries. The [release build](https://github.com/akramcodez/oh-my-gigabytes/actions/runs/51259552250) also used `9049865`, before the later Web changes. Repeat the build, signed installation and upgrade checks on the final commit.

- [Linux](linux-qualification.md) requires signed tests on native ext4, Btrfs and tmpfs, including ARM64 coverage. Check kernel 5.6 and confirm XFS allows scanning but refuses deletion. WSL2 and hosted tests cover only part of this matrix.
- [Windows](windows-evidence.md) needs signed Windows 11 x64 NTFS tests with symlink privileges, junctions and cloud placeholders. Windows on Arm remains experimental and skips deletion qualification.
- [macOS](macos-evidence.md) needs the signed Apple silicon APFS run and the [hands-on checks](mac-final-check.md), including iCloud placeholders, an external drive and a real terminal app.

For [issue #110](https://github.com/akramcodez/oh-my-gigabytes/issues/110), record the commit, package digest, OS, architecture, filesystem and skipped cases for each environment. In disposable homes verify Web and TUI cancellation, confirmation and rescan, including saved entries, changed or protected files, links, interruption and auto-delete holds. Keep unsupported combinations explicit. Before changing the designation, reconcile the support table, security policy, site, release notes, `omg doctor`, manifest and launcher validation. Check that older signed releases still work.

Other open work includes service qualification, Windows hard-link totals, wider ConPTY and virtual-disk coverage, benchmarks and usability review.
