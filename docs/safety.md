# Safety policy and threat model

Status: mandatory. No flag, configuration, catalog rule or user preference may weaken these invariants.

## 1. Mandatory invariants

| ID | Invariant |
| --- | --- |
| S01 | No cleanup without an explicit user-initiated operation and separate confirmation of its exact plan |
| S02 | Selection, Safe tier, ignores, cache freshness, service events, and saved plans never authorize deletion |
| S03 | Protected or uncertain targets have no cleanup action; policy outranks UI, rules, config, and adapters |
| S04 | Ordinary scanning reads metadata only and never intentionally hydrates cloud content |
| S05 | No default traversal through symlinks/junctions/reparse redirection, roots outside scope, or mount boundaries |
| S06 | Targets and relevant ancestors/descendants are revalidated at preview and immediately before execution |
| S07 | Ordinary cleanup uses Trash only; unavailable Trash never triggers permanent removal fallback |
| S08 | System-managed data has no direct delete operation; official adapters are fixed, reviewed, scoped capabilities |
| S09 | No arbitrary catalog commands, shell evaluation, automatic elevation, or executable project configuration |
| S10 | Audit intent/outcome reflects actual known state; interrupted cleanup is not auto-replayed |
| S11 | Estimated bytes, successful processing, and observed available-space change are separate |
| S12 | No inventory/decision uploads, telemetry, filename-bearing notifications, or automatic service installation |

No force flag, user exclusion override, or custom rule may weaken these invariants.

> **Owner decision D16 (2026-11-26): auto delete, an amendment to S01 and S02.** The user may give a standing permission to permanently delete what has waited in OMG Trash for a period they choose (1 day, 7 days, 1 month or 6 months). That permission, given once in a terminal or in the interface after a screen that says what it does, stands in for the per-run confirmation of S01; it is the only thing that does, and S02 still holds for everything else (a selection, a suggestion, a scan or a service event alone never deletes). The limits, none of which a setting can loosen:
>
> - It is off by default, cannot be turned on from a script (`omg auto-delete on` needs a terminal and the typed word `yes`), and exists only in builds with permanent delete.
> - It takes only items in OMG Trash that have waited the whole period and have not changed since they were added: no file newer than the time it was added, and not grown by more than half or by 1 GiB. A changed item, or one the last scan could not read completely, waits again from the start. Items the user keeps out (`K` in OMG Trash) are never taken.
> - Whole repositories, application data, toolchains, downloaded models, developer data (SDKs, Simulator devices, system images), old downloads and superseded copies are left out unless the user gave the wider permission on a second permission screen.
> - Every run scans first and deletes through the same `prepare_delete` and `delete_with_control` path as a manual delete, so S03, S06, S10 and S11 apply to each item unchanged.
> - Turning it off withdraws the permission at once; a run in progress stops before its next item.
> - A run starts at most once every 20 hours, by default only on mains power, from a scheduled job (launchd agent, Task Scheduler task or systemd user timer) that runs only `omg auto-delete run`. The scan-only background service never deletes. Each run that deletes something shows a notification with counts and sizes only, no paths (S12), and its items are listed under "Auto-deleted" in the Deleted tab.

> **Owner decision D17 (2026-11-28): what is refused, what is listed and what a scan adds.** It narrows S02's "a suggestion alone never deletes" into three groups, and no setting or catalog rule may move an item to a looser group:
>
> - **Refused:** only what would break the system or cannot be replaced: S03 and section 2 (system and application files, credentials and key stores, databases, VM disks, active repositories, standard home folders). A project's own env and key files are refused on their own and inside an ordinary folder, and go only with a whole old project or a cache.
> - **Listed only:** risky or personal items a scan never adds to OMG Trash, whatever their size or age: `cleanup::LISTED_ONLY_CATEGORIES` (application data, application items, app leftovers, container storage, duplicate files, fast growth, large files, old videos, stale agent worktrees, unrecognized stores) and `cleanup::AGED_LISTED_ONLY` (Xcode archives, conda environments). The user may still add them by hand and delete them after a confirmed plan.
> - **Added by a scan:** `cleanup::SUGGESTED_CATEGORIES` (regenerable caches, application caches, build output, old tool versions, session history, pristine old clones, unused toolchains, logs and temp) and, once big and unchanged for 30 days, `cleanup::AGED_CATEGORIES` (old downloads, superseded copies, ML models, developer data). Auto delete (D16) takes the second set only with the wider permission.
>
> `every_catalog_category_is_suggested_aged_or_listed_only_on_purpose` (`crates/omg-core/tests/suggestions.rs`) fails when a catalog category is in none or more than one of these sets, so a new category cannot be suggested by accident.

> **Owner decision D19 (2026-12-13): checking for and installing a newer release (S12).** When omg is started by the npm launcher (`OMG_NPM_ROOT` set by `bin/omg.js`), the interface asks the user's own npm for `oh-my-gigabytes@latest` once per start (`crates/omg-cli/src/update.rs`). This sends only the package name to the user's npm registry, nothing about the machine, its files or its findings, so it is not an S12 upload. `OMG_NO_UPDATE_CHECK=1` turns it off; a copy not started through npm never checks.
>
> - Only a higher `x.y.z` release is offered; pre-releases never are.
> - Installing runs only when the user chooses Update in Options, only when the running copy is npm's global install, and only on Linux and macOS: `npm install -g oh-my-gigabytes@<version>`, with npm's own signature and integrity checks and the launcher's release verification on the next start. omg never uses `sudo`; when npm cannot write its global folder, or on Windows (the running binary is locked), Options shows the command to run instead.
> - An update never runs from a scan, the service, auto delete or a scheduled job.

> **Owner decision (2026-12-06): a scan adds everything not refused.** This replaces D17's "listed only" and "once big and unchanged for 30 days" for what a scan adds: `Index::suggest` adds every finding that is not protected to OMG Trash (the in-use rule for project output under 500 MB stays). Adding is not deleting: every item still needs a confirmed plan, and the refused group is unchanged. Auto delete (D16) never takes `LISTED_ONLY_CATEGORIES` or `AGED_LISTED_ONLY` items (`Standing::ByHand`), and takes `AGED_CATEGORIES` and toolchains only with the wider permission.

> **Owner decision (2026-12-06): the interface in a browser (`omg web`).** `omg web` serves the same interface as the terminal one to a browser on the same computer. It is another front end, not another deletion path: it deletes only through `prepare_delete`, a confirmation bound to the plan's fingerprint and `delete_permanently`, and Docker only through `docker::Engine::remove`. The limits:
> - It listens on 127.0.0.1 only and drops connections from any other address.
> - The link it prints carries a one-time code in the URL fragment, which browsers never send to a server. The page trades it once for a random session token; every API call needs that token, and a used or wrong code gets nothing.
> - Every request must name this server in `Host` (stops DNS rebinding) and, when it has one, in `Origin`; a change must also carry `Origin`, a JSON content type and no cross-site `Sec-Fetch-Site`, so another site cannot send one.
> - Delete plans stay on the server. The page sends back only a fingerprint, which works once, and only for a plan this server issued.
> - Responses forbid framing, caching, referrers and any script or style not served by omg itself. The server logs no paths.

> **Owner decision D18 (2026-12-13): one folder may go with the key and database files inside it, an amendment to S03.** A folder the user chose that holds files protected only by their name (key and credential files such as `.pem` and `.key`, databases, disk images, unfinished downloads: `policy::SECRET_FILE` and `policy::DATA_FILE`) is refused by any bigger delete, and the review says so before anything runs. The user may delete that one folder on its own (`Index::prepare_delete_alone`, `Kind::Alone`) after a second confirmation that lists the protected files inside. The limits:
> - Only one folder, chosen alone, in the terminal or browser interface. Plans with several items, `omg clean` and auto delete (D16) never use it.
> - Only folders that are otherwise deletable as plain folders or old projects. The folder's own verdict (home only, standard folders, active repositories, macOS hazards) is unchanged.
> - Everything else inside still refuses it: protected folder names (`.ssh`, `.gnupg`, `.aws`, `.git` and the rest), excluded entries (`.npmrc`, `.git-credentials`, `.pgpass`), media libraries, app bundles, container VMs, mount points and links, which are removed and never followed.
> - The confirmation lists the protected files found by the last scan, and the confirmed plan includes that list. The delete re-checks every entry on disk as before: a replaced folder or a newly appeared item of the kinds above stops it.

> **Owner decision (2026-12-03): old videos and application folders.** Within D17:
>
> - Screen recordings saved by macOS directly in `~/Library/Group Containers/group.com.apple.screencapture/ScreenRecordings/` are the user's own files, not application state, so `policy::private_library` no longer protects them. Old videos there and in the personal folders are listed (`old_media`) and deletable after a confirmed plan, never added by a scan. Videos inside an active repository stay refused.
> - Named cache folders inside application data (`Cache`, `Code Cache`, `GPUCache`, `CachedData` and the like, `catalog::APP_CACHE_NAMES`) are regenerable and go to OMG Trash (category `app_caches`). Other large items of application data are listed only (`app_data`), and on macOS any path inside `~/Library/Application Support` gets a warning that the app may lose data.

> **Current implementation note (2026-10-15, WP01):** S07 is the design baseline for *ordinary* cleanup. Owner decision D15 adds an explicit, home-only **permanent** deletion flow (`cleanup::Index::delete_permanently`) on Linux and, since 2026-10-15 at the owner's request, Windows NTFS (delete by verified handle; see [windows-evidence.md](windows-evidence.md)). That flow is not Trash, is not recoverable, and is a development implementation without qualification. The `0.1.0-beta.1` release builds for Linux and Windows include it, on the owner's decision of 2026-10-24, declared `development-unqualified` (macOS builds have no delete). S02, S03, S06, S10 and S11 still apply to it. The older `planning::execute` Trash path still always denies. OS Trash is not implemented. See linux-release-implementation-plan.md for the qualification gates.

## 2. Protected data

Core policy combines native protected roots, exact sensitive components, positive rule scope, entry types, identities, and adapter evidence. A blocklist alone cannot classify all sensitive files.

| Class | Examples / required behavior |
| --- | --- |
| System/application critical | OS directories, installed application binaries/data needed for operation, protected parents; deny ordinary removal |
| Credentials | `.ssh`, keychains, `.gnupg`, credential managers, token/config stores, known secret files; exclude actions and avoid logging contents. Owner decision (2026-11-28): a project's own env and key files (`policy::project_secret`) are never deletable alone or inside an ordinary folder, but go with a whole old project (a Git repository judged stale, or a folder outside Git with a project file and nothing changed for 30 days) and with caches and dependency folders; credential stores such as `.ssh` and `.password-store` still block everything around them |
| Databases | Known storage roots, database files and sidecars, live managed stores; deny parent removal that contains them |
| VM/container storage | Virtual disks, snapshots/backing chains, Docker volumes/managed data; inventory only where safe |
| Repositories | Repository roots, `.git` directory/file, case variants as appropriate, bare repositories, nested/worktree metadata; no actions inside known repos initially |
| Active/transient work | Partial downloads, lock/in-use indicators, installation staging, supported adapter activity; deny on evidence or uncertainty |
| Cloud | Known provider roots, recall/offline/reparse placeholders and virtual directories; do not descend where metadata can trigger fetch |
| Root/parent targets | Filesystem root, home root, application state root, protected parents, volume mount root; never action targets |
| Unknown special entries | Devices, sockets, pipes, unsupported types/redirections or missing identity; no action |

User-configured exclusions only add protection. Ignoring a recommendation changes visibility, not authorization. Renamed secrets/databases cannot always be detected without content analysis; positive narrow evidence is essential and broad cache-parent removal must fail when contents cannot be adequately classified.

Inventory may show protected storage if metadata access is safe. It must label omitted subtrees and never suggest that reading them grants deletion permission.

## 3. Threat model

### Assets and trust boundaries

Protect user data, credentials, repositories, availability, truthful index/history, release authenticity, and local privacy. Untrusted inputs include filesystem names/topology, concurrent processes, rule packages before verification, cached metadata, user-edited config/index, executable discovery, terminal escape sequences, archive contents, IPC messages, and network responses.

Trust the reviewed application/policy build, its verified catalog trust roots, and OS primitives within tested capabilities. An attacker with the same account can often modify user-owned executables/state; OMG is not a security boundary against a fully compromised user account or kernel. It must still reject malformed plans, path substitutions, forged cached targets, and unsafe redirection rather than treating local files as inherently trustworthy.

| Threat | Required mitigation |
| --- | --- |
| Symlink/junction/ancestor substitution | Anchored native path resolution, parent identity checks, no-follow acquisition, reject unexpected redirection |
| Mount swaps/bind aliases | Mount incarnation/capability checks, no-cross-boundary operation scope |
| Target replaced or directory gains protected child | Fresh native validation; no parent removal without recursive safety evidence and safe acquisition semantics |
| Tampered catalog/cache | Verified signed catalog; strict schema/capabilities; cache never deletion proof |
| Malicious rule requests arbitrary command | Builtin action enums only, core scopes and protection independent of TOML |
| Malicious filenames | Native raw paths; sanitized terminal display; parameterized SQL; argv/native APIs, no shell |
| PATH/interpreter hijack | Explicit validated executable resolution/version, safe environment/cwd, no project-local tool execution by default |
| State-dir symlink/ACL abuse | Validate state location/ownership, private permissions, bounded files and authenticated local IPC |
| Crash after moving file | Durable intent, native receipt when possible, unresolved outcome state, user-visible reconciliation; no retry |
| Resource exhaustion | Bounded queues/descriptors/DB/logs; backpressure; stop scheduling on cancellation/disk-full |
| Release/download replacement | Pinned signing root, authenticated exact target/version/digest, provenance verification and safe extraction |
| Privacy leakage | Local storage, default redaction, no diagnostic uploads, opt-in detailed display/export |

## 4. Authorization flow

```text
explicit selection -> policy-filtered frozen plan -> preview
    -> explicit confirmation bound to fingerprint
    -> acquire operation lock -> durable intent
    -> immediate native revalidation/acquisition -> approved handler
    -> durable per-target outcome -> summary + volume samples
```

The preview validates path/type/identity, rule scope/version/evidence, protection, permitted action, privilege, coverage, and warning data. The fingerprint includes target raw paths and identities, action scope, versions, estimates, and warnings. Confirmation is session-local, one-use, short-lived, and never stored as reusable authority.

After confirmation, revalidate again for each target. Never silently add newly discovered targets to an authorized group. Material changes to action, target set, warnings, policy/catalog version, or identity invalidate the plan and require a new review. Disappeared/unsafe individual targets may be skipped and reported; increased or changed scope cannot be approved implicitly.

Directory operations require evidence for every descendant affected by moving the parent. Reject if enumeration is incomplete, there is an excluded/protected descendant, a nested mount/redirection, or concurrent change that cannot be safely contained. A parent timestamp check alone is inadequate.

## 5. TOCTOU and Trash: unresolved release gate

Calling `canonicalize`, `symlink_metadata`, or even `openat2`, then passing the pathname to `trash::delete` leaves a gap: the pathname can refer to a new object when the handler resolves it. Native handles help validate/acquire objects but do not automatically constrain a later path-based Trash API.

Required platform spike:

1. Anchor and validate the allowed scope and all ancestors using native identities/no-follow primitives.
2. Determine whether native Trash can consume a stable acquired object, or whether a safe claim/staging mechanism is needed.
3. If staging is investigated, record intent before mutation; claim into private same-volume staging using reviewed native semantics, then compare the claimed identity **before** Trash. Never treat ordinary rename as an atomic compare-and-swap against expected identity.
4. Test a substituted protected target, concurrent directory writers, open handles, cross-volume paths, and crash during staging. A wrong claimed object must never be trashed. Restoration must avoid overwriting a replacement at the original location; failure leaves an explicit recovery record.
5. Preserve native Trash metadata/restore usability; staging must not silently make the only recorded original location a private temporary path.
6. If safe semantics cannot be demonstrated for an environment/target type, expose it informationally and deny cleanup.

Staging is an investigation, not an approved general solution. It is itself a mutation, can move the wrong substituted object, and may not freeze descendant writers. Passing filesystem race tests is required before any implementation advertises directory cleanup. Linux path-relative resolution controls, Windows no-reparse handles, and macOS native acquisition all need independent certification.

Audit the chosen `trash` version's Linux mount enumeration and other libraries in the process for the documented non-thread-safe mount-query interactions. Serializing only OMG's own adapter calls is not sufficient if other code invokes incompatible libc APIs concurrently.

## 6. Dedicated utility adapters

No generic shell runner is exposed. Each reviewed adapter contains:

- Fixed action ID, supported platform/tool versions, trusted executable acquisition, argument construction, safe environment/cwd.
- Explicit target/scope and maximum effects, expected preconditions, activity detection, privilege requirements.
- Exact preview text, reversibility/irreversibility warning, timeouts and cancellation semantics, bounded output.
- Per-target or clearly group-scoped outcome interpretation and relevant postchecks.

The catalog can request only builtin capabilities and validated parameters. Executing a tool is code execution even for “cache info”; PATH, Python startup/customization, user config, and plugin loading require review. Do not run commands to infer dependencies during ordinary scans. If effects cannot be bounded/described, remain info-only. No elevated operation is added to gain access to protected data.

## 7. Failure and cancellation semantics

| Event | Behavior |
| --- | --- |
| Stale/missing/replaced target | Skip with typed reason; never retarget by filename |
| Unknown scope/identity/incomplete child inventory | Deny action; preserve informational finding |
| Trash unavailable/full/permission denied | Fail without permanent deletion fallback |
| Native API partially processes a group | Record individual known outcomes; do not call whole group successful |
| Cancellation before mutation | Stop; leave filesystem unchanged |
| Cancellation during an atomic native move | Finish/reconcile that step, then stop before next target |
| Utility cannot be safely interrupted | Show stopping/adapter limitation; do not imply rollback |
| Crash between intent and outcome | Mark unresolved on restart; reconcile without automatic cleanup |
| Audit storage fails before mutation | Do not begin the target operation |
| Audit storage fails after mutation | Stop subsequent work, surface outcome uncertainty and available recovery evidence |

Trash is not a universal undo promise. Automatic restoration or automatic replay must not occur merely because the application restarts.

## 8. Security reporting and release review

Before public release, publish an actual security contact/private reporting mechanism and tested supported-version policy. Do not invent an email address in documentation. Security reports should use synthetic reproductions where possible and avoid public sensitive filenames/logs. Review safety-critical changes, catalog promotions to Safe, new actions, release keys, and platform capabilities explicitly. Record findings and regression fixtures locally in the project.
