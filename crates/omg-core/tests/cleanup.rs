#![cfg(all(
    any(target_os = "linux", target_os = "macos"),
    feature = "permanent-delete"
))]
use omg_core::{Index, ScanOptions, cleanup::Gate, scanner};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64},
    },
};

fn setup() -> (tempfile::TempDir, tempfile::TempDir) {
    let home = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    fs::set_permissions(state.path(), fs::Permissions::from_mode(0o700)).unwrap();
    (home, state)
}
fn scan(index: &mut Index, root: &Path) {
    // A Git or chflags child forked by a parallel test can hold an inherited lock descriptor until
    // it execs, so a strict scan here may briefly see the lock as taken.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let report = loop {
        match scanner::scan(
            index,
            &ScanOptions {
                root: root.to_path_buf(),
                workers: 2,
                exclusions: vec![],
                full: true,
                publish_partial: false,
            },
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU64::new(0)),
        ) {
            Err(error)
                if error.downcast_ref::<omg_core::index::Busy>().is_some()
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            other => break other.unwrap(),
        }
    };
    assert_eq!(report.state, "complete");
}
fn id_of(index: &Index, path: &[u8]) -> i64 {
    index
        .marked()
        .unwrap()
        .into_iter()
        .find(|m| m.path == path)
        .unwrap()
        .id
}

#[test]
fn trash_list_only_saves_paths_and_permanent_delete_removes_after_confirmation() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir_all(h.join("cache/deep")).unwrap();
    fs::write(h.join("cache/deep/blob"), vec![1u8; 300_000]).unwrap();
    fs::write(h.join("outside-target"), b"keep me").unwrap();
    symlink(h.join("outside-target"), h.join("cache/link")).unwrap();
    fs::write(h.join("big.iso"), vec![2u8; 200_000]).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let before = index.subtree(b"").unwrap().unwrap().allocated;

    assert_eq!(index.mark(b"cache", 300_000, h).unwrap(), Gate::Allowed);
    assert_eq!(index.mark(b"big.iso", 200_000, h).unwrap(), Gate::Allowed);
    assert_eq!(index.marked().unwrap().len(), 2);
    assert!(
        h.join("cache/deep/blob").exists(),
        "marking never touches disk"
    );
    index.unmark(id_of(&index, b"big.iso")).unwrap();
    assert_eq!(index.marked().unwrap().len(), 1);

    let plan = index.prepare_delete(&[id_of(&index, b"cache")], h).unwrap();
    assert!(
        index.delete_permanently(&plan, "wrong", h).is_err(),
        "needs the exact plan"
    );
    assert!(h.join("cache").exists());
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert_eq!(report.deleted, vec![b"cache".to_vec()]);
    assert!(report.skipped.is_empty());
    assert!(!h.join("cache").exists());
    assert_eq!(
        fs::read(h.join("outside-target")).unwrap(),
        b"keep me",
        "links are never followed"
    );
    assert!(h.join("big.iso").exists());
    // The index is adjusted without a rescan and the item leaves OMG Trash.
    assert!(index.subtree(b"cache").unwrap().is_none());
    assert!(index.subtree(b"").unwrap().unwrap().allocated < before);
    assert!(index.marked().unwrap().is_empty());
    let history = index.history().unwrap();
    assert!(
        history
            .iter()
            .any(|h| h.kind == "delete" && h.outcome == "deleted")
    );
}

#[test]
fn protected_outside_home_and_replaced_targets_are_never_deleted() {
    let (base, state) = setup();
    let root = base.path();
    let home = root.join("home");
    fs::create_dir_all(home.join(".ssh")).unwrap();
    fs::write(home.join(".ssh/id"), b"secret").unwrap();
    fs::write(home.join("app.sqlite"), b"db").unwrap();
    fs::write(root.join("system.bin"), b"sys").unwrap();
    fs::write(home.join("swap-me"), b"original").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, root);
    for (path, why) in [
        (b"home/.ssh".as_slice(), "sensitive"),
        (b"home/app.sqlite".as_slice(), "database"),
        (b"system.bin".as_slice(), "outside your home"),
        (b"home".as_slice(), "outside your home"),
    ] {
        let error = index.mark(path, 1, &home).unwrap_err().to_string();
        assert!(error.contains("cannot add"), "{why}: {error}");
    }
    assert_eq!(
        index.mark(b"home/swap-me", 8, &home).unwrap(),
        Gate::Allowed
    );
    // Replace the file after it was saved: same name, different object.
    fs::remove_file(home.join("swap-me")).unwrap();
    fs::write(home.join("swap-me"), b"new important data").unwrap();
    let plan = index
        .prepare_delete(&[id_of(&index, b"home/swap-me")], &home)
        .unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), &home)
        .unwrap();
    assert!(report.deleted.is_empty());
    assert!(report.skipped[0].1.contains("replaced"));
    assert_eq!(
        fs::read(home.join("swap-me")).unwrap(),
        b"new important data"
    );
}

fn wait_for_cleanup(state: &Path) {
    // A parallel test's child can briefly inherit the first delete's lock before exec.
    omg_core::index::lock_wait(state, "cleanup.lock", omg_core::index::LOCK_WAIT)
        .unwrap()
        .unlock()
        .unwrap();
}

#[test]
fn active_repos_lock_but_build_folders_and_stale_repos_are_deletable() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir_all(h.join("proj/.git")).unwrap();
    fs::write(h.join("proj/.git/HEAD"), b"ref").unwrap();
    fs::write(h.join("proj/main.rs"), b"fn main() {}").unwrap();
    fs::create_dir_all(h.join("proj/target/debug")).unwrap();
    fs::write(h.join("proj/target/debug/app"), vec![0u8; 50_000]).unwrap();
    fs::create_dir_all(h.join("old/.git")).unwrap();
    fs::write(h.join("old/.git/HEAD"), b"ref").unwrap();
    fs::write(h.join("old/notes.md"), b"old work").unwrap();
    // Make "old" untouched for 60 days.
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(60 * 86_400);
    for path in ["old/notes.md", "old/.git/HEAD", "old/.git", "old"] {
        let file = fs::File::open(h.join(path)).unwrap();
        file.set_modified(past).unwrap();
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);

    // Active repository: its own files and the repository itself are locked...
    assert!(
        index
            .mark(b"proj/main.rs", 1, h)
            .unwrap_err()
            .to_string()
            .contains("active Git repository")
    );
    assert!(index.mark(b"proj", 1, h).is_err());
    // ...but its build output is deletable after a warning.
    assert!(
        matches!(index.mark(b"proj/target", 50_000, h).unwrap(), Gate::Warn(w) if w.contains("build/dependency"))
    );
    let plan = index
        .prepare_delete(&[id_of(&index, b"proj/target")], h)
        .unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert_eq!(report.deleted.len(), 1, "{:?}", report.skipped);
    assert!(!h.join("proj/target").exists() && h.join("proj/.git/HEAD").exists());

    wait_for_cleanup(state.path());
    // A repository untouched for 60 days can be deleted as a whole, .git included.
    assert!(
        matches!(index.mark(b"old", 1, h).unwrap(), Gate::Warn(w) if w.contains("untouched for"))
    );
    let plan = index.prepare_delete(&[id_of(&index, b"old")], h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert_eq!(report.deleted.len(), 1, "{:?}", report.skipped);
    assert!(!h.join("old").exists());
}

#[test]
fn old_projects_go_with_their_env_and_key_files_but_nothing_else_does() {
    let (home, state) = setup();
    let h = home.path();
    for project in ["old", "recent"] {
        write_bytes(&h.join(project).join("package.json"), 10);
        write_bytes(&h.join(project).join("src/index.js"), 100);
        write_bytes(&h.join(project).join(".env.local"), 10);
        write_bytes(&h.join(project).join("config/credentials.json"), 10);
        write_bytes(&h.join(project).join("certs/dev.p12"), 10);
        write_bytes(&h.join(project).join("node_modules/pkg/.env.local"), 10);
    }
    write_bytes(&h.join("data/package.json"), 10);
    write_bytes(&h.join("data/app.db"), 10);
    write_bytes(&h.join("data/token.pem"), 10);
    write_bytes(&h.join("backup/.env.local"), 10);
    age(&h.join("old"), days_ago(60));
    age(&h.join("data"), days_ago(60));
    age(&h.join("backup"), days_ago(60));
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);

    // The secret file on its own, or inside a folder that is not an old project, is refused.
    assert!(index.mark(b"old/.env.local", 1, h).is_err());
    assert!(index.mark(b"old/config/credentials.json", 1, h).is_err());
    assert!(matches!(index.mark(b"old", 1, h).unwrap(), Gate::Warn(w) if w.contains(".env files")));
    index.mark(b"recent", 1, h).unwrap();
    index.mark(b"backup", 1, h).unwrap();
    index.mark(b"data", 1, h).unwrap();
    let ids = ["old", "recent", "backup", "data"].map(|p| id_of(&index, p.as_bytes()));
    let alone = index.prepare_delete_alone(ids[3], h).unwrap();
    assert!(alone.protected.contains(&b"data/token.pem".to_vec()));
    assert!(alone.protected.contains(&b"data/app.db".to_vec()));
    index.discard_plan(&alone.fingerprint);
    let plan = index.prepare_delete(&ids, h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert!(!h.join("old").exists(), "{:?}", report.skipped);
    assert_eq!(report.skipped.len(), 3, "{:?}", report.skipped);
    wait_for_cleanup(state.path());
    // Dependencies of a recent project go even with an env file inside.
    index.mark(b"recent/node_modules", 1, h).unwrap();
    let plan = index
        .prepare_delete(&[id_of(&index, b"recent/node_modules")], h)
        .unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert!(
        !h.join("recent/node_modules").exists(),
        "{:?}",
        report.skipped
    );
    for kept in ["recent/.env.local", "backup/.env.local", "data/app.db"] {
        assert!(h.join(kept).exists(), "{kept}");
    }
}

#[test]
fn caches_may_contain_key_like_files_but_never_sensitive_folders() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir_all(h.join(".cache/uv/pkg/tests")).unwrap();
    fs::write(h.join(".cache/uv/pkg/tests/fixture.pem"), b"test cert").unwrap();
    fs::write(h.join(".cache/uv/pkg/data.sqlite"), b"package data").unwrap();
    fs::create_dir_all(h.join("Documents/project")).unwrap();
    fs::write(h.join("Documents/project/app.db"), b"real data").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b".cache/uv", 1, h).unwrap();
    index.mark(b"Documents/project", 1, h).unwrap();
    let ids = [
        id_of(&index, b".cache/uv"),
        id_of(&index, b"Documents/project"),
    ];
    let plan = index.prepare_delete(&ids, h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    // The cache goes despite package files that look like keys/databases...
    assert!(!h.join(".cache/uv").exists());
    // ...an ordinary folder with a real database inside does not.
    assert!(h.join("Documents/project/app.db").exists());
    assert!(
        report
            .skipped
            .iter()
            .any(|(p, why)| p == b"Documents/project" && why.contains("protected"))
    );
}

#[test]
fn scans_suggest_caches_and_large_files_and_respect_dismissal() {
    let (home, state) = setup();
    let h = home.path();
    // Only the uv cache matches a cache rule here; the big file is a "review" finding.
    fs::create_dir_all(h.join(".cache/uv/archive")).unwrap();
    fs::write(h.join(".cache/uv/archive/wheel"), vec![1u8; 400_000]).unwrap();
    let big = fs::File::create(h.join("movie.mkv")).unwrap();
    big.set_len(150 << 20).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let listed = index.suggest(h).unwrap();
    let mut marked = index.marked().unwrap();
    assert_eq!(listed, 2);
    marked.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(marked[0].path, b".cache/uv");
    assert_eq!(marked[1].path, b"movie.mkv");
    assert!(marked.iter().all(|m| m.source == "auto"));
    index.unmark(marked[1].id).unwrap();
    fs::remove_file(h.join("movie.mkv")).unwrap();
    scan(&mut index, h);
    assert!(
        h.join(".cache/uv/archive/wheel").exists(),
        "suggesting never touches disk"
    );

    // Removing a suggestion keeps it dismissed across later scans.
    index.unmark(marked[0].id).unwrap();
    assert_eq!(index.suggest(h).unwrap(), 0);
    let after = index.marked().unwrap();
    assert!(after.is_empty(), "a dismissed suggestion is not re-added");
    // It comes back once it has doubled since it was removed.
    fs::write(h.join(".cache/uv/archive/wheel2"), vec![1u8; 500_000]).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let back = index.marked().unwrap();
    assert_eq!(back.len(), 1, "a suggestion that doubled returns");
    assert_eq!(back[0].source, "auto");
    // And once enough time has passed, even without growth.
    index.unmark(back[0].id).unwrap();
    index.suggest(h).unwrap();
    assert!(index.marked().unwrap().is_empty());
    let db = rusqlite::Connection::open(state.path().join("index.sqlite")).unwrap();
    let long_ago = omg_core::now() - (omg_core::cleanup::SUGGESTION_RETURN_DAYS + 1) * 86_400;
    db.execute("UPDATE marked SET dismissed=?", [long_ago])
        .unwrap();
    index.suggest(h).unwrap();
    assert_eq!(index.marked().unwrap().len(), 1, "an old removal expires");
    // A removal recorded before removal times were kept has expired too.
    index.unmark(index.marked().unwrap()[0].id).unwrap();
    db.execute("UPDATE marked SET dismissed=1", []).unwrap();
    index.suggest(h).unwrap();
    assert_eq!(index.marked().unwrap().len(), 1);
    // The user can still add it explicitly.
    index.unmark(index.marked().unwrap()[0].id).unwrap();
    assert_eq!(index.mark(b".cache/uv", 1, h).unwrap(), Gate::Allowed);
    assert_eq!(index.marked().unwrap()[0].source, "user");
    assert!(index.auto_trash().unwrap(), "auto-fill is on by default");
    index.set_auto_trash(false).unwrap();
    assert!(!index.auto_trash().unwrap());
    index.set_auto_trash(true).unwrap();
    assert!(index.auto_trash().unwrap());
    assert_eq!(index.theme().unwrap(), "auto");
    index.set_theme("light").unwrap();
    assert_eq!(index.theme().unwrap(), "light");
    assert!(index.set_theme("blue").is_err());
    assert_eq!(index.theme().unwrap(), "light");
}

#[test]
fn stale_project_dependencies_are_suggested_but_tool_installs_are_not() {
    let (home, state) = setup();
    let h = home.path();
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(90 * 86_400);
    let make = |dir: &str| {
        fs::create_dir_all(h.join(dir).join("node_modules/pkg")).unwrap();
        fs::write(h.join(dir).join("package.json"), b"{}").unwrap();
        fs::write(
            h.join(dir).join("node_modules/pkg/index.js"),
            vec![0u8; 2 << 20],
        )
        .unwrap();
        for p in [
            "node_modules/pkg/index.js",
            "node_modules/pkg",
            "node_modules",
            "package.json",
            "",
        ] {
            fs::File::open(h.join(dir).join(p))
                .unwrap()
                .set_modified(past)
                .unwrap();
        }
    };
    make("projects/old-site");
    make(".nvm/versions/node/v22/lib/node_modules/some-cli");
    // A fresh project is not suggested.
    fs::create_dir_all(h.join("projects/fresh/node_modules/pkg")).unwrap();
    fs::write(h.join("projects/fresh/package.json"), b"{}").unwrap();
    fs::write(
        h.join("projects/fresh/node_modules/pkg/index.js"),
        vec![0u8; 2 << 20],
    )
    .unwrap();
    for p in [
        "projects/old-site",
        "projects",
        ".nvm/versions/node/v22/lib/node_modules",
        ".nvm/versions/node/v22/lib",
        ".nvm/versions/node/v22",
        ".nvm/versions/node",
        ".nvm/versions",
        ".nvm",
    ] {
        fs::File::open(h.join(p))
            .unwrap()
            .set_modified(past)
            .unwrap();
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let marked: Vec<Vec<u8>> = index
        .marked()
        .unwrap()
        .into_iter()
        .map(|m| m.path)
        .collect();
    assert_eq!(
        marked,
        vec![b"projects/old-site/node_modules".to_vec()],
        "{:?}",
        marked
            .iter()
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .collect::<Vec<_>>()
    );
}

/// Capability refusal is enforced in the backend: a scan root whose filesystem is not an accepted
/// profile (here procfs) refuses both plan creation and permanent deletion, and neither writes an
/// operation record. The plan is built first, so only the backend check can stop the deletion.
#[cfg(target_os = "linux")]
#[test]
fn unsupported_root_refuses_plan_and_delete_with_zero_mutations() {
    let (home, state) = setup();
    let h = home.path();
    fs::write(h.join("cache.bin"), b"keep me").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"cache.bin", 7, h).unwrap();
    let id = id_of(&index, b"cache.bin");
    let plan = index.prepare_delete(&[id], h).unwrap();
    assert_eq!(plan.items.len(), 1);

    // Point the published scan at procfs, which is not an accepted filesystem profile.
    let db = rusqlite::Connection::open(state.path().join("index.sqlite")).unwrap();
    db.execute(
        "UPDATE scans SET root=?1 WHERE id=(SELECT scan_id FROM active)",
        [b"/proc".as_slice()],
    )
    .unwrap();

    let error = index.prepare_delete(&[id], h).unwrap_err().to_string();
    assert!(error.contains("unsupported filesystem"), "{error}");
    let error = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap_err()
        .to_string();
    assert!(error.contains("unsupported filesystem"), "{error}");

    let operations: i64 = db
        .query_row("SELECT COUNT(*) FROM operations", [], |r| r.get(0))
        .unwrap();
    assert_eq!(operations, 0, "a refused delete must not write intent");
    assert_eq!(fs::read(h.join("cache.bin")).unwrap(), b"keep me");
}

/// A reviewed plan is one-use and session-bound. Replaying it, or presenting it to a reopened
/// index (a new session), deletes nothing. A fresh review of the same item still works.
#[test]
fn reviewed_plan_is_one_use_and_does_not_survive_a_new_session() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("scratch")).unwrap();
    fs::write(h.join("scratch/a.bin"), b"data").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"scratch", 4096, h).unwrap();
    let id = id_of(&index, b"scratch");

    // Plan from the first session, then reopen: the plan must not work there.
    let stale = index.prepare_delete(&[id], h).unwrap();
    drop(index);
    let mut index = Index::open(state.path()).unwrap();
    let error = index
        .delete_permanently(&stale, &stale.fingerprint, h)
        .unwrap_err()
        .to_string();
    assert!(error.contains("not issued by this session"), "{error}");
    assert!(h.join("scratch/a.bin").exists());

    // A fresh review in this session deletes once; replaying that plan does nothing.
    let plan = index.prepare_delete(&[id], h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(report.deleted, vec![b"scratch".to_vec()]);
    assert!(!h.join("scratch").exists());
    let error = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap_err()
        .to_string();
    assert!(error.contains("already used"), "{error}");
}

fn history_targets(index: &Index, kind_outcome: &str) -> Vec<(Vec<u8>, String)> {
    index
        .history()
        .unwrap()
        .into_iter()
        .find(|h| h.kind == "delete" && h.outcome == kind_outcome)
        .map(|h| h.targets.into_iter().map(|t| (t.path, t.outcome)).collect())
        .unwrap_or_default()
}

/// Intent write failure: the operation and its target rows are one transaction. When it fails,
/// nothing is deleted and no operation is recorded.
#[test]
fn failed_intent_write_means_zero_mutations_and_no_operation() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("scratch")).unwrap();
    fs::write(h.join("scratch/a.bin"), b"keep").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"scratch", 4096, h).unwrap();
    let id = id_of(&index, b"scratch");
    let plan = index.prepare_delete(&[id], h).unwrap();

    let db = rusqlite::Connection::open(state.path().join("index.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER fail_targets BEFORE INSERT ON delete_targets BEGIN SELECT RAISE(ABORT,'injected intent failure'); END;",
    )
    .unwrap();
    let error = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap_err()
        .to_string();
    assert!(error.contains("injected intent failure"), "{error}");
    assert_eq!(fs::read(h.join("scratch/a.bin")).unwrap(), b"keep");
    let operations: i64 = db
        .query_row("SELECT COUNT(*) FROM operations", [], |r| r.get(0))
        .unwrap();
    assert_eq!(operations, 0);
}

/// Cancellation stops before the next target. Nothing new starts, and the remaining targets are
/// recorded as `unattempted` rather than silently dropped.
#[test]
fn cancellation_before_a_target_records_it_as_unattempted() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("one")).unwrap();
    fs::write(h.join("one/a.bin"), b"1").unwrap();
    fs::create_dir(h.join("two")).unwrap();
    fs::write(h.join("two/b.bin"), b"2").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"one", 4096, h).unwrap();
    index.mark(b"two", 4096, h).unwrap();
    let ids = [id_of(&index, b"one"), id_of(&index, b"two")];
    let plan = index.prepare_delete(&ids, h).unwrap();

    let cancel = AtomicBool::new(true);
    let report = index
        .delete_with_control(&plan, &plan.fingerprint, h, Some(&cancel), |_| {})
        .unwrap();
    assert!(report.cancelled);
    assert!(report.deleted.is_empty());
    assert!(h.join("one/a.bin").exists() && h.join("two/b.bin").exists());
    let targets = history_targets(&index, "cancelled");
    assert_eq!(targets.len(), 2);
    assert!(targets.iter().all(|(_, outcome)| outcome == "unattempted"));
}

/// An attempt that never finished (process killed after intent) is labelled honestly after restart.
/// Its targets are not replayed by the next delete.
#[test]
fn interrupted_attempt_is_labelled_after_restart_and_never_replayed() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("scratch")).unwrap();
    fs::write(h.join("scratch/a.bin"), b"data").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"scratch", 4096, h).unwrap();
    let id = id_of(&index, b"scratch");
    drop(index);

    // Simulate a killed run: an operation and target left at `intent`.
    let db = rusqlite::Connection::open(state.path().join("index.sqlite")).unwrap();
    db.execute(
        "INSERT INTO operations(created,kind,fingerprint,outcome,detail) VALUES(1,'delete','x','intent','{}')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO delete_targets(operation,item,path,outcome,detail,updated) VALUES(last_insert_rowid(),?,?,'intent','',1)",
        rusqlite::params![id, b"scratch".to_vec()],
    )
    .unwrap();
    drop(db);

    let mut index = Index::open(state.path()).unwrap();
    let fresh = index.prepare_delete(&[id], h).unwrap();
    index
        .delete_permanently(&fresh, &fresh.fingerprint, h)
        .unwrap();
    let interrupted: Vec<String> = index
        .history()
        .unwrap()
        .into_iter()
        .filter(|h| h.kind == "delete")
        .flat_map(|h| h.targets.into_iter().map(|t| t.outcome))
        .collect();
    assert!(
        interrupted.contains(&"interrupted-outcome-unknown".to_string()),
        "{interrupted:?}"
    );
    assert!(
        !h.join("scratch").exists(),
        "the fresh review still deletes"
    );
}

/// A removal that fails partway is `partial`, not `skipped`, and marks the totals for a rescan.
#[test]
fn partial_removal_is_reported_as_partial_and_flags_reconcile() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir_all(h.join("scratch/locked")).unwrap();
    fs::write(h.join("scratch/a.bin"), b"removable").unwrap();
    fs::write(h.join("scratch/locked/b.bin"), b"stuck").unwrap();
    fs::set_permissions(h.join("scratch/locked"), fs::Permissions::from_mode(0o555)).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"scratch", 4096, h).unwrap();
    let id = id_of(&index, b"scratch");
    let plan = index.prepare_delete(&[id], h).unwrap();

    let result = index.delete_permanently(&plan, &plan.fingerprint, h);
    // Restore before asserting so the temporary home can always be removed.
    fs::set_permissions(h.join("scratch/locked"), fs::Permissions::from_mode(0o755)).unwrap();
    let report = result.unwrap();
    assert!(report.deleted.is_empty());
    assert!(report.removed_entries >= 1, "{report:?}");
    assert!(report.needs_reconcile);
    assert!(
        !h.join("scratch/a.bin").exists(),
        "removed entries stay removed"
    );
    assert!(h.join("scratch/locked/b.bin").exists());
    let targets = history_targets(&index, "partial");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].1, "partial");
}

/// Race barriers. The target is changed after validation and before mutation. The mutation must
/// judge the object it finds, so a substituted object survives.
#[test]
fn directory_replaced_after_validation_survives() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("scratch")).unwrap();
    fs::write(h.join("scratch/a.bin"), b"original").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"scratch", 4096, h).unwrap();
    let id = id_of(&index, b"scratch");
    let plan = index.prepare_delete(&[id], h).unwrap();

    let report = index
        .delete_with_control(&plan, &plan.fingerprint, h, None, |path| {
            if path == b"scratch" {
                fs::rename(h.join("scratch"), h.join("moved")).unwrap();
                fs::create_dir(h.join("scratch")).unwrap();
                fs::write(h.join("scratch/new.txt"), b"new important data").unwrap();
            }
        })
        .unwrap();
    assert!(report.deleted.is_empty(), "{report:?}");
    assert_eq!(
        fs::read(h.join("scratch/new.txt")).unwrap(),
        b"new important data"
    );
}

#[test]
fn directory_swapped_for_symlink_never_leads_outside_home() {
    let (home, state) = setup();
    let h = home.path();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), b"secret").unwrap();
    fs::create_dir(h.join("scratch")).unwrap();
    fs::write(h.join("scratch/a.bin"), b"data").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"scratch", 4096, h).unwrap();
    let id = id_of(&index, b"scratch");
    let plan = index.prepare_delete(&[id], h).unwrap();

    index
        .delete_with_control(&plan, &plan.fingerprint, h, None, |path| {
            if path == b"scratch" {
                fs::remove_dir_all(h.join("scratch")).unwrap();
                symlink(outside.path(), h.join("scratch")).unwrap();
            }
        })
        .unwrap();
    assert_eq!(
        fs::read(outside.path().join("secret.txt")).unwrap(),
        b"secret"
    );
}

#[test]
fn protected_child_inserted_after_validation_stops_the_delete() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("scratch")).unwrap();
    fs::write(h.join("scratch/a.bin"), b"data").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"scratch", 4096, h).unwrap();
    let id = id_of(&index, b"scratch");
    let plan = index.prepare_delete(&[id], h).unwrap();

    let report = index
        .delete_with_control(&plan, &plan.fingerprint, h, None, |path| {
            if path == b"scratch" {
                fs::create_dir(h.join("scratch/.ssh")).unwrap();
                fs::write(h.join("scratch/.ssh/id_ed25519"), b"key").unwrap();
            }
        })
        .unwrap();
    assert!(report.deleted.is_empty(), "{report:?}");
    assert_eq!(fs::read(h.join("scratch/.ssh/id_ed25519")).unwrap(), b"key");
}

/// Hard links: deleting one name must not remove the other name's data, and the totals must match
/// an independent fresh scan afterwards (WP07 oracle).
#[test]
fn deleting_one_hard_link_name_keeps_data_and_totals_match_a_fresh_scan() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("scratch")).unwrap();
    fs::create_dir(h.join("keep")).unwrap();
    fs::write(h.join("keep/data.bin"), vec![7u8; 8192]).unwrap();
    fs::hard_link(h.join("keep/data.bin"), h.join("scratch/alias.bin")).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"scratch", 4096, h).unwrap();
    let id = id_of(&index, b"scratch");
    let plan = index.prepare_delete(&[id], h).unwrap();
    index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(fs::read(h.join("keep/data.bin")).unwrap().len(), 8192);

    let after_delete = index.subtree(b"").unwrap().unwrap();
    let fresh_state = tempfile::tempdir().unwrap();
    fs::set_permissions(fresh_state.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let mut fresh = Index::open(fresh_state.path()).unwrap();
    scan(&mut fresh, h);
    let fresh_totals = fresh.subtree(b"").unwrap().unwrap();
    assert_eq!(after_delete.allocated, fresh_totals.allocated);
    assert_eq!(after_delete.apparent, fresh_totals.apparent);
    assert_eq!(after_delete.files, fresh_totals.files);
}

/// A hard link whose other name survives outside the deleted folder keeps its bytes on disk. The
/// estimate must not count them, and the totals must still match a fresh scan. "aaa" sorts before
/// "keep", so the removed name is the first path the linked file is attributed to.
#[test]
fn surviving_hard_link_is_not_estimated_as_freed_and_totals_match_a_fresh_scan() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("aaa")).unwrap();
    fs::create_dir(h.join("keep")).unwrap();
    fs::write(h.join("keep/data.bin"), vec![7u8; 8192]).unwrap();
    fs::hard_link(h.join("keep/data.bin"), h.join("aaa/alias.bin")).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"aaa", 8192, h).unwrap();
    let plan = index.prepare_delete(&[id_of(&index, b"aaa")], h).unwrap();
    assert!(
        plan.estimated < 8192,
        "estimate counts bytes that survive: {}",
        plan.estimated
    );
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(report.deleted, vec![b"aaa".to_vec()], "{report:?}");
    assert!(report.estimated_bytes < 8192, "{report:?}");
    assert!(report.needs_reconcile, "{report:?}");
    assert_eq!(fs::read(h.join("keep/data.bin")).unwrap().len(), 8192);

    let after = index.subtree(b"").unwrap().unwrap();
    let fresh_state = tempfile::tempdir().unwrap();
    fs::set_permissions(fresh_state.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let mut fresh = Index::open(fresh_state.path()).unwrap();
    scan(&mut fresh, h);
    let expected = fresh.subtree(b"").unwrap().unwrap();
    assert_eq!(after.allocated, expected.allocated);
    assert_eq!(after.apparent, expected.apparent);
    assert_eq!(after.files, expected.files);
    assert_eq!(after.dirs, expected.dirs);
}

/// When every name of a hard-linked file is inside the removed folder, its bytes really are freed:
/// they are counted once, nothing is flagged, and the totals match a fresh scan.
#[test]
fn hard_link_wholly_inside_the_removed_folder_is_freed_once() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("scratch")).unwrap();
    fs::write(h.join("scratch/one.bin"), vec![7u8; 8192]).unwrap();
    fs::hard_link(h.join("scratch/one.bin"), h.join("scratch/two.bin")).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"scratch", 8192, h).unwrap();
    let plan = index
        .prepare_delete(&[id_of(&index, b"scratch")], h)
        .unwrap();
    assert!(plan.estimated >= 8192, "{}", plan.estimated);
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(report.deleted, vec![b"scratch".to_vec()], "{report:?}");
    assert!(report.estimated_bytes >= 8192, "{report:?}");
    assert!(!report.needs_reconcile, "{report:?}");

    let after = index.subtree(b"").unwrap().unwrap();
    let fresh_state = tempfile::tempdir().unwrap();
    fs::set_permissions(fresh_state.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let mut fresh = Index::open(fresh_state.path()).unwrap();
    scan(&mut fresh, h);
    let expected = fresh.subtree(b"").unwrap().unwrap();
    assert_eq!(after.allocated, expected.allocated);
    assert_eq!(after.apparent, expected.apparent);
    assert_eq!(after.files, expected.files);
    assert_eq!(after.dirs, expected.dirs);
}

/// Without a recorded creation time, a saved item cannot be told apart from a replacement that
/// reused its inode number, so deletion refuses it instead of comparing identity alone.
#[test]
fn item_without_a_recorded_creation_time_is_never_deleted() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("scratch")).unwrap();
    fs::write(h.join("scratch/a.bin"), b"data").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"scratch", 4096, h).unwrap();
    // A row saved without a creation time: older rows, or a filesystem that cannot report one.
    rusqlite::Connection::open(state.path().join("index.sqlite"))
        .unwrap()
        .execute("UPDATE marked SET birth=NULL", [])
        .unwrap();
    let plan = index
        .prepare_delete(&[id_of(&index, b"scratch")], h)
        .unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert!(report.deleted.is_empty(), "{report:?}");
    assert!(report.skipped[0].1.contains("creation time"), "{report:?}");
    assert_eq!(fs::read(h.join("scratch/a.bin")).unwrap(), b"data");
}

#[test]
fn delete_waits_out_housekeeping_but_a_running_scan_still_stops_it() {
    use omg_core::index::{LOCK_WAIT, lock_wait};
    let (home, state) = setup();
    let h = home.path();
    fs::write(h.join("big.iso"), vec![2u8; 200_000]).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    assert_eq!(index.mark(b"big.iso", 200_000, h).unwrap(), Gate::Allowed);

    // The scan lock is held for good (a scan is running): after the wait the delete is refused, says
    // why, and the file is untouched.
    // A Git child forked by a parallel test can hold an inherited lock descriptor until it execs.
    let scanning = lock_wait(state.path(), "scan.lock", LOCK_WAIT).unwrap();
    let plan = index
        .prepare_delete(&[id_of(&index, b"big.iso")], h)
        .unwrap();
    let started = std::time::Instant::now();
    let error = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap_err();
    assert!(
        error.to_string().contains("a scan is running"),
        "unexpected error: {error}"
    );
    assert!(started.elapsed() >= LOCK_WAIT, "it waited before giving up");
    assert_eq!(fs::read(h.join("big.iso")).unwrap().len(), 200_000);
    drop(scanning);

    // The lock is only held for a moment (housekeeping between two slices): the delete goes through.
    // A child process spawned by a parallel test briefly shares every open file, so the lock just
    // dropped can still look held for an instant.
    let busy = lock_wait(state.path(), "scan.lock", LOCK_WAIT).unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(busy);
    });
    let plan = index
        .prepare_delete(&[id_of(&index, b"big.iso")], h)
        .unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    release.join().unwrap();
    assert_eq!(report.deleted, vec![b"big.iso".to_vec()]);
    assert!(!h.join("big.iso").exists());
}

/// A uv-like cache with a protected name inside (`.aws` is protected everywhere).
fn cache_with_credentials_folder(h: &Path) {
    let root = h.join(".cache/uv");
    fs::create_dir_all(root.join("archive-v0/aaa/lib")).unwrap();
    fs::write(root.join("archive-v0/aaa/lib/mod.py"), vec![1u8; 20_000]).unwrap();
    fs::create_dir_all(root.join("archive-v0/bbb/pkg/.aws")).unwrap();
    fs::write(
        root.join("archive-v0/bbb/pkg/.aws/auth.py"),
        b"library code",
    )
    .unwrap();
    fs::write(
        root.join("archive-v0/bbb/pkg/__init__.py"),
        vec![2u8; 20_000],
    )
    .unwrap();
    fs::create_dir_all(root.join("archive-v0/ccc")).unwrap();
    fs::write(root.join("archive-v0/ccc/data"), vec![3u8; 20_000]).unwrap();
    fs::create_dir_all(root.join("simple")).unwrap();
    fs::write(root.join("simple/index"), vec![4u8; 20_000]).unwrap();
}

#[test]
fn a_cache_with_protected_names_inside_can_be_deleted_around_them() {
    let (home, state) = setup();
    let h = home.path();
    cache_with_credentials_folder(h);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert!(!suggested(&index).contains(&b".cache/uv".to_vec()));
    index.mark(b".cache/uv", 1, h).unwrap();
    let id = id_of(&index, b".cache/uv");

    // Whole: refused when planned, with the reason and the alternative, not after confirming.
    let whole = index.prepare_delete(&[id], h).unwrap();
    assert!(whole.items.is_empty());
    assert_eq!(whole.keepable, vec![id]);
    assert!(
        whole.denied[0].1.contains("1 protected item"),
        "{}",
        whole.denied[0].1
    );
    assert!(h.join(".cache/uv").exists());

    // Around the protected folder: ordinary pieces, never the protected folder or what leads to it.
    let plan = index.prepare_delete_keeping_protected(&[id], h).unwrap();
    let pieces: Vec<String> = plan
        .items
        .iter()
        .map(|i| String::from_utf8(i.path.clone()).unwrap())
        .collect();
    for expected in [
        ".cache/uv/archive-v0/aaa",
        ".cache/uv/archive-v0/ccc",
        ".cache/uv/simple",
        ".cache/uv/archive-v0/bbb/pkg/__init__.py",
    ] {
        assert!(
            pieces.iter().any(|p| p == expected),
            "{expected}: {pieces:?}"
        );
    }
    assert!(
        !pieces
            .iter()
            .any(|p| p.contains(".aws") || p.ends_with("bbb") || p.ends_with("/pkg")),
        "{pieces:?}"
    );
    assert!(plan.items.iter().all(|i| i.id < 0 && i.birth.is_some()));
    assert!(plan.keepable.is_empty());
    assert!(
        plan.denied
            .iter()
            .any(|(p, why)| p.ends_with(b"bbb/pkg/.aws") && why.starts_with("kept"))
    );

    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert_eq!(
        report.deleted.len(),
        plan.items.len(),
        "{:?}",
        report.skipped
    );
    let root = h.join(".cache/uv");
    assert!(!root.join("archive-v0/aaa").exists());
    assert!(!root.join("archive-v0/ccc").exists());
    assert!(!root.join("simple").exists());
    assert!(!root.join("archive-v0/bbb/pkg/__init__.py").exists());
    assert_eq!(
        fs::read(root.join("archive-v0/bbb/pkg/.aws/auth.py")).unwrap(),
        b"library code",
        "the protected folder is untouched"
    );
    // The index follows without a rescan, and the saved folder is still listed: it still exists.
    assert!(index.entry(b".cache/uv/archive-v0/aaa").unwrap().is_none());
    assert!(
        index
            .entry(b".cache/uv/archive-v0/bbb/pkg/.aws")
            .unwrap()
            .is_some()
    );
    assert!(index.marked().unwrap().iter().any(|m| m.id == id));
    assert!(
        index
            .history()
            .unwrap()
            .iter()
            .any(|h| h.kind == "delete" && h.outcome == "partial")
    );
}

#[test]
fn deleting_around_protected_items_keeps_the_rest_of_the_selection_and_logs_one_line_per_folder() {
    let (home, state) = setup();
    let h = home.path();
    cache_with_credentials_folder(h);
    fs::create_dir_all(h.join("Downloads")).unwrap();
    fs::write(h.join("Downloads/old.zip"), vec![5u8; 20_000]).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b".cache/uv", 1, h).unwrap();
    index.mark(b"Downloads/old.zip", 1, h).unwrap();
    let cache = id_of(&index, b".cache/uv");
    let file = id_of(&index, b"Downloads/old.zip");
    let listed = index
        .marked()
        .unwrap()
        .into_iter()
        .find(|m| m.id == cache)
        .unwrap()
        .allocated;

    let whole = index.prepare_delete(&[cache, file], h).unwrap();
    assert_eq!(whole.keepable, vec![cache]);
    assert_eq!(whole.requested, vec![cache, file]);
    index.discard_plan(&whole.fingerprint);

    // The plan around protected items still deletes the item that had none inside.
    let plan = index
        .prepare_delete_keeping_protected(&whole.requested, h)
        .unwrap();
    assert!(plan.items.iter().any(|i| i.id == file));
    assert!(plan.items.iter().any(|i| i.id < 0));
    assert!(
        !plan
            .denied
            .iter()
            .any(|(_, why)| why.contains("cannot be deleted whole")),
        "{:?}",
        plan.denied
    );
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert_eq!(
        report.deleted.len(),
        plan.items.len(),
        "{:?}",
        report.skipped
    );
    assert!(!h.join("Downloads/old.zip").exists());
    assert!(!h.join(".cache/uv/simple").exists());
    assert!(h.join(".cache/uv/archive-v0/bbb/pkg/.aws/auth.py").exists());

    // One line for the folder (not one per piece) and one for the file.
    let log = index.deleted_log().unwrap();
    let paths: Vec<Vec<u8>> = log.iter().map(|r| r.path.clone()).collect();
    assert_eq!(log.len(), 2, "{paths:?}");
    let folder = log
        .iter()
        .find(|r| r.path.ends_with(b"/.cache/uv"))
        .expect("the folder is logged by its own path");
    assert!(folder.bytes >= 60_000, "{}", folder.bytes);
    assert!(log.iter().any(|r| r.path.ends_with(b"/Downloads/old.zip")));

    // The folder stays in OMG Trash with what is left in it, the file leaves it.
    let marked = index.marked().unwrap();
    let left = marked.iter().find(|m| m.id == cache).unwrap().allocated;
    assert!(left != listed && left < folder.bytes, "{left}, {listed}");
    assert!(!marked.iter().any(|m| m.id == file));

    // The log is a text record: lines can be removed, one or all.
    index.forget_deleted(Some(&[folder.id])).unwrap();
    assert_eq!(index.deleted_log().unwrap().len(), 1);
    index.forget_deleted(None).unwrap();
    assert!(index.deleted_log().unwrap().is_empty());
}

#[test]
fn credentials_folders_in_package_and_build_output_are_not_protected() {
    let (home, state) = setup();
    let h = home.path();
    let out =
        h.join("app/target/release/build/webrtc-sys-1a2b/out/include/grpc/test/core/credentials");
    fs::create_dir_all(&out).unwrap();
    fs::write(out.join("fake.h"), vec![1u8; 20_000]).unwrap();
    fs::write(h.join("app/Cargo.toml"), b"[package]\nname=\"app\"\n").unwrap();
    let uv = h.join(".cache/uv/archive-v0/aaa/google/auth/credentials");
    fs::create_dir_all(&uv).unwrap();
    fs::write(uv.join("__init__.py"), b"library code").unwrap();
    // The same name elsewhere, and other protected names inside build output, stay protected.
    fs::create_dir_all(h.join("app/target/release/build/x-1/out/.ssh")).unwrap();
    fs::write(h.join("app/target/release/build/x-1/out/.ssh/id"), b"k").unwrap();
    fs::create_dir_all(h.join("app/target/debug/credentials")).unwrap();
    fs::write(h.join("app/target/debug/credentials/token"), b"secret").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);

    index.mark(b".cache/uv", 1, h).unwrap();
    let id = id_of(&index, b".cache/uv");
    let plan = index.prepare_delete(&[id], h).unwrap();
    assert_eq!(plan.items.len(), 1, "{:?}", plan.denied);
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert_eq!(report.deleted.len(), 1, "{:?}", report.skipped);
    assert!(!h.join(".cache/uv").exists());

    index
        .mark(b"app/target/release/build/webrtc-sys-1a2b", 1, h)
        .unwrap();
    let id = id_of(&index, b"app/target/release/build/webrtc-sys-1a2b");
    let plan = index.prepare_delete(&[id], h).unwrap();
    assert_eq!(plan.items.len(), 1, "{:?}", plan.denied);
    index.discard_plan(&plan.fingerprint);

    for protected in ["app/target/release/build/x-1", "app/target/debug"] {
        index.mark(protected.as_bytes(), 1, h).unwrap();
        let id = id_of(&index, protected.as_bytes());
        let plan = index.prepare_delete(&[id], h).unwrap();
        assert!(plan.items.is_empty(), "{protected}");
        index.discard_plan(&plan.fingerprint);
    }
}

#[test]
fn only_cache_folders_can_be_deleted_around_protected_items() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir_all(h.join("Documents/project/credentials")).unwrap();
    fs::write(h.join("Documents/project/credentials/token"), b"secret").unwrap();
    fs::write(h.join("Documents/project/notes.txt"), b"mine").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"Documents/project", 1, h).unwrap();
    let id = id_of(&index, b"Documents/project");
    // An ordinary folder is refused when planned (it would be skipped when deleted), with no
    // alternative offered.
    let whole = index.prepare_delete(&[id], h).unwrap();
    assert!(whole.items.is_empty() && whole.keepable.is_empty());
    assert!(whole.denied[0].1.contains("sensitive item"));
    let plan = index.prepare_delete_keeping_protected(&[id], h).unwrap();
    assert!(plan.items.is_empty());
    assert!(plan.denied[0].1.contains("sensitive item"));
    assert!(h.join("Documents/project/notes.txt").exists());
    assert!(h.join("Documents/project/credentials/token").exists());
}

#[test]
fn a_protected_item_that_appears_after_review_still_stops_its_piece() {
    let (home, state) = setup();
    let h = home.path();
    cache_with_credentials_folder(h);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b".cache/uv", 1, h).unwrap();
    let id = id_of(&index, b".cache/uv");
    let plan = index.prepare_delete_keeping_protected(&[id], h).unwrap();
    // After the review, a protected folder shows up inside one of the pieces.
    let late = h.join(".cache/uv/archive-v0/ccc/.ssh");
    fs::create_dir_all(&late).unwrap();
    fs::write(late.join("id"), b"private key").unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert!(late.join("id").exists(), "nothing protected is removed");
    assert!(h.join(".cache/uv/archive-v0/ccc/data").exists());
    assert!(
        report
            .skipped
            .iter()
            .any(|(p, why)| p == b".cache/uv/archive-v0/ccc" && why.contains("sensitive item"))
    );
    // The other pieces were not affected by it.
    assert!(!h.join(".cache/uv/archive-v0/aaa").exists());
    assert!(!h.join(".cache/uv/simple").exists());
}

#[test]
fn a_cache_without_protected_items_is_still_one_whole_item() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir_all(h.join(".cache/uv/archive-v0/aaa")).unwrap();
    fs::write(h.join(".cache/uv/archive-v0/aaa/data"), vec![1u8; 20_000]).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b".cache/uv", 1, h).unwrap();
    let id = id_of(&index, b".cache/uv");
    let plan = index.prepare_delete(&[id], h).unwrap();
    assert_eq!(plan.items.len(), 1);
    assert!(plan.keepable.is_empty() && plan.denied.is_empty());
    // Asking to keep protected items when there are none is the same single item.
    let around = index.prepare_delete_keeping_protected(&[id], h).unwrap();
    assert_eq!(around.items.len(), 1);
    assert_eq!(around.items[0].id, id);
}

#[cfg(target_os = "macos")]
fn set_flags(path: &Path, flags: &str) {
    let done = std::process::Command::new("chflags")
        .arg(flags)
        .arg(path)
        .status()
        .unwrap();
    assert!(done.success());
}

#[cfg(target_os = "macos")]
#[test]
fn a_locked_item_stops_the_whole_folder_before_anything_is_removed() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("stuff")).unwrap();
    fs::write(h.join("stuff/first.txt"), b"keep").unwrap();
    fs::write(h.join("stuff/locked.txt"), b"keep").unwrap();
    fs::write(h.join("alone.txt"), b"keep").unwrap();
    set_flags(&h.join("stuff/locked.txt"), "uchg");
    set_flags(&h.join("alone.txt"), "uchg");
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"stuff", 7, h).unwrap();
    // A locked item itself is refused before any question; one inside a folder stops it at delete.
    let refused = index.mark(b"alone.txt", 7, h).unwrap_err().to_string();
    assert!(refused.contains("locked"), "{refused}");
    let plan = index.prepare_delete(&[id_of(&index, b"stuff")], h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    set_flags(&h.join("stuff/locked.txt"), "nouchg");
    set_flags(&h.join("alone.txt"), "nouchg");
    assert!(report.deleted.is_empty(), "{report:?}");
    assert_eq!(report.removed_entries, 0, "{report:?}");
    assert_eq!(report.skipped.len(), 1, "{report:?}");
    assert!(report.skipped.iter().all(|(_, why)| why.contains("locked")));
    assert!(h.join("stuff/first.txt").exists());
    assert!(h.join("stuff/locked.txt").exists());
    assert!(h.join("alone.txt").exists());
}

#[cfg(target_os = "macos")]
#[test]
fn macos_standard_folders_and_app_bundles_are_refused_and_icloud_folders_warn() {
    let (home, state) = setup();
    let h = home.path();
    for folder in [
        "Desktop",
        "Documents",
        "Library/Caches/tool",
        "Library/Preferences",
        "Library/Application Support/Tool",
        "Tools/Thing.app/Contents",
        "projects",
    ] {
        fs::create_dir_all(h.join(folder)).unwrap();
    }
    for file in [
        "Desktop/notes.txt",
        "Documents/report.txt",
        "Tools/Thing.app/Contents/Info.plist",
        "projects/notes.txt",
    ] {
        fs::write(h.join(file), b"x").unwrap();
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let entries = index.entries(1000, 0).unwrap();
    let gate_of = |path: &[u8]| {
        let entry = entries.iter().find(|e| e.path == path).unwrap();
        omg_core::cleanup::gate(h, h, entry)
    };
    for path in [
        b"Desktop".as_slice(),
        b"Documents",
        b"Library",
        b"Library/Caches",
        b"Library/Preferences",
        b"Library/Application Support",
        b"Tools/Thing.app",
        b"Tools/Thing.app/Contents/Info.plist",
    ] {
        assert!(
            matches!(gate_of(path), Gate::Denied(_)),
            "{}",
            String::from_utf8_lossy(path)
        );
    }
    for path in [b"Desktop/notes.txt".as_slice(), b"Documents/report.txt"] {
        let Gate::Warn(text) = gate_of(path) else {
            panic!("{}", String::from_utf8_lossy(path));
        };
        assert!(text.contains("iCloud"), "{text}");
    }
    assert!(matches!(gate_of(b"projects/notes.txt"), Gate::Allowed));
    assert!(matches!(gate_of(b"Library/Caches/tool"), Gate::Allowed));
}

#[cfg(target_os = "linux")]
#[test]
fn standard_home_folders_are_refused_but_what_is_inside_is_judged() {
    let (home, state) = setup();
    let h = home.path();
    for folder in [
        ".config/Code/User",
        ".local/share/app",
        ".cache/tool",
        "Documents",
        "projects",
    ] {
        fs::create_dir_all(h.join(folder)).unwrap();
    }
    for file in [
        ".config/Code/User/settings.json",
        ".cache/tool/blob",
        "Documents/report.txt",
        "projects/notes.txt",
    ] {
        fs::write(h.join(file), b"x").unwrap();
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let entries = index.entries(1000, 0).unwrap();
    let gate_of = |path: &[u8]| {
        let entry = entries.iter().find(|e| e.path == path).unwrap();
        omg_core::cleanup::gate(h, h, entry)
    };
    for path in [
        b".config".as_slice(),
        b".local",
        b".local/share",
        b".cache",
        b"Documents",
    ] {
        let Gate::Denied(reason) = gate_of(path) else {
            panic!("{} must be refused", String::from_utf8_lossy(path));
        };
        assert!(reason.contains("standard home folder"), "{reason}");
    }
    for path in [
        b".config/Code".as_slice(),
        b".local/share/app",
        b".cache/tool",
        b"Documents/report.txt",
        b"projects/notes.txt",
    ] {
        assert!(
            !matches!(gate_of(path), Gate::Denied(_)),
            "{}",
            String::from_utf8_lossy(path)
        );
    }
}

fn write_bytes(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
}

/// Findings that passed the top-level policy check.
fn unprotected(index: &Index, h: &Path) -> Vec<Vec<u8>> {
    let mut all: Vec<Vec<u8>> = index
        .findings_in(1000, 0, false, h)
        .unwrap()
        .into_iter()
        .filter(|f| f.effective_tier != "protected")
        .map(|f| f.entry.path)
        .collect();
    all.sort();
    all
}

fn sorted_suggested(index: &Index) -> Vec<Vec<u8>> {
    let mut got = suggested(index);
    got.sort();
    got
}

fn suggested(index: &Index) -> Vec<Vec<u8>> {
    index
        .marked()
        .unwrap()
        .into_iter()
        .map(|m| m.path)
        .collect()
}

#[test]
fn big_project_output_is_suggested_with_proof_of_its_owner_and_a_size_floor_and_500_mb_even_in_use()
{
    let (home, state) = setup();
    let h = home.path();
    write_bytes(&h.join("rusty/Cargo.toml"), 10);
    write_bytes(&h.join("rusty/target/debug/app"), 60 << 20);
    // Inside build output, names that would stop an ordinary folder do not stop this one.
    write_bytes(&h.join("rusty/target/debug/incremental/cache.sqlite"), 10);
    write_bytes(&h.join("small/Cargo.toml"), 10);
    write_bytes(&h.join("small/target/debug/app"), 1 << 20);
    write_bytes(&h.join("photos/target/holiday.jpg"), 60 << 20);
    age(&h.join("rusty"), days_ago(10));
    // Worked on today: its output is listed, with when, but not suggested.
    write_bytes(&h.join("busy/Cargo.toml"), 10);
    write_bytes(&h.join("busy/target/debug/app"), 60 << 20);
    // Unless it is 500 MB or more.
    write_bytes(&h.join("huge/package.json"), 10);
    for part in 0..8 {
        write_bytes(
            &h.join(format!("huge/node_modules/pkg/{part}.bin")),
            64 << 20,
        );
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut listed = suggested(&index);
    listed.sort();
    assert_eq!(
        listed,
        vec![b"huge/node_modules".to_vec(), b"rusty/target".to_vec()]
    );
    let busy = index
        .findings_in(1000, 0, false, h)
        .unwrap()
        .into_iter()
        .find(|f| f.entry.path == b"busy/target")
        .unwrap();
    let activity = busy.activity.unwrap();
    assert!(activity.source.is_some() && activity.build.is_some() && activity.git.is_none());
    assert!(
        busy.reason.contains("project last worked on 0 days ago"),
        "{}",
        busy.reason
    );

    let id = id_of(&index, b"rusty/target");
    let plan = index.prepare_delete(&[id], h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(report.deleted.len(), 1, "{report:?}");
    assert!(!h.join("rusty/target").exists());
    assert!(h.join("rusty/Cargo.toml").exists());
    assert!(h.join("photos/target/holiday.jpg").exists());
}

#[test]
fn container_disks_are_shown_never_suggested_and_cannot_be_deleted() {
    let (home, state) = setup();
    let h = home.path();
    write_bytes(&h.join(".colima/_lima/_disks/colima/datadisk"), 120 << 20);
    write_bytes(&h.join(".colima/default/colima.yaml"), 10);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(sorted_suggested(&index), unprotected(&index, h));
    let findings = index.findings_in(100, 0, false, h).unwrap();
    let vm: Vec<_> = findings
        .iter()
        .filter(|f| f.rule.discovery == "colima_vm")
        .collect();
    let [vm] = vm.as_slice() else {
        panic!("{findings:?}");
    };
    assert_eq!(vm.effective_tier, "protected");
    assert!(vm.rule.explanation.contains("Clean unused Docker data"));
    assert!(
        findings.iter().all(|f| f.rule.discovery != "large_file"),
        "the disk is explained by the folder's finding"
    );
    for path in [
        b".colima".as_slice(),
        b".colima/_lima/_disks/colima/datadisk",
    ] {
        assert!(index.mark(path, 1, h).is_err());
    }
    assert!(h.join(".colima/_lima/_disks/colima/datadisk").exists());
}

#[test]
fn old_tool_versions_are_suggested_but_never_the_newest_or_the_one_in_use() {
    let (home, state) = setup();
    let h = home.path();
    let versions = h.join(".local/share/claude/versions");
    for version in ["1.2.3", "1.2.4", "1.2.10", "1.10.0", "notes"] {
        write_bytes(&versions.join(version), 100);
    }
    fs::create_dir_all(h.join(".local/bin")).unwrap();
    symlink(versions.join("1.2.3"), h.join(".local/bin/claude")).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut listed = suggested(&index);
    listed.sort();
    assert_eq!(
        listed,
        vec![
            b".local/share/claude/versions/1.2.10".to_vec(),
            b".local/share/claude/versions/1.2.4".to_vec(),
        ],
        "numbers compare as numbers, so 1.10.0 is the newest"
    );
}

#[test]
fn when_the_newest_tool_version_is_the_one_in_use_only_it_is_kept() {
    let (home, state) = setup();
    let h = home.path();
    let versions = h.join(".local/share/claude/versions");
    for version in ["2.0.1", "2.0.2", "2.0.3"] {
        write_bytes(&versions.join(version), 100);
    }
    fs::create_dir_all(h.join(".local/bin")).unwrap();
    symlink(versions.join("2.0.3"), h.join(".local/bin/claude")).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut listed = suggested(&index);
    listed.sort();
    assert_eq!(
        listed,
        vec![
            b".local/share/claude/versions/2.0.1".to_vec(),
            b".local/share/claude/versions/2.0.2".to_vec(),
        ]
    );
}

#[test]
fn older_editor_extension_versions_are_suggested_once_the_newest_has_settled() {
    let (home, state) = setup();
    let h = home.path();
    let vscode = h.join(".vscode/extensions");
    let cursor = h.join(".cursor/extensions");
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86_400);
    for name in [
        "acme.tool-1.2.0",
        "acme.tool-1.10.0",
        "acme.native-0.3.1-darwin-arm64",
        "acme.native-0.3.2-darwin-arm64",
        "acme.native-0.3.0-linux-x64",
        "acme.single-2.0.0",
        "acme.fresh-1.0.0",
    ] {
        write_bytes(&vscode.join(name).join("package.json"), 100);
    }
    write_bytes(&cursor.join("Acme.Other-1.0.0/package.json"), 100);
    write_bytes(&cursor.join("acme.other-1.1.0/package.json"), 100);
    write_bytes(&vscode.join("extensions.json"), 100);
    age(&vscode, past);
    age(&cursor, past);
    write_bytes(&vscode.join("acme.fresh-1.1.0/package.json"), 100);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut listed = suggested(&index);
    listed.sort();
    assert_eq!(
        listed,
        vec![
            b".cursor/extensions/Acme.Other-1.0.0".to_vec(),
            b".vscode/extensions/acme.native-0.3.1-darwin-arm64".to_vec(),
            b".vscode/extensions/acme.tool-1.2.0".to_vec(),
        ],
        "versions compare as numbers per platform; a just-installed newest keeps the old one"
    );
    let id = id_of(&index, b".vscode/extensions/acme.tool-1.2.0");
    let plan = index.prepare_delete(&[id], h).unwrap();
    index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert!(!vscode.join("acme.tool-1.2.0").exists());
    assert!(vscode.join("acme.tool-1.10.0").exists());
}

#[test]
fn large_tool_caches_and_models_are_found_and_only_caches_are_suggested() {
    let (home, state) = setup();
    let h = home.path();
    write_bytes(&h.join(".m2/repository/org/lib/1.0/lib.jar"), 100);
    write_bytes(&h.join(".lmstudio/models/org/model/model.gguf"), 100);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let found: Vec<(String, Vec<u8>)> = index
        .findings_in(100, 0, false, h)
        .unwrap()
        .into_iter()
        .map(|f| (f.rule.discovery, f.entry.path))
        .collect();
    assert!(
        found.contains(&("maven_repository".into(), b".m2/repository".to_vec())),
        "{found:?}"
    );
    assert!(
        found.contains(&("lm_studio_models".into(), b".lmstudio/models".to_vec())),
        "{found:?}"
    );
    index.suggest(h).unwrap();
    assert_eq!(
        sorted_suggested(&index),
        vec![b".lmstudio/models".to_vec(), b".m2/repository".to_vec()]
    );
}

#[test]
fn bulk_and_individual_review_agree_on_transcripts_and_project_dependencies() {
    let (home, state) = setup();
    let h = home.path();
    let old = [
        ".claude/projects/demo/old.jsonl",
        ".codex/sessions/2026/01/02/rollout-old.jsonl",
    ];
    let keep = [
        ".claude/projects/demo/memory/notes.jsonl",
        ".codex/sessions/2026/01/02/rollout-recent.jsonl",
        "project/package.json",
        "project/src/index.js",
    ];
    for path in old.into_iter().chain(keep) {
        write_bytes(&h.join(path), 2 << 20);
    }
    age_for(h, &old, 10);
    age_for(h, &keep[..1], 10);
    write_bytes(&h.join("project/node_modules/pkg/.env.local"), 10);
    write_bytes(&h.join("project/node_modules/pkg/index.js"), 2 << 20);
    age(&h.join("project"), days_ago(90));
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    assert_eq!(index.suggest(h).unwrap(), 3);
    let paths = [old[0], old[1], "project/node_modules"];
    let ids = paths.map(|path| id_of(&index, path.as_bytes()));
    for id in ids {
        let single = index.prepare_delete(&[id], h).unwrap();
        assert_eq!(single.items.len(), 1);
        assert_eq!(single.items[0].id, id);
        index.discard_plan(&single.fingerprint);
    }
    let plan = index.prepare_delete(&ids, h).unwrap();
    assert_eq!(plan.items.len(), 3);
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert_eq!(report.deleted.len(), 3, "{:?}", report.skipped);
    assert!(paths.iter().all(|p| !h.join(p).exists()));
    assert!(keep.iter().all(|p| h.join(p).exists()));
}

#[test]
fn only_old_session_transcripts_are_suggested_and_memory_never() {
    let (home, state) = setup();
    let h = home.path();
    let project = h.join(".claude/projects/some-project");
    for file in [
        "old.jsonl",
        "new.jsonl",
        "memory/MEMORY.md",
        "memory/old.jsonl",
        "notes.md",
    ] {
        write_bytes(&project.join(file), 2 << 20);
    }
    write_bytes(&project.join("tiny.jsonl"), 100);
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(10 * 86_400);
    for file in [
        "old.jsonl",
        "memory/MEMORY.md",
        "memory/old.jsonl",
        "notes.md",
        "tiny.jsonl",
    ] {
        fs::File::options()
            .write(true)
            .open(project.join(file))
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(
        suggested(&index),
        vec![b".claude/projects/some-project/old.jsonl".to_vec()]
    );
}

#[cfg(target_os = "macos")]
#[test]
fn big_app_caches_are_suggested_and_apple_ones_are_not() {
    let (home, state) = setup();
    let h = home.path();
    let caches = h.join("Library/Caches");
    write_bytes(&caches.join("SomeBrowser/data.bin"), 60 << 20);
    write_bytes(&caches.join("com.apple.something/data.bin"), 60 << 20);
    write_bytes(&caches.join("GeoServices/data.bin"), 60 << 20);
    write_bytes(&caches.join("TinyApp/data.bin"), 1 << 20);
    write_bytes(&caches.join("Updater/New.app/Contents/x"), 60 << 20);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut listed = suggested(&index);
    listed.sort();
    assert_eq!(
        listed,
        vec![
            b"Library/Caches/SomeBrowser".to_vec(),
            b"Library/Caches/Updater".to_vec(),
        ]
    );
    let id = id_of(&index, b"Library/Caches/Updater");
    let plan = index.prepare_delete(&[id], h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(
        report.deleted.len(),
        1,
        "an update waiting in a cache: {report:?}"
    );
    assert!(caches.join("SomeBrowser/data.bin").exists());
    assert!(caches.join("com.apple.something/data.bin").exists());
}

fn git(directory: &Path, arguments: &[&str]) {
    let done = std::process::Command::new("git")
        .args(["-c", "user.email=t@example.invalid", "-c", "user.name=t"])
        .args(arguments)
        .current_dir(directory)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(done.status.success(), "{arguments:?}: {done:?}");
}

fn days_ago(days: u64) -> std::time::SystemTime {
    std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400)
}

fn age(path: &Path, past: std::time::SystemTime) {
    let metadata = path.symlink_metadata().unwrap();
    if metadata.is_dir() && path.file_name().is_some_and(|n| n == ".git") {
        fs::File::open(path).unwrap().set_modified(past).unwrap();
        return;
    }
    if metadata.is_dir() {
        for item in fs::read_dir(path).unwrap() {
            age(&item.unwrap().path(), past);
        }
    }
    if !metadata.is_symlink() {
        fs::File::open(path).unwrap().set_modified(past).unwrap();
    }
}

/// A real clone of a throwaway repository, its files 60 days old (Git's own index stays newer than
/// the change times that ageing itself causes, as it is after a real checkout).
fn old_clone(home: &Path, source: &Path, name: &str) -> std::path::PathBuf {
    let url = format!("file://{}", source.display());
    git(home, &["clone", "--quiet", &url, name]);
    let clone = home.join(name);
    age(
        &clone,
        std::time::SystemTime::now() - std::time::Duration::from_secs(60 * 86_400),
    );
    refresh(&clone);
    clone
}

/// Let Git record the aged times in its index, as its next status after a real checkout would.
fn refresh(clone: &Path) {
    git(clone, &["status", "--porcelain"]);
    age(&clone.join(".git"), days_ago(60));
}

fn clone_source() -> tempfile::TempDir {
    let source = tempfile::tempdir().unwrap();
    git(source.path(), &["init", "--quiet", "-b", "main"]);
    write_bytes(&source.path().join("src/main.rs"), 2000);
    git(source.path(), &["add", "."]);
    git(source.path(), &["commit", "--quiet", "-m", "one"]);
    source
}

#[test]
fn only_a_clone_with_nothing_local_to_lose_is_suggested_and_it_deletes_whole() {
    let (home, state) = setup();
    let h = home.path();
    let source = clone_source();
    // A day apart from `old_clone`'s time, so Git sees the new times without comparing nanoseconds.
    let old = days_ago(61);

    old_clone(h, source.path(), "untouched");
    write_bytes(&h.join("untouched/node_modules/pkg/index.js"), 100);
    age(&h.join("untouched"), old);
    refresh(&h.join("untouched"));

    // Every near miss below is a real Git state, and each must stay out of the list.
    let committed = old_clone(h, source.path(), "committed");
    write_bytes(&committed.join("new.txt"), 10);
    git(&committed, &["add", "."]);
    git(&committed, &["commit", "--quiet", "-m", "local"]);
    age(&committed, old);

    let staged = old_clone(h, source.path(), "staged");
    write_bytes(&staged.join("new.txt"), 10);
    git(&staged, &["add", "."]);
    age(&staged, old);

    let branch = old_clone(h, source.path(), "branch");
    git(&branch, &["branch", "local-only"]);
    age(&branch, old);

    let tagged = old_clone(h, source.path(), "tagged");
    git(&tagged, &["tag", "local-tag"]);
    age(&tagged, old);

    let orphan = old_clone(h, source.path(), "orphan");
    git(&orphan, &["remote", "remove", "origin"]);
    age(&orphan, old);

    git(
        h,
        &[
            "clone",
            "--quiet",
            &format!("file://{}", source.path().display()),
            "recent",
        ],
    );

    fs::create_dir_all(h.join("plain/.git")).unwrap();
    write_bytes(&h.join("plain/notes.md"), 10);
    age(&h.join("plain"), old);

    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(suggested(&index), vec![b"untouched".to_vec()]);

    let finding = index
        .findings_in(100, 0, false, h)
        .unwrap()
        .into_iter()
        .find(|f| f.rule.discovery == "unused_clone")
        .unwrap();
    assert_eq!(finding.effective_tier, "review");
    assert!(
        finding.reason.contains("uncommitted or unpushed"),
        "{}",
        finding.reason
    );

    let plan = index
        .prepare_delete(&[id_of(&index, b"untouched")], h)
        .unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(report.deleted.len(), 1, "{report:?}");
    assert!(!h.join("untouched").exists());
    for kept in [
        "committed",
        "staged",
        "branch",
        "tagged",
        "orphan",
        "recent",
        "plain",
    ] {
        assert!(h.join(kept).exists(), "{kept}");
    }
}

#[test]
fn an_old_clone_with_only_its_env_and_key_files_untracked_is_still_suggested() {
    let (home, state) = setup();
    let h = home.path();
    let source = clone_source();
    let clone = old_clone(h, source.path(), "app");
    write_bytes(&clone.join(".env.local"), 10);
    write_bytes(&clone.join("config/credentials.json"), 10);
    let other = old_clone(h, source.path(), "work");
    write_bytes(&other.join(".env.local"), 10);
    write_bytes(&other.join("draft.md"), 10);
    for repository in [&clone, &other] {
        age(repository, days_ago(61));
        refresh(repository);
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(suggested(&index), vec![b"app".to_vec()]);
    let plan = index.prepare_delete(&[id_of(&index, b"app")], h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(report.deleted.len(), 1, "{report:?}");
    assert!(!h.join("app").exists() && h.join("work/draft.md").exists());
}

#[test]
fn a_file_changed_after_the_checkout_keeps_a_clone_out_even_with_an_old_modified_time() {
    let (home, state) = setup();
    let h = home.path();
    let source = clone_source();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60 * 86_400);
    let clone = old_clone(h, source.path(), "edited");
    std::thread::sleep(std::time::Duration::from_millis(2300));
    // As after `cp -p` or `mv`: a new file that claims to be old. Only its change time gives it away.
    write_bytes(&clone.join("notes.backup"), 10);
    age(&clone.join("notes.backup"), old);
    fs::File::open(&clone).unwrap().set_modified(old).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert!(suggested(&index).is_empty(), "{:?}", suggested(&index));
}

#[test]
fn local_changes_older_than_the_last_index_write_keep_a_clone_out() {
    let (home, state) = setup();
    let h = home.path();
    let source = clone_source();
    let old = days_ago(60);
    let url = format!("file://{}", source.path().display());
    let mut clones = Vec::new();
    for name in ["modified", "untracked", "removed"] {
        git(h, &["clone", "--quiet", &url, name]);
        clones.push(h.join(name));
    }
    write_bytes(&clones[0].join("src/main.rs"), 3000);
    write_bytes(&clones[1].join("notes.txt"), 10);
    fs::remove_file(clones[2].join("src/main.rs")).unwrap();
    write_bytes(&source.path().join("src/lib.rs"), 500);
    git(source.path(), &["add", "."]);
    git(source.path(), &["commit", "--quiet", "-m", "two"]);
    // Pulling rewrites the index after the edits and packing leaves no loose objects, so only the
    // index entries still show that the working tree differs from the checkout.
    for clone in &clones {
        git(clone, &["pull", "--quiet", "--ff-only"]);
        git(clone, &["gc", "--quiet"]);
        age(clone, old);
        refresh(clone);
    }
    old_clone(h, source.path(), "pristine");
    let compact = old_clone(h, source.path(), "version4");
    git(&compact, &["update-index", "--index-version", "4"]);
    refresh(&compact);
    let skipped = old_clone(h, source.path(), "skipped");
    git(
        &skipped,
        &["update-index", "--skip-worktree", "src/main.rs"],
    );
    refresh(&skipped);
    // An edit of the same size, moments after Git last wrote its index and with the modification
    // time put back within the same second, differs from the index only in nanoseconds.
    let retimed = old_clone(h, source.path(), "retimed");
    let file = retimed.join("src/main.rs");
    let before = fs::metadata(&file).unwrap();
    fs::write(&file, vec![b'x'; before.len() as usize]).unwrap();
    let since = before
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let shifted = std::time::Duration::new(
        since.as_secs(),
        (since.subsec_nanos() + 500_000_000) % 1_000_000_000,
    );
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + shifted)
        .unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(
        suggested(&index),
        vec![b"pristine".to_vec(), b"version4".to_vec()]
    );
}

#[test]
fn a_scripted_clean_leaves_a_whole_repository_for_review_even_when_it_is_the_only_match() {
    let (home, state) = setup();
    let h = home.path();
    let source = clone_source();
    old_clone(h, source.path(), "clone");
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let selection = index
        .select_for_clean(h, &["unused_clones".to_string()], None)
        .unwrap();
    assert_eq!(selection.items.len(), 1);
    let (plan, report) = index
        .clean_selection(h, &selection, &selection.fingerprint)
        .unwrap();
    assert!(report.deleted.is_empty(), "{report:?}");
    assert_eq!(plan.denied.len(), 1, "{:?}", plan.denied);
    assert!(h.join("clone/src/main.rs").exists());
}

#[test]
fn delete_everything_takes_projects_and_transcripts_together() {
    let (home, state) = setup();
    let h = home.path();
    let source = clone_source();
    old_clone(h, source.path(), "clone");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60 * 86_400);
    for file in [".claude/projects/p/a.jsonl", ".claude/projects/p/b.jsonl"] {
        write_bytes(&h.join(file), 2 << 20);
        fs::File::options()
            .write(true)
            .open(h.join(file))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    write_bytes(&h.join("rusty/Cargo.toml"), 10);
    write_bytes(&h.join("rusty/target/debug/app"), 60 << 20);
    age(&h.join("rusty"), days_ago(10));
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let ids: Vec<i64> = index.marked().unwrap().iter().map(|m| m.id).collect();
    assert_eq!(ids.len(), 4, "{:?}", suggested(&index));

    // "Delete everything listed" takes the repository too, after the interface's confirmation.
    let plan = index.prepare_delete(&ids, h).unwrap();
    let mut planned: Vec<_> = plan.items.iter().map(|i| i.path.clone()).collect();
    planned.sort();
    assert_eq!(
        planned,
        vec![
            b".claude/projects/p/a.jsonl".to_vec(),
            b".claude/projects/p/b.jsonl".to_vec(),
            b"clone".to_vec(),
            b"rusty/target".to_vec()
        ]
    );
    assert!(plan.denied.is_empty(), "{:?}", plan.denied);
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(report.deleted.len(), 4, "{report:?}");
    assert!(!h.join("clone").exists());
    assert!(!h.join(".claude/projects/p/a.jsonl").exists());
    assert!(!h.join("rusty/target").exists());
}

#[test]
fn pi_and_codex_transcripts_are_found_only_where_the_tools_write_them() {
    let (home, state) = setup();
    let h = home.path();
    let files = [
        ".pi/agent/sessions/--Users-me-app--/2026-01-01_x.jsonl",
        ".pi/agent/sessions/--Users-me-app--/deeper/y.jsonl",
        ".pi/agent/sessions/loose.jsonl",
        ".codex/sessions/2026/01/02/rollout-2026-01-02-abc.jsonl",
        ".codex/sessions/2026/01/02/other.jsonl",
        ".codex/sessions/2026/01/rollout-short.jsonl",
        ".codex/history.jsonl",
    ];
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(10 * 86_400);
    for file in files {
        write_bytes(&h.join(file), 2 << 20);
        fs::File::options()
            .write(true)
            .open(h.join(file))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut found = suggested(&index);
    found.sort();
    assert_eq!(
        found,
        vec![
            b".codex/sessions/2026/01/02/rollout-2026-01-02-abc.jsonl".to_vec(),
            b".pi/agent/sessions/--Users-me-app--/2026-01-01_x.jsonl".to_vec(),
        ]
    );
}

fn app_area(home: &Path) -> std::path::PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        home.join(".local/share")
    }
}
fn relative(home: &Path, path: &Path) -> Vec<u8> {
    path.strip_prefix(home)
        .unwrap()
        .as_os_str()
        .as_encoded_bytes()
        .to_vec()
}
fn five_months_and_more_ago() -> std::time::SystemTime {
    std::time::SystemTime::now() - std::time::Duration::from_secs(200 * 86_400)
}
const OVER_FLOOR: usize = 51 << 20;

/// Real data: the app data floor counts allocated bytes, which a sparse file does not have.
fn write_big(path: &Path, bytes: usize) {
    use std::io::Write;
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = fs::File::create(path).unwrap();
    let chunk = vec![7u8; 1 << 20];
    for _ in 0..bytes.div_ceil(chunk.len()) {
        file.write_all(&chunk).unwrap();
    }
}
const OVER_APP_FLOOR: usize = (1 << 30) + (1 << 20);

#[test]
fn apps_untouched_for_five_months_are_listed_from_1_gib_and_deletable_in_a_confirmed_plan() {
    let (home, state) = setup();
    let h = home.path();
    let area = app_area(h);
    for app in ["OldApp", "RecentApp", "DatabaseApp"] {
        write_big(&area.join(app).join("data/blob"), OVER_APP_FLOOR);
    }
    for app in ["MidApp", "Trash", ".hidden-app"] {
        write_bytes(&area.join(app).join("data/blob"), 60 << 20);
    }
    write_bytes(&area.join("DatabaseApp/state.sqlite"), 100);
    for app in ["OldApp", "DatabaseApp", "MidApp", "Trash", ".hidden-app"] {
        age(&area.join(app), five_months_and_more_ago());
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let old = relative(h, &area.join("OldApp"));
    assert!(suggested(&index).is_empty());
    let listed: Vec<Vec<u8>> = index
        .findings_in(1000, 0, false, h)
        .unwrap()
        .into_iter()
        .filter(|f| f.rule.discovery == "unused_app_data")
        .map(|f| f.entry.path)
        .collect();
    assert_eq!(
        listed,
        vec![old.clone()],
        "only the untouched app folder of 1 GiB or more without protected items is listed"
    );
    assert!(
        h.join(platform_path(&old)).exists(),
        "listing never deletes"
    );
    // Added by hand, together with anything else, it goes in the same confirmed plan.
    write_bytes(&h.join("rusty/Cargo.toml"), 10);
    write_bytes(&h.join("rusty/target/debug/app"), 60 << 20);
    scan(&mut index, h);
    for item in index.marked().unwrap() {
        index.unmark(item.id).unwrap();
    }
    index.mark(&old, 1, h).unwrap();
    index.mark(b"rusty/target", 1, h).unwrap();
    let marked = index.marked().unwrap();
    let app = marked.iter().find(|m| m.path == old).unwrap();
    assert!(
        app.warning
            .as_deref()
            .is_some_and(|w| w.contains("application's own data")),
        "{:?}",
        app.warning
    );
    let ids: Vec<i64> = marked.iter().map(|m| m.id).collect();
    let both = index.prepare_delete(&ids, h).unwrap();
    assert_eq!(both.items.len(), 2, "{:?}", both.denied);
    assert!(both.denied.is_empty(), "{:?}", both.denied);
    assert!(
        both.items
            .iter()
            .any(|i| i.path == old && i.warning.is_some()),
        "the application data keeps its warning in the plan"
    );
    index
        .delete_permanently(&both, &both.fingerprint.clone(), h)
        .unwrap();
    assert!(!area.join("OldApp").exists());
    assert!(!h.join("rusty/target").exists());
    for kept in ["RecentApp", "DatabaseApp", "MidApp", "Trash", ".hidden-app"] {
        assert!(area.join(kept).exists(), "{kept} must stay");
    }
}

#[test]
fn big_downloads_and_models_unchanged_30_days_are_suggested_but_auto_delete_needs_the_wider_permission()
 {
    let (home, state) = setup();
    let h = home.path();
    let forty_days_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86_400);
    write_bytes(&h.join("Downloads/old.pkg"), 20 << 20);
    write_bytes(&h.join("Downloads/photos.zip"), 20 << 20);
    write_bytes(&h.join("Downloads/new.pkg"), 20 << 20);
    write_big(&h.join(".lmstudio/models/org/model.gguf"), OVER_APP_FLOOR);
    write_bytes(&h.join(".ollama/models/blobs/small"), 60 << 20);
    for path in [
        "Downloads/old.pkg",
        "Downloads/photos.zip",
        ".lmstudio",
        ".ollama",
    ] {
        age(&h.join(path), forty_days_ago);
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut got = suggested(&index);
    got.sort();
    assert_eq!(
        got,
        vec![
            b".lmstudio/models".to_vec(),
            b".ollama/models".to_vec(),
            b"Downloads/old.pkg".to_vec(),
            b"Downloads/photos.zip".to_vec(),
        ]
    );
    let listed: Vec<Vec<u8>> = index
        .findings_in(1000, 0, false, h)
        .unwrap()
        .into_iter()
        .map(|f| f.entry.path)
        .collect();
    for path in [&b"Downloads/photos.zip"[..], b".ollama/models"] {
        assert!(
            listed.iter().any(|p| p == path),
            "{:?} is still listed",
            String::from_utf8_lossy(path)
        );
    }

    index.grant_auto_delete(1, false, true).unwrap();
    backdate_marked(state.path(), 2);
    for (item, standing) in index.auto_standing(h).unwrap() {
        assert_eq!(
            standing,
            omg_core::cleanup::auto::Standing::NeedsPermission,
            "{:?}",
            String::from_utf8_lossy(&item.path)
        );
    }
    assert_eq!(index.auto_run(h).unwrap().deleted, 0);
    assert!(h.join("Downloads/old.pkg").exists());
    assert!(h.join(".lmstudio/models/org/model.gguf").exists());
}

#[test]
fn an_ignored_download_in_omg_trash_still_needs_the_wider_permission() {
    let (home, state) = setup();
    let h = home.path();
    let forty_days_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86_400);
    write_bytes(&h.join("Downloads/old.pkg"), 20 << 20);
    age(&h.join("Downloads/old.pkg"), forty_days_ago);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let finding = index
        .findings_in(1000, 0, false, h)
        .unwrap()
        .into_iter()
        .find(|f| f.entry.path == b"Downloads/old.pkg")
        .unwrap();
    assert_eq!(finding.rule.category, "old_downloads");
    // Added by hand, then its finding hidden: it is still a download.
    index.mark(b"Downloads/old.pkg", 20 << 20, h).unwrap();
    index.ignore_finding(&finding, false).unwrap();
    index.grant_auto_delete(1, false, true).unwrap();
    backdate_marked(state.path(), 2);
    assert_eq!(
        index.auto_standing(h).unwrap()[0].1,
        omg_core::cleanup::auto::Standing::NeedsPermission
    );
    assert_eq!(index.auto_run(h).unwrap().deleted, 0);
    assert!(h.join("Downloads/old.pkg").exists());
}

fn platform_path(raw: &[u8]) -> std::path::PathBuf {
    std::path::PathBuf::from(String::from_utf8(raw.to_vec()).unwrap())
}

#[test]
fn a_toolchain_unused_for_five_months_is_suggested_unless_something_used_it() {
    let (home, state) = setup();
    let h = home.path();
    write_bytes(
        &h.join(".rustup/toolchains/stable/lib/librustc.so"),
        OVER_FLOOR,
    );
    write_bytes(&h.join(".cargo/registry/index/config.json"), 100);
    age(&h.join(".rustup"), five_months_and_more_ago());
    age(&h.join(".cargo"), five_months_and_more_ago());
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert!(
        suggested(&index).contains(&b".rustup".to_vec()),
        "{:?}",
        suggested(&index)
    );
    // A toolchain is regenerable: its installer downloads it again.
    assert_eq!(index.mark(b".rustup", 1, h).unwrap(), Gate::Allowed);
    index.unmark(id_of(&index, b".rustup")).unwrap();

    // A project built recently means Rust is still in use, even if the toolchain is old.
    let (home, state) = setup();
    let h = home.path();
    write_bytes(
        &h.join(".rustup/toolchains/stable/lib/librustc.so"),
        OVER_FLOOR,
    );
    age(&h.join(".rustup"), five_months_and_more_ago());
    write_bytes(&h.join("work/app/Cargo.toml"), 10);
    write_bytes(&h.join("work/app/target/debug/app"), 10);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert!(!suggested(&index).contains(&b".rustup".to_vec()));

    // So does a recent change in the toolchain's other folders (cargo's registry).
    let (home, state) = setup();
    let h = home.path();
    write_bytes(
        &h.join(".rustup/toolchains/stable/lib/librustc.so"),
        OVER_FLOOR,
    );
    age(&h.join(".rustup"), five_months_and_more_ago());
    write_bytes(&h.join(".cargo/registry/index/config.json"), 100);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert!(!suggested(&index).contains(&b".rustup".to_vec()));

    // And a toolchain changed recently is in use.
    let (home, state) = setup();
    let h = home.path();
    write_bytes(
        &h.join(".rustup/toolchains/stable/lib/librustc.so"),
        OVER_FLOOR,
    );
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(sorted_suggested(&index), unprotected(&index, h));
}

#[test]
fn replaced_toolchain_versions_are_suggested_and_channels_and_envs_are_kept() {
    let (home, state) = setup();
    let h = home.path();
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(60 * 86_400);
    let rust = h.join(".rustup/toolchains");
    for name in [
        "1.70.0-aarch64-apple-darwin",
        "1.95.0-aarch64-apple-darwin",
        "1.70.0-x86_64-unknown-linux-gnu",
        "stable-aarch64-apple-darwin",
        "nightly-aarch64-apple-darwin",
        "nightly-2024-01-05-aarch64-apple-darwin",
        "nightly-2024-03-01-aarch64-apple-darwin",
    ] {
        write_bytes(&rust.join(name).join("lib/librustc.so"), 100);
    }
    let node = h.join(".nvm/versions/node");
    for name in ["v18.1.0", "v18.20.0", "v20.0.0", "system"] {
        write_bytes(&node.join(name).join("bin/node"), 100);
    }
    let python = h.join(".pyenv/versions");
    for name in ["3.11.1", "3.11.2", "3.11.9", "3.12.0", "miniconda3-latest"] {
        write_bytes(&python.join(name).join("bin/python"), 100);
    }
    write_bytes(&python.join("3.11.1/envs/work/bin/python"), 100);
    age(&h.join(".rustup"), past);
    age(&h.join(".nvm"), past);
    age(&h.join(".pyenv"), past);
    write_bytes(&node.join("v20.1.0/bin/node"), 100);
    write_bytes(&node.join("v20.2.0/bin/node"), 100);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut listed = suggested(&index);
    listed.sort();
    assert_eq!(
        listed,
        vec![
            b".nvm/versions/node/v18.1.0".to_vec(),
            b".pyenv/versions/3.11.2".to_vec(),
            b".rustup/toolchains/1.70.0-aarch64-apple-darwin".to_vec(),
            b".rustup/toolchains/nightly-2024-01-05-aarch64-apple-darwin".to_vec(),
        ],
        "only an old version of a line with a newer one; channels, recent versions and versions holding environments stay"
    );
    assert_eq!(index.freed_total().unwrap(), 0);
    let id = id_of(&index, b".rustup/toolchains/1.70.0-aarch64-apple-darwin");
    let plan = index.prepare_delete(&[id], h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert!(report.estimated_bytes > 0);
    assert_eq!(index.freed_total().unwrap(), report.estimated_bytes);
    assert!(!rust.join("1.70.0-aarch64-apple-darwin").exists());
    assert!(rust.join("1.95.0-aarch64-apple-darwin").exists());
}

#[cfg(target_os = "macos")]
#[test]
fn old_home_logs_are_suggested_item_by_item() {
    let (home, state) = setup();
    let h = home.path();
    let logs = h.join("Library/Logs");
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(10 * 86_400);
    write_bytes(&logs.join("OldApp/app.log"), 2 << 20);
    write_bytes(&logs.join("old.log"), 2 << 20);
    write_bytes(&logs.join("small.log"), 100);
    write_bytes(&logs.join("DiagnosticReports/crash.ips"), 100);
    age(&logs, past);
    write_bytes(&logs.join("fresh.log"), 2 << 20);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut listed = suggested(&index);
    listed.sort();
    assert_eq!(
        listed,
        vec![
            b"Library/Logs/OldApp".to_vec(),
            b"Library/Logs/old.log".to_vec(),
        ]
    );
    let id = id_of(&index, b"Library/Logs/OldApp");
    let plan = index.prepare_delete(&[id], h).unwrap();
    index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert!(!logs.join("OldApp").exists());
    assert!(logs.join("fresh.log").exists());
}

#[test]
fn scripted_clean_selects_by_category_and_age_and_deletes_only_a_confirmed_selection() {
    let (home, state) = setup();
    let h = home.path();
    write_bytes(&h.join(".cache/uv/archive/wheel"), 400_000);
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(60 * 86_400);
    for name in ["v18.1.0", "v18.20.0"] {
        write_bytes(
            &h.join(".nvm/versions/node").join(name).join("bin/node"),
            100,
        );
    }
    age(&h.join(".nvm"), past);
    let big = fs::File::create(h.join("movie.mkv")).unwrap();
    big.set_len(150 << 20).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let caches = ["package_caches".to_string()];
    let selection = index.select_for_clean(h, &caches, None).unwrap();
    let paths: Vec<&[u8]> = selection.items.iter().map(|i| i.raw.as_slice()).collect();
    assert_eq!(paths, vec![b".cache/uv".as_slice()]);
    assert!(
        index
            .select_for_clean(h, &caches, Some(30))
            .unwrap()
            .items
            .is_empty(),
        "a cache written just now is not older than 30 days"
    );
    let versions = index
        .select_for_clean(h, &["old_tool_versions".to_string()], Some(30))
        .unwrap();
    assert_eq!(versions.items.len(), 1);
    assert!(
        index
            .select_for_clean(h, &["large_files".to_string()], None)
            .is_err(),
        "large files are never scripted"
    );
    assert!(index.select_for_clean(h, &[], None).is_err());
    assert!(index.clean_selection(h, &selection, "wrong").is_err());
    assert!(h.join(".cache/uv").exists());
    let again = index.select_for_clean(h, &caches, None).unwrap();
    assert_eq!(again.fingerprint, selection.fingerprint, "deterministic");
    let (plan, report) = index
        .clean_selection(h, &again, &selection.fingerprint)
        .unwrap();
    assert!(plan.denied.is_empty(), "{:?}", plan.denied);
    assert_eq!(report.deleted, vec![b".cache/uv".to_vec()]);
    assert!(!h.join(".cache/uv").exists());
    assert!(h.join("movie.mkv").exists());
    assert!(h.join(".nvm/versions/node/v18.1.0").exists());
}

#[test]
fn an_empty_relative_or_root_home_puts_nothing_in_scope() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir_all(h.join("cache/deep")).unwrap();
    fs::write(h.join("cache/deep/blob"), vec![1u8; 300_000]).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    for bad in ["", "/", "relative", "."] {
        let error = index.mark(b"cache", 300_000, Path::new(bad)).unwrap_err();
        assert!(
            format!("{error:#}").contains("no usable home"),
            "home {bad:?}"
        );
    }
    assert!(index.marked().unwrap().is_empty());
    assert_eq!(index.mark(b"cache", 300_000, h).unwrap(), Gate::Allowed);
    let id = id_of(&index, b"cache");
    for bad in ["", "/"] {
        let plan = index.prepare_delete(&[id], Path::new(bad));
        assert!(
            plan.is_err() || plan.unwrap().items.is_empty(),
            "home {bad:?}"
        );
    }
    assert!(h.join("cache/deep/blob").exists());
    assert!(omg_core::platform::usable_home(h));
    assert!(!omg_core::platform::usable_home(Path::new("/")));
}

#[test]
fn deleted_items_are_logged_with_size_and_dropped_after_twenty_days() {
    use std::os::unix::ffi::OsStrExt;
    let (home, state) = setup();
    let h = home.path();
    fs::write(h.join("big.iso"), vec![2u8; 200_000]).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    assert!(index.deleted_log().unwrap().is_empty());
    assert_eq!(index.mark(b"big.iso", 200_000, h).unwrap(), Gate::Allowed);
    let plan = index
        .prepare_delete(&[id_of(&index, b"big.iso")], h)
        .unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    let log = index.deleted_log().unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].source, "files");
    assert_eq!(
        log[0].path,
        [h.as_os_str().as_bytes(), b"/big.iso"].concat()
    );
    assert_eq!(log[0].bytes, report.estimated_bytes);

    let now = omg_core::now();
    let db = rusqlite::Connection::open(state.path().join("index.sqlite")).unwrap();
    db.execute(
        "INSERT INTO deleted_log(at,source,path,bytes) VALUES(?,'files',x'6f6c64',1),(?,'files',x'6e6577',2)",
        [now - 21 * 86_400, now - 19 * 86_400],
    )
    .unwrap();
    let log = index.deleted_log().unwrap();
    assert_eq!(
        log.iter().map(|r| r.path.clone()).collect::<Vec<_>>(),
        vec![log[0].path.clone(), b"new".to_vec()],
        "newest first; the 21-day-old line is gone"
    );
    let left: i64 = db
        .query_row("SELECT count(*) FROM deleted_log", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 2, "the expired line is removed from the index too");
}

#[test]
fn copilot_cursor_and_gemini_sessions_come_from_store_rules() {
    let (home, state) = setup();
    let h = home.path();
    for file in [
        ".copilot/session-state/old-id/events.jsonl",
        ".copilot/session-state/new-id/events.jsonl",
        ".cursor/chats/0a1b/chat-1/store.db",
        ".cursor/chats/loose.db",
        ".gemini/tmp/project-hash/chats/session-2026-01-01.json",
        ".gemini/tmp/project-hash/logs.json",
    ] {
        write_bytes(&h.join(file), 2 << 20);
    }
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(10 * 86_400);
    for folder in [".copilot/session-state/old-id", ".cursor", ".gemini"] {
        age(&h.join(folder), old);
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut found = suggested(&index);
    found.sort();
    assert_eq!(
        found,
        vec![
            b".copilot/session-state/old-id".to_vec(),
            b".gemini/tmp/project-hash/chats/session-2026-01-01.json".to_vec(),
        ]
    );
    let chat_path = b".cursor/chats/0a1b/chat-1";
    index.mark(chat_path, 2 << 20, h).unwrap();
    found.push(chat_path.to_vec());
    let ids: Vec<i64> = found.iter().map(|p| id_of(&index, p)).collect();
    let plan = index.prepare_delete(&ids, h).unwrap();
    assert_eq!(plan.items.len(), 2, "sessions of every tool go in one plan");
    // A chat folder holding its database is not taken by a bigger delete; the review says so and
    // it can still be deleted on its own.
    let chat = id_of(&index, b".cursor/chats/0a1b/chat-1");
    assert_eq!(plan.alone, vec![chat]);
    assert!(plan.denied[0].1.contains("on its own"), "{:?}", plan.denied);
}

#[test]
fn big_old_stores_no_rule_knows_are_shown_but_never_suggested() {
    let (home, state) = setup();
    let h = home.path();
    write_bytes(&h.join(".mystery/cache/blob"), 101 << 20);
    write_bytes(&h.join(".fresh/cache/blob"), 101 << 20);
    for n in 0..12 {
        write_bytes(&h.join(format!(".agent-x/data/history/{n}.jsonl")), 9 << 20);
    }
    write_bytes(&h.join(".cache/uv/archive/wheel"), 101 << 20);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86_400);
    for folder in [".mystery", ".agent-x", ".cache"] {
        age(&h.join(folder), old);
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(sorted_suggested(&index), unprotected(&index, h));
    let mut found: Vec<Vec<u8>> = index
        .findings_in(1000, 0, false, h)
        .unwrap()
        .into_iter()
        .filter(|f| f.rule.discovery == "unrecognized_store")
        .map(|f| f.entry.path)
        .collect();
    found.sort();
    assert_eq!(
        found,
        vec![
            b".agent-x/data/history".to_vec(),
            b".mystery/cache".to_vec()
        ]
    );
}

#[test]
fn build_output_of_more_ecosystems_is_found_beside_its_project_file() {
    let (home, state) = setup();
    let h = home.path();
    for (marker, output) in [
        ("web/package.json", "web/.next/cache/blob"),
        ("app/Package.swift", "app/.build/debug/blob"),
        ("ios/Podfile", "ios/Pods/Lib/blob"),
        ("droid/build.gradle.kts", "droid/build/outputs/blob"),
        ("zigged/build.zig", "zigged/zig-out/bin/blob"),
    ] {
        write_bytes(&h.join(marker), 10);
        write_bytes(&h.join(output), 60 << 20);
    }
    // Ordinary names without their project file are somebody's own folder.
    write_bytes(&h.join("notes/build/drawing.psd"), 60 << 20);
    write_bytes(&h.join("plain/Pods/blob"), 60 << 20);
    for project in ["web", "app", "ios", "droid", "zigged"] {
        age(&h.join(project), days_ago(10));
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut found = suggested(&index);
    found.sort();
    assert_eq!(
        found,
        vec![
            b"app/.build".to_vec(),
            b"droid/build".to_vec(),
            b"ios/Pods".to_vec(),
            b"web/.next".to_vec(),
            b"zigged/zig-out".to_vec(),
        ]
    );
    let ids: Vec<i64> = found.iter().map(|p| id_of(&index, p)).collect();
    let plan = index.prepare_delete(&ids, h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(report.deleted.len(), 5, "{report:?}");
    assert!(h.join("web/package.json").exists());
    assert!(h.join("notes/build/drawing.psd").exists());
}

#[test]
fn test_coverage_bundler_caches_and_ide_state_are_found_with_their_project_file() {
    let (home, state) = setup();
    let h = home.path();
    for (marker, output) in [
        ("web/package.json", "web/coverage/lcov.info"),
        ("web/package.json", "web/.nyc_output/run.json"),
        ("web/package.json", "web/.vite/deps/blob"),
        ("desk/Desk.sln", "desk/.vs/Desk/v17/blob"),
        ("ios/Cartfile", "ios/Carthage/Build/Lib.xcframework/blob"),
        ("pkg/Package.swift", "pkg/.swiftpm/xcode/blob"),
        ("mono/pnpm-workspace.yaml", "mono/packages/ui/dist/index.js"),
        (
            "mono/packages/ui/package.json",
            "mono/packages/ui/build/index.js",
        ),
    ] {
        write_bytes(&h.join(marker), 10);
        write_bytes(&h.join(output), 60 << 20);
    }
    std::fs::create_dir_all(h.join("mono/.git")).unwrap();
    // A report without the tools' own files may be committed, and SwiftPM settings are the user's.
    write_bytes(&h.join("docs/package.json"), 10);
    write_bytes(&h.join("docs/coverage/summary.html"), 60 << 20);
    write_bytes(&h.join("lib/Package.swift"), 10);
    write_bytes(
        &h.join("lib/.swiftpm/configuration/registries.json"),
        60 << 20,
    );
    // Without a workspace file a package's `dist` is not proven to be output.
    write_bytes(&h.join("loose/packages/ui/package.json"), 10);
    write_bytes(&h.join("loose/packages/ui/dist/index.js"), 60 << 20);
    std::fs::create_dir_all(h.join("loose/.git")).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    assert_eq!(
        findings_of(&index, h, "project_build_output"),
        vec![
            b"desk/.vs".to_vec(),
            b"ios/Carthage/Build".to_vec(),
            b"mono/packages/ui/build".to_vec(),
            b"mono/packages/ui/dist".to_vec(),
            b"pkg/.swiftpm".to_vec(),
            b"web/.nyc_output".to_vec(),
            b"web/.vite".to_vec(),
            b"web/coverage".to_vec(),
        ]
    );
    let ids: Vec<i64> = [
        "desk/.vs",
        "ios/Carthage/Build",
        "pkg/.swiftpm",
        "web/.vite",
    ]
    .iter()
    .map(|p| {
        index.mark(p.as_bytes(), 1, h).unwrap();
        id_of(&index, p.as_bytes())
    })
    .collect();
    let plan = index.prepare_delete(&ids, h).unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert_eq!(report.deleted.len(), 4, "{report:?}");
    assert!(h.join("ios/Cartfile").exists());
    assert!(
        h.join("lib/.swiftpm/configuration/registries.json")
            .exists()
    );
}

fn findings_of(index: &Index, h: &Path, kind: &str) -> Vec<Vec<u8>> {
    let mut found: Vec<Vec<u8>> = index
        .findings_in(1000, 0, false, h)
        .unwrap()
        .into_iter()
        .filter(|f| f.rule.discovery == kind)
        .map(|f| f.entry.path)
        .collect();
    found.sort();
    found
}

#[test]
fn older_copies_of_release_folders_are_listed_and_suggested_after_30_days_but_never_the_newest() {
    let (home, state) = setup();
    let h = home.path();
    for version in ["0.1.0-beta.1", "0.1.0-beta.2", "0.1.0"] {
        for file in [
            format!("omg-release/{version}/signed/tarballs/omg-darwin-arm64-{version}.tgz"),
            format!("omg-release/{version}/signed/tarballs/omg-linux-x64-{version}.tgz"),
            format!("omg-release/{version}/signed/omg"),
        ] {
            write_bytes(&h.join(file), 5 << 20);
        }
        write_bytes(
            &h.join(format!("omg-release/{version}/signed/SHA256SUMS")),
            300,
        );
    }
    for year in ["2023", "2024"] {
        for n in 0..4 {
            write_bytes(&h.join(format!("photos/{year}/img-{n}.jpg")), 4 << 20);
        }
    }
    let now = std::time::SystemTime::now();
    let day = std::time::Duration::from_secs(86_400);
    age(&h.join("omg-release/0.1.0-beta.1"), now - day * 60);
    age(&h.join("omg-release/0.1.0-beta.2"), now - day * 20);
    age(&h.join("photos/2023"), now - day * 400);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(
        findings_of(&index, h, "superseded_copies"),
        vec![
            b"omg-release/0.1.0-beta.1".to_vec(),
            b"omg-release/0.1.0-beta.2".to_vec(),
        ]
    );
    // The newest is never a candidate.
    assert_eq!(
        sorted_suggested(&index),
        vec![
            b"omg-release/0.1.0-beta.1".to_vec(),
            b"omg-release/0.1.0-beta.2".to_vec(),
        ]
    );
}

#[test]
fn old_installers_in_downloads_are_listed_and_small_archives_and_disk_images_never_suggested() {
    let (home, state) = setup();
    let h = home.path();
    for file in [
        "Downloads/Tool-1.2.dmg",
        "Downloads/fresh.pkg",
        "Downloads/report.pdf",
        "Downloads/sdk/node-v22.tar.gz",
        "Downloads/tiny.zip",
    ] {
        write_bytes(
            &h.join(file),
            if file.ends_with("tiny.zip") {
                1 << 20
            } else {
                12 << 20
            },
        );
    }
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86_400);
    for file in [
        "Downloads/Tool-1.2.dmg",
        "Downloads/report.pdf",
        "Downloads/sdk/node-v22.tar.gz",
        "Downloads/tiny.zip",
    ] {
        age(&h.join(file), old);
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(
        findings_of(&index, h, "old_installers"),
        vec![
            b"Downloads/Tool-1.2.dmg".to_vec(),
            b"Downloads/sdk/node-v22.tar.gz".to_vec(),
        ]
    );
    assert_eq!(sorted_suggested(&index), unprotected(&index, h));
}

#[test]
fn tool_caches_of_more_ecosystems_come_from_store_rules() {
    let (home, state) = setup();
    let h = home.path();
    for file in [
        ".gradle/wrapper/dists/gradle-7.6-bin/abc/gradle.zip",
        ".gradle/wrapper/dists/gradle-8.9-bin/def/gradle.zip",
        ".nuget/packages/newtonsoft.json/13.0.1/lib.nupkg",
        ".pub-cache/hosted/pub.dev/http-1.2.0/lib.dart",
        ".npm/_npx/1a2b3c/node_modules/pkg/index.js",
    ] {
        write_bytes(&h.join(file), 60 << 20);
    }
    write_bytes(&h.join(".gradle/daemon/8.9/daemon-1.out.log"), 2 << 20);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86_400);
    for folder in [
        ".gradle/wrapper/dists/gradle-7.6-bin",
        ".gradle/daemon",
        ".nuget",
        ".pub-cache",
        ".npm",
    ] {
        age(&h.join(folder), old);
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut found = suggested(&index);
    found.sort();
    assert_eq!(
        found,
        vec![
            b".gradle/daemon/8.9/daemon-1.out.log".to_vec(),
            b".gradle/wrapper/dists/gradle-7.6-bin".to_vec(),
            b".npm/_npx/1a2b3c".to_vec(),
            b".nuget/packages/newtonsoft.json/13.0.1".to_vec(),
            b".pub-cache/hosted/pub.dev/http-1.2.0".to_vec(),
        ]
    );
}

#[test]
fn more_developer_leftovers_are_suggested_or_listed_by_kind() {
    let (home, state) = setup();
    let h = home.path();
    let mut files = vec![
        ".yarn/berry/cache/react-npm-18.3.1.zip",
        ".vagrant.d/boxes/ubuntu-VAGRANTSLASH-jammy64/box.img",
        ".dotnet/sdk/6.0.100/sdk.dll",
        ".dotnet/sdk/8.0.100/sdk.dll",
    ];
    if cfg!(target_os = "macos") {
        files.extend([
            "Library/Developer/Xcode/watchOS DeviceSupport/Watch7,1 10.0/symbols",
            "Library/Developer/Xcode/UserData/Previews/Simulator Devices/data",
            "Library/Developer/CoreSimulator/Devices/0A1B/data/disk",
        ]);
    }
    for file in &files {
        write_bytes(&h.join(file), 120 << 20);
    }
    for folder in [
        ".yarn",
        ".vagrant.d",
        ".dotnet/sdk/6.0.100",
        "Library/Developer/Xcode/watchOS DeviceSupport",
        "Library/Developer/Xcode/UserData",
        "Library/Developer/CoreSimulator/Devices/0A1B",
    ] {
        if h.join(folder).exists() {
            age(&h.join(folder), days_ago(100));
        }
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let mut listed = findings_of(&index, h, "developer_stores");
    listed.sort();
    let mut want: Vec<Vec<u8>> = vec![
        b".dotnet/sdk/6.0.100".to_vec(),
        b".vagrant.d/boxes/ubuntu-VAGRANTSLASH-jammy64".to_vec(),
    ];
    if cfg!(target_os = "macos") {
        want.push(b"Library/Developer/CoreSimulator/Devices/0A1B".to_vec());
    }
    assert_eq!(listed, want);
    index.suggest(h).unwrap();
    let found = sorted_suggested(&index);
    assert_eq!(found, unprotected(&index, h));
    assert!(found.contains(&b".yarn/berry/cache".to_vec()));
    assert!(found.contains(&b".dotnet/sdk/6.0.100".to_vec()));
}

#[test]
fn output_of_more_languages_needs_its_project_file_beside_it() {
    let (home, state) = setup();
    let h = home.path();
    for (marker, output) in [
        ("dotnet/App.csproj", "dotnet/bin/Debug/blob"),
        ("dotnet/App.csproj", "dotnet/obj/blob"),
        ("php/composer.json", "php/vendor/pkg/blob"),
        ("ruby/Gemfile", "ruby/vendor/bundle/ruby/blob"),
        ("elixir/mix.exs", "elixir/deps/pkg/blob"),
        ("infra/main.tf", "infra/.terraform/providers/blob"),
        (
            "game/ProjectSettings/ProjectVersion.txt",
            "game/Library/blob",
        ),
        ("unreal/Shooter.uproject", "unreal/Intermediate/blob"),
        ("elm/elm.json", "elm/elm-stuff/blob"),
        ("py/pyvenv-3.12/pyvenv.cfg", "py/pyvenv-3.12/lib/blob"),
    ] {
        write_bytes(&h.join(marker), 10);
        write_bytes(&h.join(output), 2 << 20);
    }
    // The same names without the file that proves which tool made them.
    write_bytes(&h.join("scripts/bin/tool"), 2 << 20);
    write_bytes(&h.join("gomod/go.mod"), 10);
    write_bytes(&h.join("gomod/vendor/pkg/blob"), 2 << 20);
    write_bytes(&h.join("notes/Library/blob"), 2 << 20);
    write_bytes(&h.join("other/vendor/bundle/blob"), 2 << 20);
    for folder in [
        "dotnet", "php", "ruby", "elixir", "infra", "game", "unreal", "elm", "py", "scripts",
        "gomod", "notes", "other",
    ] {
        age(&h.join(folder), days_ago(40));
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    assert_eq!(
        findings_of(&index, h, "stale_dependencies"),
        vec![
            b"dotnet/bin".to_vec(),
            b"dotnet/obj".to_vec(),
            b"elixir/deps".to_vec(),
            b"elm/elm-stuff".to_vec(),
            b"game/Library".to_vec(),
            b"infra/.terraform".to_vec(),
            b"php/vendor".to_vec(),
            b"py/pyvenv-3.12".to_vec(),
            b"ruby/vendor/bundle".to_vec(),
            b"unreal/Intermediate".to_vec(),
        ]
    );
}

#[test]
fn read_only_go_modules_are_found_and_deleted_whole() {
    let (home, state) = setup();
    let h = home.path();
    let module = h.join("go/pkg/mod/example.com/lib@v1.2.3");
    write_bytes(&module.join("sub/lib.go"), 4096);
    for dir in [module.join("sub"), module.clone()] {
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    assert_eq!(
        findings_of(&index, h, "go_modules"),
        vec![b"go/pkg/mod".to_vec()]
    );
    index.mark(b"go/pkg/mod", 4096, h).unwrap();
    let id = id_of(&index, b"go/pkg/mod");
    let plan = index.prepare_delete(&[id], h).unwrap();
    let result = index.delete_permanently(&plan, &plan.fingerprint, h);
    if module.exists() {
        for dir in [module.clone(), module.join("sub")] {
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let report = result.unwrap();
    assert!(!h.join("go/pkg/mod").exists(), "{report:?}");
    // Outside a tool's cache a read-only folder is the user's choice: it stays.
    write_bytes(&h.join("keep/locked/file"), 10);
    fs::set_permissions(h.join("keep/locked"), fs::Permissions::from_mode(0o555)).unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"keep", 4096, h).unwrap();
    let id = id_of(&index, b"keep");
    let plan = index.prepare_delete(&[id], h).unwrap();
    let result = index.delete_permanently(&plan, &plan.fingerprint, h);
    fs::set_permissions(h.join("keep/locked"), fs::Permissions::from_mode(0o755)).unwrap();
    result.unwrap();
    assert!(h.join("keep/locked/file").exists());
}

#[test]
fn emulators_old_environments_and_old_ide_versions_are_listed_but_not_suggested_on_their_own() {
    let (home, state) = setup();
    let h = home.path();
    write_bytes(&h.join(".android/avd/Pixel_8.avd/userdata.img"), 2 << 20);
    write_bytes(&h.join("miniconda3/envs/old/conda-meta/history"), 10);
    write_bytes(&h.join("miniconda3/envs/old/lib/blob"), 60 << 20);
    write_bytes(&h.join("miniconda3/envs/fresh/conda-meta/history"), 10);
    write_bytes(&h.join("miniconda3/envs/fresh/lib/blob"), 60 << 20);
    write_bytes(&h.join("miniconda3/envs/notenv/lib/blob"), 60 << 20);
    for env in ["old", "notenv"] {
        age(&h.join("miniconda3/envs").join(env), days_ago(100));
    }
    // Linux runners may set XDG_DATA_HOME or XDG_CONFIG_HOME outside this home; omg then looks there.
    let ide = if cfg!(target_os = "macos") {
        Some(h.join("Library/Application Support/JetBrains"))
    } else if std::env::var_os("XDG_CONFIG_HOME").is_none() {
        Some(h.join(".config/JetBrains"))
    } else if std::env::var_os("XDG_DATA_HOME").is_none() {
        Some(h.join(".local/share/JetBrains"))
    } else {
        None
    };
    let ide = ide.unwrap_or_else(|| h.join("ide-not-looked-at"));
    let looked_at = !ide.ends_with("ide-not-looked-at");
    for (version, days) in [
        ("IntelliJIdea2023.3", 40),
        ("IntelliJIdea2024.2", 2),
        ("PyCharm2024.1", 40),
        ("consentOptions", 40),
    ] {
        write_bytes(&ide.join(version).join("options/other.xml"), 4096);
        age(&ide.join(version), days_ago(days));
    }
    if cfg!(target_os = "macos") {
        write_bytes(
            &h.join("Library/Developer/Xcode/Archives/2026-01-01/App.xcarchive/Info.plist"),
            10,
        );
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(
        findings_of(&index, h, "android_avd"),
        vec![b".android/avd".to_vec()]
    );
    assert_eq!(
        findings_of(&index, h, "conda_envs"),
        vec![b"miniconda3/envs/old".to_vec()]
    );
    let relative = ide.strip_prefix(h).unwrap().to_string_lossy().into_owned();
    let old_ide = if looked_at {
        vec![format!("{relative}/IntelliJIdea2023.3").into_bytes()]
    } else {
        vec![]
    };
    assert_eq!(findings_of(&index, h, "jetbrains_old_versions"), old_ide);
    if cfg!(target_os = "macos") {
        assert_eq!(
            findings_of(&index, h, "xcode_archives"),
            vec![b"Library/Developer/Xcode/Archives".to_vec()]
        );
    }
    let marked = sorted_suggested(&index);
    assert_eq!(marked, unprotected(&index, h));
    assert!(old_ide.iter().all(|p| marked.contains(p)));
}

#[cfg(target_os = "macos")]
#[test]
fn data_of_removed_apps_is_listed_and_data_of_installed_ones_is_not() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir_all(h.join("Applications/Present Thing.app/Contents")).unwrap();
    for (folder, days) in [
        (
            "Library/Application Support/com.omgpresentvendor.presentthing",
            100,
        ),
        (
            "Library/Application Support/com.omgvanishedvendor.vanishedtool",
            100,
        ),
        (
            "Library/Application Support/com.omgvanishedvendor.recenttool",
            1,
        ),
        ("Library/Application Support/com.apple.omgsomething", 100),
    ] {
        write_bytes(&h.join(folder).join("Data/blob"), 2 << 20);
        age(&h.join(folder), days_ago(days));
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(
        findings_of(&index, h, "app_leftovers"),
        vec![b"Library/Application Support/com.omgvanishedvendor.vanishedtool".to_vec()]
    );
    assert!(suggested(&index).is_empty());
}

#[test]
fn fast_growth_and_unexplained_space_are_reported_from_metadata() {
    let (home, state) = setup();
    let h = home.path();
    // Several files below the large-file size, so no finding explains them.
    for n in 0..3 {
        write_bytes(&h.join(format!("archive/stuff/part{n}")), 90 << 20);
    }
    write_bytes(&h.join("small/blob"), 1 << 20);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let unexplained = index.unexplained_in(10, h).unwrap();
    let paths: Vec<&[u8]> = unexplained.iter().map(|u| u.path.as_slice()).collect();
    assert_eq!(paths, vec![b"archive/stuff".as_slice()]);
    assert!(findings_of(&index, h, "fast_growing").is_empty());

    for n in 0..3 {
        write_bytes(&h.join(format!("renders/out/frame{n}")), 90 << 20);
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(
        findings_of(&index, h, "fast_growing"),
        vec![b"renders/out".to_vec()]
    );
    assert_eq!(sorted_suggested(&index), unprotected(&index, h));
    // Explained now, so only the older folder is left unexplained.
    let unexplained = index.unexplained_in(10, h).unwrap();
    let paths: Vec<&[u8]> = unexplained.iter().map(|u| u.path.as_slice()).collect();
    assert_eq!(paths, vec![b"archive/stuff".as_slice()]);
}

fn age_for(h: &Path, paths: &[&str], days: u64) {
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400);
    for path in paths {
        fs::File::open(h.join(path))
            .unwrap()
            .set_modified(past)
            .unwrap();
    }
}
fn backdate_marked(state: &Path, days: i64) {
    let db = rusqlite::Connection::open(state.join("index.sqlite")).unwrap();
    db.execute(
        "UPDATE marked SET added=added-?",
        rusqlite::params![days * 86_400],
    )
    .unwrap();
}

#[test]
fn auto_delete_respects_holds_on_both_sides_of_a_nested_selection() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("folder")).unwrap();
    fs::write(h.join("folder/child"), b"keep").unwrap();
    age_for(h, &["folder/child", "folder"], 10);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"folder", 4096, h).unwrap();
    index.mark(b"folder/child", 4096, h).unwrap();
    index.grant_auto_delete(7, true, true).unwrap();
    backdate_marked(state.path(), 8);
    let folder = id_of(&index, b"folder");
    let child = id_of(&index, b"folder/child");
    index.hold(child, true).unwrap();
    assert_eq!(index.auto_run(h).unwrap().deleted, 0);
    assert!(h.join("folder/child").exists());
    index.hold(child, false).unwrap();
    index.hold(folder, true).unwrap();
    assert!(index.auto_preview(h).unwrap().due.is_empty());
}

#[test]
fn auto_delete_takes_only_unchanged_items_that_waited_the_whole_period() {
    let (home, state) = setup();
    let h = home.path();
    for dir in ["old", "kept", "fresh", "grown"] {
        fs::create_dir(h.join(dir)).unwrap();
        fs::write(h.join(dir).join("a.bin"), vec![1u8; 40_000]).unwrap();
    }
    for dir in ["old", "kept", "fresh", "grown"] {
        age_for(h, &[&format!("{dir}/a.bin"), dir], 10);
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    for dir in ["old", "kept", "fresh", "grown"] {
        index.mark(dir.as_bytes(), 40_000, h).unwrap();
    }
    // Off by default: nothing runs.
    assert!(!index.auto_delete().unwrap().active());
    assert!(!index.auto_run(h).unwrap().ran);

    index.grant_auto_delete(7, false, true).unwrap();
    backdate_marked(state.path(), 8);
    let db = rusqlite::Connection::open(state.path().join("index.sqlite")).unwrap();
    db.execute(
        "UPDATE marked SET added=strftime('%s','now') WHERE path=?",
        [b"fresh".to_vec()],
    )
    .unwrap();
    index.hold(id_of(&index, b"kept"), true).unwrap();
    // "grown" more than doubled after it was added.
    fs::write(h.join("grown/b.bin"), vec![2u8; 200_000]).unwrap();
    age_for(h, &["grown/b.bin", "grown"], 10);
    scan(&mut index, h);

    let preview = index.auto_preview(h).unwrap();
    assert_eq!(preview.due.len(), 1, "{preview:?}");
    assert_eq!((preview.held, preview.waiting), (1, 1));
    let outcome = index.auto_run(h).unwrap();
    assert!(outcome.ran);
    assert_eq!(outcome.deleted, 1, "{outcome:?}");
    assert_eq!(outcome.skipped, 1, "the grown item waits again");
    assert!(!h.join("old").exists());
    for dir in ["kept", "fresh", "grown"] {
        assert!(h.join(dir).exists(), "{dir}");
    }
    let message = outcome.message().unwrap();
    assert!(message.starts_with("OMG auto-deleted 1 item"), "{message}");
    assert!(!message.contains("old"), "notifications carry no paths");
    let log = index.deleted_log().unwrap();
    assert!(
        log.iter()
            .any(|d| d.path.ends_with(b"/old") && d.source == "auto"),
        "{log:?}"
    );

    // The grown item starts a fresh wait at its new size.
    let grown = index
        .marked()
        .unwrap()
        .into_iter()
        .find(|m| m.path == b"grown")
        .unwrap();
    assert!(grown.added > 0 && grown.added_bytes >= 200_000);
    assert_eq!(
        index
            .auto_standing(h)
            .unwrap()
            .into_iter()
            .find(|(m, _)| m.path == b"grown")
            .unwrap()
            .1,
        omg_core::cleanup::auto::Standing::Waiting(grown.added + 7 * 86_400)
    );
    // A second run the same day does nothing.
    assert!(!index.auto_run(h).unwrap().ran);
    assert_eq!(index.auto_take_message().unwrap(), Some(message));
    assert_eq!(index.auto_take_message().unwrap(), None);
}

#[test]
fn auto_delete_waits_again_for_items_with_newer_files_and_stops_when_revoked() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir(h.join("busy")).unwrap();
    fs::write(h.join("busy/a.bin"), vec![1u8; 40_000]).unwrap();
    age_for(h, &["busy/a.bin", "busy"], 10);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"busy", 40_000, h).unwrap();
    index.grant_auto_delete(1, false, true).unwrap();
    backdate_marked(state.path(), 2);
    // A small new file, written after the item was added.
    fs::write(h.join("busy/new.txt"), b"x").unwrap();
    scan(&mut index, h);
    let outcome = index.auto_run(h).unwrap();
    assert_eq!((outcome.deleted, outcome.skipped), (0, 1));
    assert!(h.join("busy/new.txt").exists());

    index.revoke_auto_delete().unwrap();
    let settings = index.auto_delete().unwrap();
    assert!(!settings.active() && settings.consented.is_none());
    assert!(!omg_core::cleanup::auto::enabled_in(state.path()));
    assert!(index.tune_auto_delete(Some(3), None, false).is_err());
}

#[test]
fn auto_delete_leaves_whole_repositories_unless_the_wider_permission_was_given() {
    let (home, state) = setup();
    let h = home.path();
    fs::create_dir_all(h.join("old/.git")).unwrap();
    fs::write(h.join("old/.git/HEAD"), b"ref").unwrap();
    fs::write(h.join("old/notes.md"), b"old work").unwrap();
    age_for(h, &["old/notes.md", "old/.git/HEAD", "old/.git", "old"], 60);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"old", 1, h).unwrap();
    index.grant_auto_delete(1, false, true).unwrap();
    backdate_marked(state.path(), 2);
    assert_eq!(
        index.auto_standing(h).unwrap()[0].1,
        omg_core::cleanup::auto::Standing::NeedsPermission
    );
    assert_eq!(index.auto_run(h).unwrap().deleted, 0);
    assert!(h.join("old/notes.md").exists());

    index.grant_auto_delete(1, true, true).unwrap();
    let db = rusqlite::Connection::open(state.path().join("index.sqlite")).unwrap();
    db.execute(
        "UPDATE settings SET value=CAST(json_set(CAST(value AS TEXT),'$.last_run',null) AS BLOB) WHERE key='auto_delete'",
        [],
    )
    .unwrap();
    let outcome = index.auto_run(h).unwrap();
    assert_eq!(outcome.deleted, 1, "{outcome:?}");
    assert!(!h.join("old").exists());
}

fn videos() -> &'static str {
    if cfg!(target_os = "macos") {
        "Movies"
    } else {
        "Videos"
    }
}

fn app_support() -> &'static str {
    if cfg!(target_os = "macos") {
        "Library/Application Support"
    } else {
        ".config"
    }
}

#[test]
fn old_videos_in_personal_folders_are_listed_deletable_and_never_suggested() {
    let (home, state) = setup();
    let h = home.path();
    let v = videos();
    let mut files = vec![
        format!("{v}/trip.mov"),
        format!("{v}/fresh.mov"),
        "Desktop/demo.mp4".into(),
        "Documents/notes.txt".into(),
        "Pictures/Photos Library.photoslibrary/originals/a.mov".into(),
        format!("{v}/.hidden/b.mov"),
        "rec.mov".into(),
    ];
    if cfg!(target_os = "macos") {
        files.push(
            "Library/Group Containers/group.com.apple.screencapture/ScreenRecordings/Recording.mov"
                .into(),
        );
    }
    for file in &files {
        write_bytes(&h.join(file), 12 << 20);
    }
    let tiny = format!("{v}/tiny.mov");
    write_bytes(&h.join(&tiny), 1 << 20);
    for file in files.iter().chain([&tiny]) {
        if *file != format!("{v}/fresh.mov") {
            age(&h.join(file), days_ago(120));
        }
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let mut expected = vec![
        b"Desktop/demo.mp4".to_vec(),
        format!("{v}/trip.mov").into_bytes(),
        b"rec.mov".to_vec(),
    ];
    if cfg!(target_os = "macos") {
        expected.insert(
            1,
            b"Library/Group Containers/group.com.apple.screencapture/ScreenRecordings/Recording.mov"
                .to_vec(),
        );
    }
    assert_eq!(findings_of(&index, h, "old_media"), expected);
    for finding in index.findings_in(1000, 0, false, h).unwrap() {
        if finding.rule.discovery == "old_media" {
            assert_ne!(finding.effective_tier, "protected", "{}", finding.reason);
            assert!(
                finding.reason.contains("unchanged for 120 days"),
                "{}",
                finding.reason
            );
        }
    }
    assert_eq!(sorted_suggested(&index), unprotected(&index, h));
    let recording =
        h.join("Library/Group Containers/group.com.apple.screencapture/ScreenRecordings");
    if cfg!(target_os = "macos") {
        let folder = omg_core::cleanup::gate(
            h,
            h,
            &index
                .findings_in(1000, 0, true, h)
                .unwrap()
                .into_iter()
                .find(|f| f.entry.path.ends_with(b"Recording.mov"))
                .unwrap()
                .entry,
        );
        assert!(!matches!(folder, Gate::Denied(_)), "{folder:?}");
        assert!(recording.exists());
    }
}

#[test]
fn copies_of_a_download_are_listed_keeping_the_one_outside_downloads() {
    let (home, state) = setup();
    let h = home.path();
    write_bytes(&h.join("Downloads/clip.mov"), 15 << 20);
    write_bytes(&h.join(videos()).join("clip (1).mov"), 15 << 20);
    write_bytes(&h.join("Downloads/setup.zip"), 20 << 20);
    write_bytes(&h.join("Downloads/setup copy.zip"), 21 << 20);
    write_bytes(&h.join("Downloads/a.mov"), 15 << 20);
    write_bytes(&h.join("Desktop/a copy 2.mov"), 15 << 20);
    age(&h.join("Desktop/a copy 2.mov"), days_ago(3));
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    assert_eq!(
        findings_of(&index, h, "duplicate_files"),
        vec![b"Downloads/a.mov".to_vec(), b"Downloads/clip.mov".to_vec()]
    );
    assert_eq!(sorted_suggested(&index), unprotected(&index, h));
}

#[test]
fn old_agent_worktrees_are_listed_and_build_output_inside_them_is_found() {
    let (home, state) = setup();
    let h = home.path();
    let old = h.join("code/app/.claude/worktrees/old-task");
    let new = h.join("code/app/.codex/worktrees/new-task");
    for tree in [&old, &new] {
        write_bytes(&tree.join(".git"), 40);
        write_bytes(&tree.join("Cargo.toml"), 40);
        write_bytes(&tree.join("target/debug/app"), 60 << 20);
    }
    write_bytes(&h.join(".claude/tools/node_modules/x/index.js"), 60 << 20);
    write_bytes(&h.join(".claude/tools/package.json"), 40);
    age(&old, days_ago(40));
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    assert_eq!(
        findings_of(&index, h, "agent_worktrees"),
        vec![b"code/app/.claude/worktrees/old-task".to_vec()]
    );
    assert_eq!(
        findings_of(&index, h, "project_build_output"),
        vec![b"code/app/.codex/worktrees/new-task/target".to_vec()]
    );
    for finding in index.findings_in(1000, 0, false, h).unwrap() {
        if finding.rule.discovery == "agent_worktrees" {
            assert_ne!(finding.effective_tier, "protected", "{}", finding.reason);
            assert!(
                finding.reason.contains("untouched for"),
                "{}",
                finding.reason
            );
        }
    }
}

#[test]
fn a_stale_agent_worktree_is_one_finding_and_its_output_is_not_counted_again() {
    let (home, state) = setup();
    let h = home.path();
    let tree = h.join(".claude/worktrees/agent-a1");
    write_bytes(&tree.join(".git"), 40);
    write_bytes(&tree.join("Cargo.toml"), 40);
    write_bytes(&tree.join("src/main.rs"), 40);
    write_bytes(&tree.join("target/debug/app"), 60 << 20);
    age(&tree, days_ago(40));
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    assert_eq!(
        findings_of(&index, h, "agent_worktrees"),
        vec![b".claude/worktrees/agent-a1".to_vec()]
    );
    let paths: Vec<Vec<u8>> = index
        .findings_in(1000, 0, false, h)
        .unwrap()
        .into_iter()
        .map(|f| f.entry.path)
        .collect();
    for path in &paths {
        assert!(
            !paths
                .iter()
                .any(|other| other != path && path.starts_with(&[other.as_slice(), b"/"].concat())),
            "{} is inside another finding",
            String::from_utf8_lossy(path)
        );
    }
}

#[test]
fn electron_builder_release_folders_are_build_output_even_in_an_active_repository() {
    let (home, state) = setup();
    let h = home.path();
    for project in ["code/desk", "code/notes"] {
        fs::create_dir_all(h.join(project).join(".git")).unwrap();
        write_bytes(&h.join(project).join("package.json"), 40);
        write_bytes(
            &h.join(project).join("release/Desk-1.0-arm64.zip"),
            60 << 20,
        );
    }
    write_bytes(&h.join("code/desk/release/builder-debug.yml"), 40);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    assert_eq!(
        findings_of(&index, h, "project_build_output"),
        vec![b"code/desk/release".to_vec()]
    );
    let finding = index
        .findings_in(1000, 0, false, h)
        .unwrap()
        .into_iter()
        .find(|f| f.entry.path == b"code/desk/release")
        .unwrap();
    assert_ne!(finding.effective_tier, "protected", "{}", finding.reason);
}

#[test]
fn application_caches_go_to_omg_trash_and_other_app_data_is_listed_with_a_warning() {
    let (home, state) = setup();
    let h = home.path();
    let app = h.join(app_support()).join("Electronish");
    write_bytes(&app.join("Cache/Cache_Data/data_1"), 60 << 20);
    write_bytes(&app.join("Partitions/main/Code Cache/js/index"), 60 << 20);
    write_bytes(&app.join("backups/b1"), 120 << 20);
    write_bytes(&app.join("small/s"), 1 << 20);
    write_bytes(&app.join("Notes/Cache/n"), 60 << 20);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.suggest(h).unwrap();
    let base = format!("{}/Electronish", app_support());
    let at = |rest: &str| format!("{base}/{rest}").into_bytes();
    assert_eq!(
        findings_of(&index, h, "app_data_caches"),
        vec![at("Cache"), at("Partitions/main/Code Cache")]
    );
    assert_eq!(
        findings_of(&index, h, "app_data_items"),
        vec![at("backups")]
    );
    let mut trash = suggested(&index);
    trash.sort();
    assert_eq!(trash, vec![at("Cache"), at("Partitions/main/Code Cache")]);
    index.mark(&at("backups"), 120 << 20, h).unwrap();
    index.suggest(h).unwrap();
    assert!(
        index
            .marked()
            .unwrap()
            .iter()
            .any(|m| m.path == at("backups") && m.source == "user")
    );
    if cfg!(target_os = "macos") {
        let item = index
            .findings_in(1000, 0, false, h)
            .unwrap()
            .into_iter()
            .find(|f| f.rule.discovery == "app_data_items")
            .unwrap();
        assert!(
            item.reason.contains("part of an application's own data"),
            "{}",
            item.reason
        );
    }
}

/// An old release folder: build files plus a public key and a small database.
fn release_folder(h: &Path, name: &str) {
    fs::create_dir_all(h.join(name).join("signed")).unwrap();
    fs::write(h.join(name).join("omg.tgz"), vec![7u8; 9000]).unwrap();
    fs::write(h.join(name).join("signed/release-public.pem"), b"key").unwrap();
    fs::write(h.join(name).join("signed/cache.db"), b"db").unwrap();
}

#[test]
fn a_refused_parent_never_hides_an_eligible_dependency_in_a_bulk_plan() {
    let (home, state) = setup();
    let h = home.path();
    release_folder(h, "app");
    write_bytes(&h.join("app/node_modules/lib/index.js"), 128);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    let parent = b"app";
    let child = b"app/node_modules";
    index.mark(parent, 1, h).unwrap();
    index.mark(child, 128, h).unwrap();
    let (parent, child) = (id_of(&index, parent), id_of(&index, child));
    for ids in [[child, parent], [parent, child]] {
        let plan = index.prepare_delete(&ids, h).unwrap();
        assert_eq!(plan.alone, vec![parent]);
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].id, child);
        assert!(!plan.with_protected);
        index.discard_plan(&plan.fingerprint);
    }
}

#[test]
fn a_folder_with_key_or_database_files_is_refused_up_front_and_deletable_on_its_own() {
    let (home, state) = setup();
    let h = home.path();
    release_folder(h, "beta2");
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"beta2", 1, h).unwrap();
    let id = id_of(&index, b"beta2");

    // The review says why and how, instead of planning it and skipping it at deletion.
    let plan = index.prepare_delete(&[id], h).unwrap();
    assert!(plan.items.is_empty(), "{plan:?}");
    assert_eq!(plan.alone, vec![id]);
    assert!(
        plan.denied[0].1.contains("2 protected file(s)")
            && plan.denied[0].1.contains("delete this folder on its own"),
        "{:?}",
        plan.denied
    );
    index.discard_plan(&plan.fingerprint.clone());

    let alone = index.prepare_delete_alone(id, h).unwrap();
    assert!(alone.with_protected);
    assert_eq!(alone.items.len(), 1);
    let mut listed = alone.protected.clone();
    listed.sort();
    assert_eq!(
        listed,
        vec![
            b"beta2/signed/cache.db".to_vec(),
            b"beta2/signed/release-public.pem".to_vec()
        ]
    );
    let report = index
        .delete_permanently(&alone, &alone.fingerprint.clone(), h)
        .unwrap();
    assert_eq!(report.deleted, vec![b"beta2".to_vec()], "{report:?}");
    assert!(!h.join("beta2").exists());
}

#[test]
fn a_new_protected_file_after_the_single_folder_review_keeps_the_whole_folder() {
    let (home, state) = setup();
    let h = home.path();
    release_folder(h, "beta2");
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"beta2", 1, h).unwrap();
    let plan = index
        .prepare_delete_alone(id_of(&index, b"beta2"), h)
        .unwrap();
    fs::write(h.join("beta2/new.pem"), b"keep").unwrap();
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, h)
        .unwrap();
    assert!(report.deleted.is_empty(), "{report:?}");
    assert!(report.skipped[0].1.contains("new.pem"), "{report:?}");
    assert!(h.join("beta2/new.pem").exists());
    assert!(h.join("beta2/omg.tgz").exists());
    assert!(h.join("beta2/signed/cache.db").exists());
}

#[test]
fn a_folder_with_more_protected_files_than_the_review_limit_stays_refused() {
    let (home, state) = setup();
    let h = home.path();
    let folder = h.join("releases");
    fs::create_dir(&folder).unwrap();
    for i in 0..2001 {
        fs::write(folder.join(format!("{i}.pem")), b"key").unwrap();
    }
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"releases", 1, h).unwrap();
    let id = id_of(&index, b"releases");
    let plan = index.prepare_delete(&[id], h).unwrap();
    assert!(plan.items.is_empty() && plan.alone.is_empty());
    assert!(plan.denied[0].1.contains("too many protected files"));
    assert!(index.prepare_delete_alone(id, h).is_err());
    assert_eq!(fs::read_dir(folder).unwrap().count(), 2001);
}

#[test]
fn folders_with_protected_files_selected_together_are_all_kept() {
    let (home, state) = setup();
    let h = home.path();
    release_folder(h, "rc");
    release_folder(h, "r2");
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"rc", 1, h).unwrap();
    index.mark(b"r2", 1, h).unwrap();
    let ids = [id_of(&index, b"rc"), id_of(&index, b"r2")];

    // Deleting both together removes nothing and says to delete each on its own.
    let plan = index.prepare_delete(&ids, h).unwrap();
    assert!(plan.items.is_empty());
    let report = index
        .delete_permanently(&plan, &plan.fingerprint.clone(), h)
        .unwrap();
    assert!(report.deleted.is_empty());
    assert_eq!(report.skipped.len(), 2);
    assert!(h.join("rc/signed/release-public.pem").exists());
    assert!(h.join("r2/signed/cache.db").exists());
}

#[test]
fn other_protected_items_inside_still_refuse_a_folder_on_its_own() {
    let (home, state) = setup();
    let h = home.path();
    release_folder(h, "mixed");
    fs::create_dir_all(h.join("mixed/Old.photoslibrary")).unwrap();
    fs::write(h.join("mixed/Old.photoslibrary/photo"), b"jpg").unwrap();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, h);
    index.mark(b"mixed", 1, h).unwrap();
    let id = id_of(&index, b"mixed");
    let plan = index.prepare_delete(&[id], h).unwrap();
    assert!(plan.items.is_empty() && plan.alone.is_empty(), "{plan:?}");
    assert!(plan.denied[0].1.contains("media library"), "{plan:?}");
    let error = index.prepare_delete_alone(id, h).unwrap_err().to_string();
    assert!(error.contains("media library"), "{error}");
    assert!(h.join("mixed/Old.photoslibrary/photo").exists());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a private Linux mount namespace with mount permission"]
fn linux_directory_boundaries() {
    use std::process::Command;

    let (home, state) = setup();
    let root = home.path();
    let source = tempfile::tempdir().unwrap();
    let mounted = root.join("work/data");
    fs::create_dir_all(&mounted).unwrap();
    fs::write(root.join("work/sibling"), b"keep").unwrap();
    fs::write(source.path().join("sentinel"), b"keep").unwrap();
    age_for(root, &["work/sibling", "work/data", "work"], 10);
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, root);
    index.mark(b"work", 0, root).unwrap();
    let plan = index
        .prepare_delete(&[id_of(&index, b"work")], root)
        .unwrap();
    assert_eq!(plan.items.len(), 1);

    struct Mount<'a>(&'a Path);
    impl Drop for Mount<'_> {
        fn drop(&mut self) {
            let _ = Command::new("umount").arg(self.0).status();
        }
    }
    assert!(
        Command::new("mount")
            .arg("--bind")
            .arg(source.path())
            .arg(&mounted)
            .status()
            .unwrap()
            .success()
    );
    let _mount = Mount(&mounted);
    index.grant_auto_delete(7, false, true).unwrap();
    backdate_marked(state.path(), 8);
    assert_eq!(index.auto_preview(root).unwrap().due.len(), 1);
    let outcome = index.auto_run(root).unwrap();
    assert_eq!(outcome.deleted, 0);
    assert_eq!(outcome.skipped, 1);
    let report = index
        .delete_permanently(&plan, &plan.fingerprint, root)
        .unwrap();
    assert!(report.deleted.is_empty());
    assert_eq!(report.skipped.len(), 1);
    assert_eq!(fs::read(source.path().join("sentinel")).unwrap(), b"keep");
    assert_eq!(fs::read(root.join("work/sibling")).unwrap(), b"keep");

    scan(&mut index, root);
    let entry = index.entry(b"work/data").unwrap().unwrap();
    assert_eq!(
        entry.excluded.as_deref(),
        Some("mount boundary not crossed")
    );
    assert!(index.entry(b"work/data/sentinel").unwrap().is_none());
    assert!(index.mark(b"work/data", 0, root).is_err());
}
