//! Native Windows scanning and deletion (docs/windows-evidence.md).
//! Runs only on Windows.
#![cfg(windows)]
use omg_core::{Index, ScanOptions, model::Entry, platform, scanner};
use std::{
    ffi::OsString,
    fs,
    os::windows::ffi::OsStringExt,
    path::Path,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64},
    },
};

fn scan(index: &mut Index, root: &Path) {
    let report = scanner::scan(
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
    )
    .unwrap();
    assert_eq!(report.state, "complete", "{report:?}");
}

fn all_entries(index: &Index) -> Vec<Entry> {
    index.entries(100_000, 0).unwrap()
}

fn entry_named<'a>(entries: &'a [Entry], relative: &str) -> Option<&'a Entry> {
    let wanted = relative.replace('\\', "/");
    entries.iter().find(|e| e.path == wanted.as_bytes())
}

/// Recursive counts and apparent bytes from `std::fs`, an oracle independent of the scanner.
fn oracle(root: &Path) -> (u64, u64, u64) {
    let (mut files, mut dirs, mut bytes) = (0, 0, 0);
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for item in fs::read_dir(&dir).unwrap() {
            let item = item.unwrap();
            let meta = fs::symlink_metadata(item.path()).unwrap();
            if meta.is_dir() && !meta.file_type().is_symlink() {
                dirs += 1;
                stack.push(item.path());
            } else if meta.is_file() {
                files += 1;
                bytes += meta.len();
            }
        }
    }
    (files, dirs, bytes)
}

/// A state directory only you can use, as `Index::open` requires (the Unix tests use mode 0700).
fn state() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    platform::windows_state::protect(dir.path()).unwrap();
    dir
}

#[test]
fn totals_match_an_independent_walk() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    fs::create_dir_all(root.join("alpha/beta")).unwrap();
    fs::create_dir(root.join("gamma")).unwrap();
    fs::write(root.join("alpha/one.bin"), vec![1u8; 5000]).unwrap();
    fs::write(root.join("alpha/beta/two.txt"), b"hello").unwrap();
    fs::write(root.join("gamma/three.dat"), vec![2u8; 123]).unwrap();
    let state = state();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, root);

    let (files, dirs, bytes) = oracle(root);
    let entries = all_entries(&index);
    let scanned_files = entries.iter().filter(|e| e.kind == "file").count() as u64;
    let scanned_dirs = entries.iter().filter(|e| e.kind == "directory").count() as u64;
    assert_eq!((scanned_files, scanned_dirs), (files, dirs));
    let apparent: u64 = entries
        .iter()
        .filter(|e| e.kind == "file")
        .map(|e| e.apparent)
        .sum();
    assert_eq!(apparent, bytes);
    let status = index.status().unwrap();
    assert_eq!(status.unique_apparent, bytes);
    assert!(entry_named(&entries, "alpha/beta/two.txt").is_some());
}

#[test]
fn junctions_are_recorded_but_never_followed() {
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), b"not part of the scan").unwrap();
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    fs::write(root.join("kept.txt"), b"kept").unwrap();
    let link = root.join("link");
    // mklink /J needs no administrator rights, unlike symbolic links.
    let made = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(outside.path())
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );

    let state = state();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, root);
    let entries = all_entries(&index);
    let junction = entry_named(&entries, "link").expect("junction is listed");
    assert_eq!(junction.kind, "symlink");
    assert_eq!(
        junction.excluded.as_deref(),
        Some("symlink/special entry not followed")
    );
    assert!(
        entries.iter().all(|e| !e.path.starts_with(&b"link/"[..])),
        "nothing below the junction is indexed"
    );
    assert!(entry_named(&entries, "kept.txt").is_some());
}

#[test]
fn hard_links_share_one_identity() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    fs::write(root.join("original.bin"), vec![9u8; 4096]).unwrap();
    fs::hard_link(root.join("original.bin"), root.join("alias.bin")).unwrap();
    let state = state();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, root);
    let entries = all_entries(&index);
    let original = entry_named(&entries, "original.bin").unwrap();
    let alias = entry_named(&entries, "alias.bin").unwrap();
    assert_eq!(original.identity, alias.identity);
}

/// Windows enumeration does not report link counts, so a hard-linked file shows up as two ordinary
/// files while walking. Folder and scan totals must still count its data once, under its first name.
#[test]
fn hard_linked_data_is_counted_once_in_folder_and_scan_totals() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    fs::create_dir(root.join("a")).unwrap();
    fs::create_dir(root.join("b")).unwrap();
    fs::write(root.join("a/data.bin"), vec![5u8; 40_000]).unwrap();
    fs::hard_link(root.join("a/data.bin"), root.join("b/alias.bin")).unwrap();
    fs::write(root.join("solo.bin"), vec![6u8; 1_000]).unwrap();
    let state = state();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, root);

    let whole = index.subtree(b"").unwrap().unwrap();
    assert_eq!(whole.files, 2, "two files, not three names");
    assert_eq!(whole.apparent, 41_000);
    assert_eq!(index.subtree(b"a").unwrap().unwrap().apparent, 40_000);
    assert_eq!(
        index.subtree(b"b").unwrap().unwrap().apparent,
        0,
        "the shared data is charged to its first name only"
    );
    assert_eq!(index.status().unwrap().unique_apparent, 41_000);
}

#[test]
fn paths_longer_than_max_path_are_scanned() {
    let home = tempfile::tempdir().unwrap();
    let mut deep = home.path().to_path_buf();
    for _ in 0..12 {
        deep.push("a-directory-with-a-fairly-long-name");
    }
    // Verbatim form lifts the MAX_PATH limit for creation.
    let verbatim = Path::new(r"\\?\").join(&deep);
    fs::create_dir_all(&verbatim).unwrap();
    fs::write(verbatim.join("deep.txt"), b"deep").unwrap();
    assert!(deep.join("deep.txt").as_os_str().len() > 260);

    let state = state();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, home.path());
    let entries = all_entries(&index);
    assert!(entries.iter().any(|e| e.path.ends_with(&b"/deep.txt"[..])));
}

#[test]
fn unicode_and_unpaired_surrogate_names_round_trip() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    fs::write(root.join("café 😀 報告.txt"), b"unicode").unwrap();
    // An unpaired surrogate is legal in an NTFS name but not in UTF-8; WTF-8 keeps it.
    let lone = OsString::from_wide(&[0x0062, 0xD800, 0x0063]);
    if fs::write(root.join(&lone), b"lone").is_err() {
        eprintln!("skipped: this volume refused an unpaired surrogate name");
        return;
    }
    let state = state();
    let mut index = Index::open(state.path()).unwrap();
    scan(&mut index, root);
    let names: Vec<OsString> = all_entries(&index)
        .iter()
        .map(|e| platform::path(&e.path).unwrap().into_os_string())
        .collect();
    assert!(names.contains(&OsString::from("café 😀 報告.txt")));
    assert!(names.contains(&lone));
}

#[test]
fn a_link_as_the_scan_root_is_refused() {
    let outside = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let link = home.path().join("root-link");
    let made = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(outside.path())
        .output()
        .unwrap();
    assert!(made.status.success());
    let state = state();
    let mut index = Index::open(state.path()).unwrap();
    let error = scanner::scan(
        &mut index,
        &ScanOptions {
            root: link,
            workers: 2,
            exclusions: vec![],
            full: true,
            publish_partial: false,
        },
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicU64::new(0)),
    )
    .unwrap_err();
    assert!(error.to_string().contains("link or mount point"), "{error}");
}

/// Permanent deletion on NTFS: the same safety cases as
/// the Linux suite in tests/cleanup.rs.
#[cfg(feature = "permanent-delete")]
mod deletion {
    use super::*;
    use omg_core::cleanup::DeleteReport;
    use std::os::windows::fs::OpenOptionsExt;

    /// A scratch folder with no Git repository above it. A home folder that is itself a repository
    /// (the owner's is) makes the repository rule refuse every plain folder below it, so such a run
    /// is skipped with a message instead of failing.
    fn sandbox() -> Option<tempfile::TempDir> {
        let dir = tempfile::tempdir().unwrap();
        if dir
            .path()
            .ancestors()
            .skip(1)
            .any(|ancestor| ancestor.join(".git").exists())
        {
            eprintln!(
                "skipped: {} is inside a Git repository; set TMP to a folder outside one",
                dir.path().display()
            );
            return None;
        }
        Some(dir)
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

    fn delete(index: &mut Index, ids: &[i64], home: &Path) -> DeleteReport {
        let plan = index.prepare_delete(ids, home).unwrap();
        index
            .delete_permanently(&plan, &plan.fingerprint.clone(), home)
            .unwrap()
    }

    fn junction(link: &Path, target: &Path) {
        let made = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .unwrap();
        assert!(
            made.status.success(),
            "{}",
            String::from_utf8_lossy(&made.stderr)
        );
    }

    #[test]
    fn confirmed_folder_and_file_are_deleted_including_read_only_contents() {
        let Some(dir) = sandbox() else { return };
        let h = dir.path();
        fs::create_dir_all(h.join("scratch/nested")).unwrap();
        fs::write(h.join("scratch/a.bin"), vec![1u8; 5000]).unwrap();
        fs::write(h.join("scratch/nested/b.txt"), b"b").unwrap();
        let read_only = h.join("scratch/nested/read-only.txt");
        fs::write(&read_only, b"ro").unwrap();
        let mut permissions = fs::metadata(&read_only).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&read_only, permissions).unwrap();
        fs::write(h.join("single.log"), b"log").unwrap();
        fs::write(h.join("keep.txt"), b"keep").unwrap();
        let state = state();
        let mut index = Index::open(state.path()).unwrap();
        scan(&mut index, h);
        index.mark(b"scratch", 4096, h).unwrap();
        index.mark(b"single.log", 3, h).unwrap();
        let ids = [id_of(&index, b"scratch"), id_of(&index, b"single.log")];
        let report = delete(&mut index, &ids, h);
        assert_eq!(report.deleted.len(), 2, "{report:?}");
        assert!(!h.join("scratch").exists());
        assert!(!h.join("single.log").exists());
        assert_eq!(fs::read(h.join("keep.txt")).unwrap(), b"keep");
        assert!(index.entry(b"scratch").unwrap().is_none());
        assert!(index.marked().unwrap().is_empty());
    }

    #[test]
    fn replaced_file_is_skipped_and_the_replacement_survives() {
        let Some(dir) = sandbox() else { return };
        let h = dir.path();
        fs::write(h.join("swap-me"), b"original").unwrap();
        let state = state();
        let mut index = Index::open(state.path()).unwrap();
        scan(&mut index, h);
        index.mark(b"swap-me", 8, h).unwrap();
        // Same name, new object. NTFS tunnelling may even restore the old creation time, so the
        // file id is what must catch this.
        fs::remove_file(h.join("swap-me")).unwrap();
        fs::write(h.join("swap-me"), b"new important data").unwrap();
        let id = id_of(&index, b"swap-me");
        let report = delete(&mut index, &[id], h);
        assert!(report.deleted.is_empty(), "{report:?}");
        assert!(report.skipped[0].1.contains("replaced"), "{report:?}");
        assert_eq!(fs::read(h.join("swap-me")).unwrap(), b"new important data");
    }

    #[test]
    fn junction_inside_is_removed_but_its_target_survives() {
        let Some(dir) = sandbox() else { return };
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.txt"), b"outside").unwrap();
        let h = dir.path();
        fs::create_dir(h.join("scratch")).unwrap();
        fs::write(h.join("scratch/a.bin"), b"data").unwrap();
        junction(&h.join("scratch").join("link"), outside.path());
        let state = state();
        let mut index = Index::open(state.path()).unwrap();
        scan(&mut index, h);
        index.mark(b"scratch", 4096, h).unwrap();
        let id = id_of(&index, b"scratch");
        let report = delete(&mut index, &[id], h);
        assert_eq!(report.deleted.len(), 1, "{report:?}");
        assert!(!h.join("scratch").exists());
        assert_eq!(
            fs::read(outside.path().join("secret.txt")).unwrap(),
            b"outside"
        );
    }

    #[test]
    fn folder_swapped_for_a_junction_never_leads_outside() {
        let Some(dir) = sandbox() else { return };
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.txt"), b"outside").unwrap();
        let h = dir.path().to_path_buf();
        fs::create_dir(h.join("scratch")).unwrap();
        fs::write(h.join("scratch/a.bin"), b"data").unwrap();
        let state = state();
        let mut index = Index::open(state.path()).unwrap();
        scan(&mut index, &h);
        index.mark(b"scratch", 4096, &h).unwrap();
        let plan = index
            .prepare_delete(&[id_of(&index, b"scratch")], &h)
            .unwrap();
        let report = index
            .delete_with_control(&plan, &plan.fingerprint, &h, None, |path| {
                if path == b"scratch" {
                    fs::remove_dir_all(h.join("scratch")).unwrap();
                    junction(&h.join("scratch"), outside.path());
                }
            })
            .unwrap();
        assert!(report.deleted.is_empty(), "{report:?}");
        assert!(report.skipped[0].1.contains("replaced"), "{report:?}");
        assert_eq!(
            fs::read(outside.path().join("secret.txt")).unwrap(),
            b"outside"
        );
    }

    #[test]
    fn protected_child_inserted_after_validation_stops_the_delete() {
        let Some(dir) = sandbox() else { return };
        let h = dir.path().to_path_buf();
        fs::create_dir(h.join("scratch")).unwrap();
        fs::write(h.join("scratch/a.bin"), b"data").unwrap();
        let state = state();
        let mut index = Index::open(state.path()).unwrap();
        scan(&mut index, &h);
        index.mark(b"scratch", 4096, &h).unwrap();
        let plan = index
            .prepare_delete(&[id_of(&index, b"scratch")], &h)
            .unwrap();
        let report = index
            .delete_with_control(&plan, &plan.fingerprint, &h, None, |path| {
                if path == b"scratch" {
                    fs::create_dir(h.join("scratch/.ssh")).unwrap();
                    fs::write(h.join("scratch/.ssh/id_ed25519"), b"key").unwrap();
                }
            })
            .unwrap();
        assert!(report.deleted.is_empty(), "{report:?}");
        assert!(report.skipped[0].1.contains("sensitive"), "{report:?}");
        assert_eq!(fs::read(h.join("scratch/.ssh/id_ed25519")).unwrap(), b"key");
        assert_eq!(fs::read(h.join("scratch/a.bin")).unwrap(), b"data");
    }

    #[test]
    fn a_new_database_after_the_single_folder_review_keeps_the_folder() {
        let Some(dir) = sandbox() else { return };
        let h = dir.path();
        fs::create_dir(h.join("scratch")).unwrap();
        fs::write(h.join("scratch/listed.pem"), b"key").unwrap();
        let state = state();
        let mut index = Index::open(state.path()).unwrap();
        scan(&mut index, h);
        index.mark(b"scratch", 4096, h).unwrap();
        let plan = index
            .prepare_delete_alone(id_of(&index, b"scratch"), h)
            .unwrap();
        fs::write(h.join("scratch/new.db"), b"data").unwrap();
        let report = index
            .delete_permanently(&plan, &plan.fingerprint, h)
            .unwrap();
        assert!(report.deleted.is_empty(), "{report:?}");
        assert!(report.skipped[0].1.contains("new.db"), "{report:?}");
        assert!(h.join("scratch/new.db").exists());
        assert!(h.join("scratch/listed.pem").exists());
    }

    #[test]
    fn file_held_open_without_delete_sharing_is_skipped() {
        let Some(dir) = sandbox() else { return };
        let h = dir.path();
        fs::write(h.join("busy.bin"), b"open elsewhere").unwrap();
        let state = state();
        let mut index = Index::open(state.path()).unwrap();
        scan(&mut index, h);
        index.mark(b"busy.bin", 14, h).unwrap();
        // Another program holds it and allows reading only (no delete sharing).
        let holder = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(h.join("busy.bin"))
            .unwrap();
        let id = id_of(&index, b"busy.bin");
        let report = delete(&mut index, &[id], h);
        drop(holder);
        assert!(report.deleted.is_empty(), "{report:?}");
        assert!(report.skipped[0].1.contains("in use"), "{report:?}");
        assert_eq!(fs::read(h.join("busy.bin")).unwrap(), b"open elsewhere");
    }

    #[test]
    fn removing_one_hard_link_name_keeps_the_data_and_flags_totals() {
        let Some(dir) = sandbox() else { return };
        let h = dir.path();
        fs::create_dir(h.join("scratch")).unwrap();
        fs::create_dir(h.join("keep")).unwrap();
        fs::write(h.join("keep/data.bin"), vec![7u8; 8192]).unwrap();
        fs::hard_link(h.join("keep/data.bin"), h.join("scratch/alias.bin")).unwrap();
        let state = state();
        let mut index = Index::open(state.path()).unwrap();
        scan(&mut index, h);
        index.mark(b"scratch", 8192, h).unwrap();
        let id = id_of(&index, b"scratch");
        let report = delete(&mut index, &[id], h);
        assert_eq!(report.deleted.len(), 1, "{report:?}");
        assert!(report.needs_reconcile, "{report:?}");
        assert_eq!(fs::read(h.join("keep/data.bin")).unwrap().len(), 8192);
    }

    /// Set a file's or folder's modification time (folders need backup semantics to be opened).
    fn age(path: &Path, past: std::time::SystemTime) {
        if path.is_dir() {
            for item in fs::read_dir(path).unwrap() {
                age(&item.unwrap().path(), past);
            }
        }
        const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        fs::OpenOptions::new()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
            .unwrap()
            .set_modified(past)
            .unwrap();
    }

    fn write_big(path: &Path, bytes: usize) {
        use std::io::Write;
        let mut file = fs::File::create(path).unwrap();
        let chunk = vec![7u8; 1 << 20];
        for _ in 0..bytes.div_ceil(chunk.len()) {
            file.write_all(&chunk).unwrap();
        }
    }

    #[test]
    fn appdata_is_listed_from_1_gib_and_added_to_omg_trash_and_deletable() {
        let Some(home) = sandbox() else { return };
        let h = home.path();
        let local = h.join("AppData").join("Local");
        let over_app_floor = (1 << 30) + (1 << 20);
        for app in ["OldApp", "RecentApp", "DatabaseApp"] {
            fs::create_dir_all(local.join(app)).unwrap();
            write_big(&local.join(app).join("blob"), over_app_floor);
        }
        let mid = vec![7u8; 60 << 20];
        for app in ["MidApp", "Microsoft"] {
            fs::create_dir_all(local.join(app)).unwrap();
            fs::write(local.join(app).join("blob"), &mid).unwrap();
        }
        fs::write(local.join("DatabaseApp").join("state.sqlite"), b"x").unwrap();
        fs::create_dir_all(h.join(".rustup").join("toolchains")).unwrap();
        fs::write(h.join(".rustup").join("toolchains").join("lib"), &mid).unwrap();
        let past = std::time::SystemTime::now() - std::time::Duration::from_secs(200 * 86_400);
        for old in ["OldApp", "MidApp", "Microsoft", "DatabaseApp"] {
            age(&local.join(old), past);
        }
        age(&h.join(".rustup"), past);
        let state = state();
        let mut index = Index::open(state.path()).unwrap();
        scan(&mut index, h);
        index.suggest(h).unwrap();
        let mut listed: Vec<Vec<u8>> = index
            .marked()
            .unwrap()
            .into_iter()
            .map(|m| m.path)
            .collect();
        listed.sort();
        assert_eq!(
            listed,
            vec![
                b".rustup".to_vec(),
                b"AppData/Local/DatabaseApp/blob".to_vec(),
                b"AppData/Local/OldApp".to_vec(),
                b"AppData/Local/RecentApp/blob".to_vec(),
            ],
            "a scan adds every finding that is not protected"
        );
        for item in index.marked().unwrap() {
            index.unmark(item.id).unwrap();
        }
        let apps: Vec<Vec<u8>> = index
            .findings_in(1000, 0, false, h)
            .unwrap()
            .into_iter()
            .filter(|f| f.rule.discovery == "unused_app_data")
            .map(|f| f.entry.path)
            .collect();
        assert_eq!(
            apps,
            vec![b"AppData/Local/OldApp".to_vec()],
            "small, recent and system folders and folders with a database inside are not listed"
        );
        index.mark(b"AppData/Local/OldApp", 1, h).unwrap();
        let id = id_of(&index, b"AppData/Local/OldApp");
        let report = delete(&mut index, &[id], h);
        assert_eq!(report.deleted.len(), 1, "{report:?}");
        assert!(!local.join("OldApp").exists());
        for kept in ["RecentApp", "MidApp", "Microsoft", "DatabaseApp"] {
            assert!(local.join(kept).exists(), "{kept} must stay");
        }
    }

    #[test]
    fn standard_windows_folders_are_refused_but_what_is_inside_is_judged() {
        use omg_core::cleanup::{Gate, gate};
        let Some(home) = sandbox() else { return };
        let h = home.path();
        for folder in [
            "AppData/Local/SomeApp",
            "AppData/Roaming/Code/User",
            "AppData/LocalLow",
            "Documents",
            "Desktop",
            "projects",
        ] {
            fs::create_dir_all(h.join(folder)).unwrap();
        }
        fs::write(h.join("AppData/Roaming/Code/User/settings.json"), b"{}").unwrap();
        fs::write(h.join("Documents/report.txt"), b"x").unwrap();
        fs::write(h.join("projects/notes.txt"), b"x").unwrap();
        let state = state();
        let mut index = Index::open(state.path()).unwrap();
        scan(&mut index, h);
        let entries = all_entries(&index);
        let gate_of = |path: &str| gate(h, h, entry_named(&entries, path).unwrap());
        for path in [
            "AppData",
            "AppData/Local",
            "AppData/LocalLow",
            "AppData/Roaming",
            "Documents",
            "Desktop",
        ] {
            let Gate::Denied(reason) = gate_of(path) else {
                panic!("{path} must be refused");
            };
            assert!(reason.contains("standard Windows folder"), "{reason}");
        }
        for path in [
            "AppData/Local/SomeApp",
            "AppData/Roaming/Code",
            "Documents/report.txt",
            "projects/notes.txt",
        ] {
            assert!(!matches!(gate_of(path), Gate::Denied(_)), "{path}");
        }
    }
}

/// The owner-only state directory (the Windows counterpart of the Unix 0700 check).
mod state_acl {
    use super::*;
    use std::ffi::OsStr;

    fn icacls(args: &[&OsStr]) -> String {
        let run = Command::new("icacls").args(args).output().unwrap();
        assert!(
            run.status.success(),
            "icacls {args:?}: {}{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        String::from_utf8_lossy(&run.stdout).into_owned()
    }

    #[test]
    fn directories_omg_creates_are_closed_to_other_users() {
        let base = tempfile::tempdir().unwrap();
        let fresh = base.path().join("first").join("second");
        drop(Index::open(&fresh).unwrap());
        platform::windows_state::verify_private(&fresh).unwrap();
        platform::windows_state::verify_private(&base.path().join("first")).unwrap();
        let listing = icacls(&[fresh.as_os_str()]);
        for other in ["Everyone", "BUILTIN\\Users", "Authenticated Users"] {
            assert!(
                !listing.contains(other),
                "{other} must not be listed:\n{listing}"
            );
        }
        assert!(listing.contains("NT AUTHORITY\\SYSTEM"), "{listing}");
    }

    #[test]
    fn a_directory_open_to_everyone_is_refused_and_diagnosis_does_not_repair_it() {
        let dir = tempfile::tempdir().unwrap();
        platform::windows_state::protect(dir.path()).unwrap();
        drop(Index::open(dir.path()).unwrap());

        icacls(&[
            dir.path().as_os_str(),
            OsStr::new("/grant"),
            OsStr::new("Everyone:(OI)(CI)R"),
        ]);
        let error = Index::open(dir.path())
            .err()
            .expect("open to everyone")
            .to_string();
        assert!(error.contains("other users"), "{error}");
        assert!(
            error.contains("icacls"),
            "the message says how to fix it: {error}"
        );
        assert!(omg_core::index::diagnose(dir.path()).is_err());
        assert!(
            icacls(&[dir.path().as_os_str()]).contains("Everyone"),
            "refusing must not change the access list"
        );

        icacls(&[
            dir.path().as_os_str(),
            OsStr::new("/remove"),
            OsStr::new("Everyone"),
        ]);
        drop(Index::open(dir.path()).unwrap());
    }
}
