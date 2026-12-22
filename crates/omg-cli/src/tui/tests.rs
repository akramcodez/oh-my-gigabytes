use super::*;
use omg_core::rollup::{Child, Totals};

fn draw(state: &AppState, width: u16, height: u16) -> String {
    let mut terminal =
        ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|f| {
            render(
                f,
                state,
                &theme::Theme {
                    mode: theme::Mode::Mono,
                    palette: theme::Palette::Dark,
                    paint: false,
                },
            )
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Rendering takes only `AppState`: there is no index to query, which keeps the UI fluid.
#[test]
fn every_view_renders_at_standard_sizes_without_an_index() {
    for (width, height) in [(50, 16), (64, 20), (80, 24), (120, 40)] {
        for tab in Tab::ALL {
            let state = AppState {
                tab,
                ..Default::default()
            };
            let text = draw(&state, width, height);
            assert!(text.contains("█▀█"), "banner at {width}x{height}");
            assert!(text.contains("quit"), "{} at {width}x{height}", tab.name());
        }
    }
    let small = draw(&AppState::default(), 40, 10);
    assert!(small.contains("too small"), "{small}");
    assert!(
        small.contains("50×16"),
        "the size to resize to must fit: {small}"
    );
}

#[test]
fn banner_is_full_when_wide_and_omg_when_narrow() {
    let wide = theme::banner(80);
    assert_eq!(wide[0].chars().count(), wide[1].chars().count());
    assert!(wide[0].chars().count() > 40);
    let narrow = theme::banner(20);
    assert!(narrow[0].chars().count() <= 20);
}

#[test]
fn small_terminals_drop_the_tagline_and_cut_lines_with_an_ellipsis() {
    let summary = || {
        let mut summary = summary_with_marked(b"/cache");
        summary.status.root = Some(b"/Users/someone/a/very/long/folder/name/that/goes/on".to_vec());
        summary.status.entries = 1_234_567;
        summary.status.unique_allocated = 123 << 30;
        summary.status.capacity = Some(1 << 40);
        summary.status.available = Some(1 << 39);
        Box::new(summary)
    };
    let labels = [
        "scan",
        "browse",
        "findings",
        "OMG Trash",
        "options",
        "up",
        "delete…",
        "details",
        "preview",
        "tier",
        "select",
        "delete selected…",
        "empty all…",
        "remove from list",
        "move",
        "remove line",
        "clear log…",
    ];
    for tab in Tab::ALL {
        let state = AppState {
            tab,
            now: 10,
            summary: Some(summary()),
            message: "Welcome to OMG: it finds it, explains it, and you decide. Press m.".into(),
            ..Default::default()
        };
        let narrow = draw(&state, 50, 16);
        let lines: Vec<&str> = narrow.lines().collect();
        assert!(!narrow.contains("find it"), "{narrow}");
        assert!(
            lines[3].contains("scanned") && lines[3].ends_with('│'),
            "{narrow}"
        );
        assert!(
            lines[4].contains("used of 1.00 TiB") && lines[4].ends_with('│'),
            "{narrow}"
        );
        assert!(lines[11].ends_with('…'), "{narrow}");
        let bar = lines[13].trim_end_matches('│').trim_end();
        assert!(labels.iter().any(|l| bar.ends_with(l)), "{narrow}");
        let wide = draw(&state, 120, 30);
        assert!(wide.contains("find it · explain it · you decide"), "{wide}");
        assert!(wide.contains("1.23M entries"), "{wide}");
        assert!(wide.contains("1 Overview"), "{wide}");
    }
}

#[test]
fn browse_shows_sizes_escapes_names_and_progress() {
    let hostile = Child {
        path: b"evil\x1b[31mname\n".to_vec(),
        kind: "directory".into(),
        allocated: 5 << 30,
        apparent: 5 << 30,
        files: 1200,
        dirs: 3,
        protected: 1,
        newest: 0,
        incomplete: false,
        excluded: false,
    };
    let mut state = AppState {
        tab: Tab::Browse,
        scan: Some(ScanView {
            progress: Arc::new(AtomicU64::new(500)),
            total: 1000,
            started: Instant::now(),
            finishing_since: None,
            label: "Counting bytes",
        }),
        ..Default::default()
    };
    state.dirs.insert(
        Vec::new(),
        DirView {
            children: vec![hostile],
            marks: vec![],
            total: Some(Totals {
                allocated: 6 << 30,
                ..Default::default()
            }),
        },
    );
    let text = draw(&state, 110, 30);
    assert!(text.contains("5.00 GiB"));
    assert!(
        !text.contains('\u{1b}'),
        "terminal escapes must not reach the screen"
    );
    assert!(text.contains("50%"));
}

/// A folder the scan could not read (permission, macOS privacy protection) must not look empty, and
/// one with an unreadable part must show its size as a lower bound.
#[test]
fn unreadable_folders_show_unknown_not_zero() {
    let folder = |name: &str, allocated: u64, files: u64, incomplete: bool| Child {
        path: name.as_bytes().to_vec(),
        kind: "directory".into(),
        allocated,
        apparent: allocated,
        files,
        dirs: 0,
        protected: 0,
        newest: 0,
        incomplete,
        excluded: false,
    };
    let mut state = AppState {
        tab: Tab::Browse,
        ..Default::default()
    };
    state.dirs.insert(
        Vec::new(),
        DirView {
            children: vec![
                folder("Library", 2 << 30, 900, true),
                // ext4 gives the folder itself 4 KiB; nothing inside was counted, so still unknown.
                folder("Documents", 4096, 0, true),
                folder("Movies", 0, 1, true),
                folder("empty", 0, 0, false),
                Child {
                    excluded: true,
                    ..folder(".ssh", 0, 0, false)
                },
            ],
            marks: vec![],
            total: None,
        },
    );
    let text = draw(&state, 110, 30);
    let line = |name: &str| {
        text.lines()
            .find(|l| l.contains(name))
            .unwrap_or_else(|| panic!("{name} missing:\n{text}"))
            .to_string()
    };
    assert!(line("Documents/").contains("unknown"), "{text}");
    assert!(line("Documents/").contains("unreadable"), "{text}");
    assert!(!line("Documents/").contains("0.00 B"), "{text}");
    assert!(line("Library/").contains("≥ 2.00 GiB"), "{text}");
    assert!(line("Library/").contains("incomplete"), "{text}");
    assert!(line("Movies/").contains("unknown"), "{text}");
    assert!(!line("Movies/").contains("≥"), "{text}");
    assert!(line("empty/").contains("0.00 B"), "{text}");
    assert!(line(".ssh/").contains("not scanned"), "{text}");
    assert!(!line(".ssh/").contains("0.00 B"), "{text}");
}

/// Inside a folder, rows show names and the path bar shows one crumb per folder. On Windows the
/// display form of a path uses backslashes, and both used to be split on `/` after that conversion,
/// so rows read `work\victim.bin` and the bar read `AppData\Local` (found by the ConPTY test).
#[test]
fn nested_folders_show_names_and_one_crumb_per_folder() {
    let file = |path: &str| Child {
        path: path.as_bytes().to_vec(),
        kind: "file".into(),
        allocated: 3 << 20,
        apparent: 3 << 20,
        files: 1,
        dirs: 0,
        protected: 0,
        newest: 0,
        incomplete: false,
        excluded: false,
    };
    let mut state = AppState {
        tab: Tab::Browse,
        dir: b"AppData/Local/uv".to_vec(),
        ..Default::default()
    };
    state.dirs.insert(
        b"AppData/Local/uv".to_vec(),
        DirView {
            children: vec![file("AppData/Local/uv/victim.bin")],
            marks: vec![],
            total: None,
        },
    );
    let text = draw(&state, 110, 30);
    assert!(text.contains("› AppData › Local › uv"), "{text}");
    let row = text
        .lines()
        .find(|l| l.contains("victim.bin"))
        .unwrap_or_else(|| panic!("row missing:\n{text}"));
    assert!(row.contains("  victim.bin"), "{row}");
    assert!(
        !row.contains("uv"),
        "the row shows the name, not the path: {row}"
    );
}

#[test]
fn delete_confirmation_defaults_to_cancel_and_shows_warnings() {
    let menu = Menu {
        page: Default::default(),
        title: "Delete permanently?".into(),
        body: vec![
            (
                "1 item(s) · ≈ 2.00 GiB · this cannot be undone".into(),
                Tone::Danger,
            ),
            ("⚠ inside the Git repository at /home/x".into(), Tone::Warn),
        ],
        choices: vec![
            Choice {
                label: "Cancel".into(),
                key: None,
                action: Action::CancelPlan {
                    ids: vec![],
                    fingerprint: String::new(),
                },
                tone: Tone::Normal,
            },
            Choice {
                label: "Yes, delete permanently".into(),
                key: None,
                action: Action::CancelPlan {
                    ids: vec![],
                    fingerprint: String::new(),
                },
                tone: Tone::Danger,
            },
        ],
        cursor: 0,
        tone: Tone::Danger,
    };
    let state = AppState {
        menu: Some(menu),
        ..Default::default()
    };
    let text = draw(&state, 100, 30);
    assert!(
        text.contains("❯ 1. Cancel"),
        "cancel is the default choice:\n{text}"
    );
    assert!(text.contains("2. Yes, delete permanently"));
    assert!(text.contains("cannot be undone") && text.contains("Git repository"));
}

#[test]
fn wrapped_dialog_lines_keep_their_margin() {
    let long = "OMG will permanently delete items that have been in OMG Trash for 7 days, in the \
                background, without asking each time, and checks each one again first.";
    let state = AppState {
        menu: Some(Menu {
            page: Default::default(),
            title: "Allow auto delete?".into(),
            body: vec![(long.into(), Tone::Normal)],
            choices: vec![Choice {
                label: "Cancel".into(),
                key: None,
                action: Action::CancelPlan {
                    ids: vec![],
                    fingerprint: String::new(),
                },
                tone: Tone::Normal,
            }],
            cursor: 0,
            tone: Tone::Normal,
        }),
        ..Default::default()
    };
    let text = draw(&state, 100, 30);
    let body: Vec<&str> = text
        .lines()
        .filter(|row| {
            ["OMG will", "background", "checks each"]
                .iter()
                .any(|w| row.contains(w))
        })
        .collect();
    assert!(body.len() >= 2, "the text wraps:\n{text}");
    for row in body {
        let inside = row.split('│').nth(1).unwrap_or_default();
        assert!(
            inside.starts_with(' ') && !inside.starts_with("  "),
            "{row}"
        );
    }
}

#[test]
fn helpers_format_humanly() {
    assert_eq!(theme::count(1_234_567), "1,234,567");
    assert_eq!(theme::short_count(1_650_000), "1.65M");
    assert_eq!(theme::files_label(1), "1 file");
    assert_eq!(theme::files_label(0), "0 files");
    assert_eq!(theme::ago(1000, Some(1000 - 180)), "3m ago");
    assert_eq!(theme::bar(0.5, 4), "██  ");
    assert_eq!(theme::clean(b"a\x1bb"), "a\\u{1b}b");
}

#[test]
fn overview_explains_that_shared_extents_are_not_freed_space() {
    let state = AppState {
        summary: Some(Box::new(summary_with_marked(b"/cache"))),
        ..Default::default()
    };
    let text = draw(&state, 120, 30);
    assert!(text.contains("Shared clone and snapshot space not counted"));
}

/// `cargo test -p omg-cli preview_screens -- --ignored --nocapture` prints sample screens.
#[test]
#[ignore]
fn preview_screens() {
    let child = |name: &str, gib: f64, files: u64, protected: u64| Child {
        path: name.as_bytes().to_vec(),
        kind: "directory".into(),
        allocated: (gib * (1u64 << 30) as f64) as u64,
        apparent: 0,
        files,
        dirs: 2,
        protected,
        newest: 0,
        incomplete: false,
        excluded: false,
    };
    let mut state = AppState {
        now: 10_000,
        message: "Welcome to OMG".into(),
        ..Default::default()
    };
    state.dirs.insert(
        Vec::new(),
        DirView {
            children: vec![
                child(".cache", 22.4, 480_000, 0),
                child("projects", 14.1, 90_000, 3),
                child("Downloads", 3.4, 120, 0),
            ],
            marks: vec![],
            total: None,
        },
    );
    for tab in [Tab::Overview, Tab::Browse] {
        state.tab = tab;
        println!("{}\n", draw(&state, 100, 26));
    }
}

#[test]
fn paths_saved_in_omg_trash_are_red_and_underlined() {
    use ratatui::style::Modifier;
    let child = |path: &str| Child {
        path: path.as_bytes().to_vec(),
        kind: "directory".into(),
        allocated: 1 << 30,
        apparent: 0,
        files: 1,
        dirs: 0,
        protected: 0,
        newest: 0,
        incomplete: false,
        excluded: false,
    };
    let mut state = AppState {
        tab: Tab::Browse,
        ..Default::default()
    };
    state.dirs.insert(
        Vec::new(),
        DirView {
            children: vec![child("saved-dir"), child("plain-dir")],
            marks: vec![],
            total: None,
        },
    );
    state.summary = Some(Box::new(summary_with_marked(b"saved-dir")));
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
    terminal
        .draw(|f| {
            render(
                f,
                &state,
                &theme::Theme {
                    mode: theme::Mode::TrueColor,
                    palette: theme::Palette::Dark,
                    paint: false,
                },
            )
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let styled = |needle: &str| -> (bool, bool) {
        for y in 0..30u16 {
            let row: String = (0..100u16)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect();
            if let Some(at) = row.find(needle) {
                let col = row[..at].chars().count() as u16;
                let cell = &buffer[(col, y)];
                return (
                    cell.fg == ratatui::style::Color::Rgb(255, 107, 87),
                    cell.modifier.contains(Modifier::UNDERLINED),
                );
            }
        }
        panic!("{needle} not drawn");
    };
    assert_eq!(
        styled("saved-dir"),
        (true, true),
        "saved path is red + underlined"
    );
    assert_eq!(
        styled("plain-dir"),
        (false, false),
        "other rows are untouched"
    );
}

fn summary_with_marked(path: &[u8]) -> worker::Summary {
    worker::Summary {
        status: omg_core::Status {
            root: Some(b"/".to_vec()),
            last_successful: Some(1),
            last_report: None,
            entries: 1,
            index_bytes: 0,
            unique_apparent: 0,
            unique_allocated: 0,
            capacity: None,
            available: None,
            volume_sample_at: None,
            scope_note: String::new(),
        },
        rollups: true,
        findings: vec![],
        top: vec![],
        marked: vec![omg_core::cleanup::Marked {
            id: 1,
            path: path.to_vec(),
            identity: "1:1".into(),
            kind: "directory".into(),
            allocated: 1,
            added: 0,
            warning: None,
            birth: None,
            source: "user".into(),
            hold: false,
            added_bytes: 1,
        }],
        trend_delta: None,
        root: None,
        home: None,
        auto_trash: true,
        theme: "auto",
        volume: None,
        freed: 0,
        grew: vec![],
        deleted: vec![],
        auto: Default::default(),
    }
}

#[test]
fn deleted_log_lists_date_size_and_escaped_path() {
    let mut summary = summary_with_marked(b"x");
    summary.deleted = vec![
        omg_core::index::DeletedRecord {
            id: 0,
            at: 1_763_164_800,
            source: "files".into(),
            path: b"/home/u/evil\x1b[31mcache".to_vec(),
            bytes: 3 * 1024 * 1024,
        },
        omg_core::index::DeletedRecord {
            id: 0,
            at: 1_763_164_800,
            source: "docker".into(),
            path: b"build cache: abc".to_vec(),
            bytes: 1024,
        },
    ];
    let state = AppState {
        tab: Tab::Deleted,
        now: 1_763_164_800 + 2 * 86_400,
        summary: Some(Box::new(summary)),
        ..Default::default()
    };
    let text = draw(&state, 120, 30);
    assert!(text.contains("2 deleted"), "{text}");
    assert!(text.contains("2025-11-15"), "{text}");
    assert!(text.contains("2d ago"), "{text}");
    assert!(text.contains("3.00 MiB"), "{text}");
    assert!(text.contains("Docker build cache: abc"), "{text}");
    assert!(text.contains("kept 20 days"), "{text}");
    assert!(!text.contains('\x1b'), "terminal escapes are shown escaped");
}

#[test]
fn key_five_opens_the_deleted_log() {
    let (mut app, _rx) = test_app();
    app.handle_key(event::KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE))
        .unwrap();
    assert_eq!(app.state.tab, Tab::Deleted);
}

#[test]
fn capital_u_asks_then_clears_the_trash_list_or_the_deleted_log() {
    let key = |c| event::KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    let down = event::KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
    let choose = event::KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    let (mut app, rx) = test_app();
    let mut summary = summary_with_marked(b"x");
    summary.deleted = [7, 8]
        .map(|id| omg_core::index::DeletedRecord {
            id,
            at: 1,
            source: "files".into(),
            path: format!("/home/u/target{id}").into_bytes(),
            bytes: 1,
        })
        .to_vec();
    app.state.summary = Some(Box::new(summary));

    app.state.tab = Tab::Trash;
    app.handle_key(key('U')).unwrap();
    assert!(
        rx.try_iter().next().is_none(),
        "nothing happens before the answer"
    );
    let menu = app.state.menu.as_ref().expect("asks first");
    assert!(menu.title.contains("Remove everything"));
    app.handle_key(down).unwrap();
    app.handle_key(choose).unwrap();
    assert!(
        rx.try_iter()
            .any(|r| matches!(r, Request::Unmark(ids) if ids == vec![1]))
    );

    app.state.tab = Tab::Deleted;
    app.state.cursor = 0;
    app.handle_key(key('u')).unwrap();
    assert!(
        rx.try_iter()
            .any(|r| matches!(r, Request::ForgetDeleted(Some(ids)) if ids == vec![7]))
    );
    let left = |app: &App| app.state.summary.as_ref().unwrap().deleted.len();
    assert_eq!(
        left(&app),
        1,
        "the line leaves the list before the worker replies"
    );
    app.handle_key(key('U')).unwrap();
    assert!(
        app.state
            .menu
            .as_ref()
            .unwrap()
            .title
            .contains("Clear the deleted log")
    );
    app.handle_key(down).unwrap();
    app.handle_key(choose).unwrap();
    assert!(
        rx.try_iter()
            .any(|r| matches!(r, Request::ForgetDeleted(None)))
    );
    assert_eq!(left(&app), 0);
}

fn test_app() -> (App, std::sync::mpsc::Receiver<Request>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let app = App {
        state: AppState::default(),
        tx,
        cancel: Arc::new(AtomicBool::new(false)),
        job: None,
        state_path: std::path::PathBuf::new(),
        updater: crate::update::Updater::fixed(crate::update::Snapshot {
            state: crate::update::State::Off,
            latest: None,
            automatic: false,
            command: String::new(),
        }),
    };
    (app, rx)
}

fn running(progress: u64) -> Response {
    Response::Running {
        scan: Some(omg_core::index::RunningScan {
            started: omg_core::now() - 30,
            progress,
            estimated_total: 1000,
            finishing: false,
            phase_at: None,
        }),
        locked: true,
    }
}

/// A held scan lock with no scan behind it is housekeeping (pruning old scans). It used to be
/// reported as "Another omg scan is running" with no progress, and polling stopped.
#[test]
fn a_held_lock_without_a_scan_is_waiting_not_another_scan() {
    let (mut app, _rx) = test_app();
    app.state.watching = true;
    app.state.pending_scan = Some(false);
    app.on_response(Response::Running {
        scan: None,
        locked: true,
    });
    assert!(app.state.waiting.is_some());
    assert!(app.state.other.is_none());
    assert!(app.state.watching, "keeps polling until the lock is free");
    let text = draw(&app.state, 140, 30);
    assert!(text.contains("Waiting for another omg task"), "{text}");
    assert!(text.contains("cleaning up"), "{text}");
    assert!(text.contains("your scan starts after"), "{text}");
    assert!(!text.contains("Another omg scan is running"), "{text}");
}

#[test]
fn waiting_ends_when_the_lock_is_free_and_says_so() {
    let (mut app, _rx) = test_app();
    app.on_response(Response::Running {
        scan: None,
        locked: true,
    });
    app.on_response(Response::Running {
        scan: None,
        locked: false,
    });
    assert!(app.state.waiting.is_none());
    assert!(!app.state.watching);
    assert_eq!(app.state.message, "Housekeeping finished.");
}

#[test]
fn another_real_scan_still_shows_progress_and_ends_cleanly() {
    let (mut app, rx) = test_app();
    app.state.watching = true;
    // The user asked for a scan while another process was scanning: theirs makes ours redundant.
    app.state.pending_scan = Some(true);
    app.on_response(running(500));
    assert!(app.state.waiting.is_none());
    let text = draw(&app.state, 140, 30);
    assert!(text.contains("Another omg scan is running"), "{text}");
    assert!(text.contains("50%"), "{text}");
    app.on_response(Response::Running {
        scan: None,
        locked: false,
    });
    assert!(app.state.other.is_none());
    assert!(
        app.state.pending_scan.is_none(),
        "no second scan is started"
    );
    assert!(app.job.is_none() && app.state.scan.is_none());
    assert_eq!(app.state.message, "Other scan finished.");
    // It asks the worker to reload the published results.
    assert!(rx.try_iter().any(|r| matches!(r, Request::Summary)));
}

#[test]
fn escape_cancels_a_scan_that_is_waiting_for_the_lock() {
    let (mut app, _rx) = test_app();
    app.state.pending_scan = Some(false);
    let key = event::KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
    assert!(!app.handle_key(key).unwrap());
    assert!(app.state.pending_scan.is_none());
    assert_eq!(app.state.message, "Cancelled the waiting scan.");
}

fn plan_of(
    items: Vec<omg_core::cleanup::Marked>,
    denied: Vec<(Vec<u8>, String)>,
    keepable: Vec<i64>,
) -> DeletePlan {
    DeletePlan {
        fingerprint: "fingerprint".into(),
        items,
        denied,
        estimated: 9 << 30,
        created: 0,
        keepable,
        requested: vec![],
        alone: vec![],
        with_protected: false,
        protected: vec![],
    }
}

fn piece(id: i64, path: &str) -> omg_core::cleanup::Marked {
    omg_core::cleanup::Marked {
        id,
        path: path.as_bytes().to_vec(),
        identity: "1:1".into(),
        kind: "directory".into(),
        allocated: 1 << 20,
        added: 0,
        warning: None,
        birth: Some("1".into()),
        source: "keep-protected".into(),
        hold: false,
        added_bytes: 1 << 20,
    }
}

/// Esc at "Are you sure?" used to send Unmark and DiscardPlan separately; the worker's reply to the
/// Unmark ("Removed from OMG Trash.") arrived after, and replaced, "Cancelled. Nothing was deleted."
/// Now one request carries both, and the worker's only reply is the cancel message.
#[cfg(feature = "permanent-delete")]
#[test]
fn escape_at_the_question_cancels_in_one_request_and_keeps_its_message() {
    let (mut app, rx) = test_app();
    app.confirm_delete(
        plan_of(vec![piece(7, "work/victim.bin")], vec![], vec![]),
        vec![7],
    );
    assert_eq!(
        app.state.menu.as_ref().map(|m| m.title.as_str()),
        Some("Are you sure?")
    );
    app.handle_key(event::KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE))
        .unwrap();
    assert!(app.state.menu.is_none());
    assert_eq!(app.state.message, "Cancelled. Nothing was deleted.");
    let sent: Vec<Request> = rx.try_iter().collect();
    assert_eq!(sent.len(), 1, "one request, so no second reply can follow");
    assert!(matches!(
        &sent[0],
        Request::CancelPlan { fingerprint, undo } if fingerprint == "fingerprint" && undo == &[7]
    ));
}

/// A cache folder with a protected item inside used to look like "1 item" and was then skipped
/// after the user confirmed. Now the dialog says it cannot go whole and offers the alternative.
#[cfg(feature = "permanent-delete")]
#[test]
fn a_folder_that_cannot_go_whole_offers_deleting_around_its_protected_items() {
    let (mut app, rx) = test_app();
    let plan = plan_of(
        vec![],
        vec![(
            b".cache/uv".to_vec(),
            "contains 2 protected item(s), for example a/credentials; it cannot be deleted whole, but everything else in it can".into(),
        )],
        vec![7],
    );
    app.confirm_delete(plan, vec![7]);
    let menu = app.state.menu.as_ref().unwrap();
    assert_eq!(menu.title, "Cannot delete this whole");
    let labels: Vec<&str> = menu.choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(
        labels,
        ["Cancel", "Delete all but protected…"],
        "no plain 'Yes' for something that cannot go whole"
    );
    assert!(menu.body[0].0.contains("has protected items inside"));
    // Choosing it discards the first plan and asks for the plan around the protected items.
    app.handle_key(event::KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE))
        .unwrap();
    let sent: Vec<Request> = rx.try_iter().collect();
    if !super::delete_available() {
        // The analysis-only build refuses the choice.
        assert!(sent.is_empty(), "{} request(s) sent", sent.len());
        assert_eq!(app.state.message, "Delete isn't supported here.");
        return;
    }
    assert!(matches!(&sent[0], Request::DiscardPlan(f) if f == "fingerprint"));
    assert!(matches!(
        &sent[1],
        Request::PrepareDeleteKeeping { ids, undo } if ids == &[7] && undo == &[7]
    ));
}

#[test]
fn the_plan_around_protected_items_says_what_stays_and_asks_again() {
    let (mut app, _rx) = test_app();
    let plan = plan_of(
        vec![
            piece(-1, ".cache/uv/archive-v0/aaa"),
            piece(-2, ".cache/uv/archive-v0/ccc"),
        ],
        vec![
            (
                b".cache/uv/archive-v0/bbb/credentials".to_vec(),
                "kept: protected name (credentials)".into(),
            ),
            (
                b".cache/uv/archive-v0/ddd/credentials".to_vec(),
                "kept: protected name (credentials)".into(),
            ),
        ],
        vec![],
    );
    app.confirm_delete(plan, vec![7]);
    let menu = app.state.menu.as_ref().unwrap();
    assert_eq!(menu.title, "Are you sure?");
    let body: String = menu
        .body
        .iter()
        .map(|(l, _)| l.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(body.contains("2 item(s)"), "{body}");
    assert!(body.contains("keeps 2 protected item(s)"), "{body}");
    assert!(
        !body.contains("skipped"),
        "kept items are not reported as skipped: {body}"
    );
    let labels: Vec<&str> = menu.choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Cancel", "Yes, delete permanently"]);
    // Cancelling takes back what the review added to OMG Trash.
    assert!(matches!(
        &menu.choices[0].action,
        Action::CancelPlan { ids, .. } if ids == &[7]
    ));
}

/// Long lines in a dialog wrap. The choices used to sit below the wrapped text inside a box sized
/// for unwrapped lines, so the last ones (including "Yes, delete permanently") were cut off.
#[test]
fn long_dialog_text_never_hides_the_choices() {
    let long = "contains 12 protected item(s), for example home/akram/.cache/uv/archive-v0/GG2Qi2KfBlMub8_qySeOD/docker/credentials; it cannot be deleted whole, but everything else in it can";
    for (width, height) in [(80u16, 24u16), (100, 30), (140, 40), (60, 20)] {
        let state = AppState {
            menu: Some(Menu {
                page: Default::default(),
                title: "Cannot delete this whole".into(),
                body: vec![
                    (
                        "this cannot be deleted whole: protected items are inside".into(),
                        Tone::Warn,
                    ),
                    (format!("skipped .cache/uv: {long}"), Tone::Warn),
                    (
                        format!("keeping 12 protected item(s) in place, for example {long}"),
                        Tone::Warn,
                    ),
                ],
                choices: vec![
                    Choice {
                        label: "Cancel".into(),
                        key: None,
                        action: Action::Help,
                        tone: Tone::Normal,
                    },
                    Choice {
                        label: "Yes, delete permanently".into(),
                        key: None,
                        action: Action::Help,
                        tone: Tone::Danger,
                    },
                    Choice {
                        label: "Delete everything except the protected items…".into(),
                        key: None,
                        action: Action::Help,
                        tone: Tone::Danger,
                    },
                ],
                cursor: 0,
                tone: Tone::Danger,
            }),
            ..Default::default()
        };
        let text = draw(&state, width, height);
        for label in [
            "1. Cancel",
            "2. Yes, delete permanently",
            "3. Delete everything except",
        ] {
            assert!(
                text.contains(label),
                "{label} is hidden at {width}x{height}:\n{text}"
            );
        }
    }
}

#[test]
fn the_result_says_protected_items_were_kept_not_that_they_failed() {
    let (mut app, _rx) = test_app();
    app.on_response(Response::Deleted(Box::new(
        omg_core::cleanup::DeleteReport {
            deleted: vec![b"a".to_vec(), b"b".to_vec()],
            skipped: vec![
                (
                    b"c/credentials".to_vec(),
                    "kept: protected name (credentials)".into(),
                ),
                (b"d".to_vec(), "changed since the review".into()),
            ],
            ..Default::default()
        },
    )));
    let message = &app.state.message;
    assert!(message.contains("Deleted 2 item(s)"), "{message}");
    assert!(
        message.contains("kept 1 protected item(s) in place"),
        "{message}"
    );
    assert!(
        message.contains("1 skipped: changed since the review"),
        "{message}"
    );
    assert!(!message.contains("skipped: kept"), "{message}");
}

#[test]
fn a_new_disk_reading_replaces_the_gauge_and_a_failed_one_keeps_it() {
    let (mut app, _rx) = test_app();
    let mut summary = summary_with_marked(b"a");
    summary.volume = Some((1000 << 30, 100 << 30));
    app.state.summary = Some(Box::new(summary));
    let volume = |app: &App| app.state.summary.as_ref().and_then(|s| s.volume);

    app.on_response(Response::Volume(Some((1000 << 30, 90 << 30))));
    assert_eq!(volume(&app), Some((1000 << 30, 90 << 30)));
    app.on_response(Response::Volume(None));
    assert_eq!(volume(&app), Some((1000 << 30, 90 << 30)));
}

#[test]
fn a_disk_reading_that_looks_the_same_does_not_count_as_a_change() {
    let gib = 1u64 << 30;
    assert!(same_disk(
        Some((gib * 900, gib * 90)),
        Some((gib * 900, gib * 90 + 1))
    ));
    assert!(!same_disk(
        Some((gib * 900, gib * 90)),
        Some((gib * 900, gib * 89))
    ));
    assert!(!same_disk(None, Some((gib * 900, gib * 90))));
}

#[test]
fn the_result_explains_when_less_space_came_back_than_shown() {
    let mib = 1u64 << 20;
    let held = space_note(1000 * mib, Some(0));
    assert!(held.contains("shared space"), "{held}");
    assert!(space_note(1000 * mib, Some(-5)).contains("shared space"));
    assert_eq!(space_note(1000 * mib, Some(900 * (1 << 20))), "");
    // Unknown is not zero, and a small delete is lost in the disk's normal changes.
    assert_eq!(space_note(1000 * mib, None), "");
    assert_eq!(space_note(mib / 2, Some(0)), "");
}

#[test]
fn lists_scroll_with_a_margin_and_stop_at_the_end() {
    let mut state = AppState::default();
    let start = |state: &mut AppState, cursor| {
        state.cursor = cursor;
        render::scroll_start(state, 100, 20)
    };
    // Moving down: the view starts scrolling 5 rows before the bottom edge.
    assert_eq!(start(&mut state, 14), 0);
    assert_eq!(start(&mut state, 15), 1);
    assert_eq!(start(&mut state, 40), 26);
    // Moving up inside the view does not scroll until 5 rows from the top.
    assert_eq!(start(&mut state, 31), 26);
    assert_eq!(start(&mut state, 30), 25);
    // At the end the view stops, so the last rows are reachable without blank space.
    assert_eq!(start(&mut state, 97), 80);
    assert_eq!(start(&mut state, 99), 80);
    // A short list never scrolls.
    state.cursor = 3;
    assert_eq!(render::scroll_start(&state, 4, 20), 0);
}

#[test]
fn background_reply_picks_the_palette() {
    use theme::{Palette, parse_background};
    assert_eq!(
        parse_background(b"\x1b]11;rgb:ffff/ffff/ffff\x1b\\\x1b[?62;22c"),
        Some(Palette::Light)
    );
    assert_eq!(
        parse_background(b"\x1b]11;rgb:1e1e/1e1e/2e2e\x07"),
        Some(Palette::Dark)
    );
    assert_eq!(
        parse_background(b"\x1b]11;rgb:f4/f2/ec\x07"),
        Some(Palette::Light)
    );
    assert_eq!(parse_background(b"\x1b[?62;22c"), None);
    assert_eq!(parse_background(b"\x1b]11;rgb:zz/00/00\x07"), None);
}

#[test]
fn theme_cycles_and_a_chosen_light_theme_paints_the_screen() {
    assert_eq!(next_theme("auto"), "dark");
    assert_eq!(next_theme("dark"), "light");
    assert_eq!(next_theme("light"), "auto");
    let light = theme::Theme::resolve(theme::Mode::TrueColor, "light", theme::Palette::Dark);
    assert_eq!(light.palette, theme::Palette::Light);
    assert!(light.base().is_some());
    let auto = theme::Theme::resolve(theme::Mode::TrueColor, "auto", theme::Palette::Light);
    assert_eq!(auto.palette, theme::Palette::Light);
    assert!(
        auto.base().is_none(),
        "auto keeps the terminal's own background"
    );
    let basic = theme::Theme::resolve(theme::Mode::Basic, "light", theme::Palette::Dark);
    assert!(
        basic.base().is_none(),
        "only true colour paints a background"
    );

    let state = AppState::default();
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
    terminal.draw(|f| render(f, &state, &light)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    assert_eq!(
        buffer[(0, 29)].bg,
        ratatui::style::Color::Rgb(244, 242, 236)
    );
    assert_eq!(
        buffer[(99, 0)].bg,
        ratatui::style::Color::Rgb(244, 242, 236)
    );
}

#[test]
fn scan_muncher_leaves_a_quiet_trail_with_rare_blinks() {
    use theme::Munch;
    let cells = theme::muncher(0.5, 12, 7);
    assert_eq!(cells.len(), 12);
    assert!(matches!(cells[6], Munch::Head(_)));
    assert!(matches!(cells[5], Munch::Spark(_)) && matches!(cells[3], Munch::Spark(_)));
    assert!(cells[7..].iter().all(|c| matches!(c, Munch::Ahead(_))));
    assert!([0, 1, 2, 4].iter().all(|&i| cells[i] == Munch::Eaten));
    assert!(matches!(theme::muncher(0.0, 12, 0)[0], Munch::Head(_)));
    assert!(matches!(theme::muncher(1.0, 12, 0)[11], Munch::Head(_)));

    let mut blinking = 0;
    for tick in 0..2000 {
        let cells = theme::muncher(0.9, 12, tick);
        let blinks: Vec<usize> = (0..12).filter(|&i| cells[i] == Munch::Blink).collect();
        assert!(blinks.len() <= 1);
        if let Some(&i) = blinks.first() {
            assert!(tick % 20 < 3 && i + 4 <= 10, "blink {i} at tick {tick}");
            blinking += 1;
        }
    }
    assert_eq!(blinking, 300, "one dot for 300 ms of every two seconds");
}

#[test]
fn scan_keeps_one_label_for_the_whole_run() {
    assert!(theme::SCAN_LABELS.contains(&theme::scan_label()));
    let state = AppState {
        tab: Tab::Browse,
        scan: Some(ScanView {
            progress: Arc::new(AtomicU64::new(500)),
            total: 1000,
            started: Instant::now() - Duration::from_secs(30),
            finishing_since: None,
            label: "Tallying space",
        }),
        ..Default::default()
    };
    let text = draw(&state, 140, 30);
    assert!(text.contains("Tallying space ") && !text.contains("Tallying space…"));
    assert!(text.contains('ᗧ') || text.contains('●'), "{text}");
}

#[test]
fn browse_up_restores_cursor() {
    let view = |names: &[&str]| DirView {
        children: names
            .iter()
            .map(|p| Child {
                path: p.as_bytes().to_vec(),
                kind: "directory".into(),
                allocated: 1 << 20,
                apparent: 1 << 20,
                files: 1,
                dirs: 0,
                protected: 0,
                newest: 0,
                incomplete: false,
                excluded: false,
            })
            .collect(),
        marks: vec![],
        total: None,
    };
    let (mut app, _rx) = test_app();
    app.state.tab = Tab::Browse;
    app.state
        .dirs
        .insert(Vec::new(), view(&["Android", "dotslash", "Steam"]));
    app.state
        .dirs
        .insert(b"dotslash".to_vec(), view(&["dotslash/a", "dotslash/b"]));
    app.state
        .dirs
        .insert(b"dotslash/b".to_vec(), view(&["dotslash/b/deep"]));

    let enter = event::KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    let back = event::KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE);

    app.state.cursor = 1;
    app.state.scroll.set(1);
    app.handle_key(enter).unwrap();
    assert_eq!(
        (
            app.state.dir.as_slice(),
            app.state.cursor,
            app.state.scroll.get()
        ),
        (b"dotslash".as_slice(), 0, 0)
    );

    app.state.cursor = 1;
    app.handle_key(enter).unwrap();
    app.handle_key(back).unwrap();
    assert_eq!(
        (app.state.dir.as_slice(), app.state.cursor),
        (b"dotslash".as_slice(), 1)
    );

    // Also test restoring by path after cache clear when `dotslash` shifts index.
    app.on_response(Response::Deleted(Box::default()));
    app.handle_key(back).unwrap();
    assert_eq!(app.state.dir, b"");
    app.on_response(Response::Dir {
        path: Vec::new(),
        children: view(&["Android", "Steam", "dotslash"]).children,
        marks: vec![],
        total: None,
    });
    assert_eq!((app.state.cursor, app.state.scroll.get()), (2, 1));
}

#[test]
fn skipped_items_say_why_and_how_to_delete_them() {
    let one = (b"beta2".to_vec(), "contains 1 protected file(s) (x), for example beta2/k.pem; delete this folder on its own to remove it with them".to_string());
    let two = (b"rc".to_vec(), one.1.clone());
    assert_eq!(
        super::skipped_note(&[&one]),
        format!(" · 1 skipped: {}", one.1)
    );
    assert!(super::skipped_note(&[&one, &two]).contains(
        "2 skipped: they hold key, credential or database files; delete each folder on its own"
    ));
    let other = (b"x".to_vec(), "replaced since review".to_string());
    assert!(
        super::skipped_note(&[&other, &one])
            .contains("2 skipped, for example: replaced since review")
    );
}

/// A folder holding key or database files was planned and then skipped. Now its review offers a
/// delete on its own, and that plan lists the protected files before the last question.
#[cfg(feature = "permanent-delete")]
#[test]
fn a_folder_with_protected_files_offers_a_delete_on_its_own_and_lists_them() {
    let (mut app, rx) = test_app();
    let mut plan = plan_of(
        vec![],
        vec![(
            b"omg-release/beta2".to_vec(),
            "contains 1 protected file(s) (database, disk image, credential or active download), for example omg-release/beta2/signed/release-public.pem; delete this folder on its own to remove it with them".into(),
        )],
        vec![],
    );
    plan.alone = vec![7];
    plan.requested = vec![7];
    app.confirm_delete(plan, vec![7]);
    let menu = app.state.menu.as_ref().unwrap();
    assert_eq!(menu.title, "Protected files inside");
    let labels: Vec<&str> = menu.choices.iter().map(|c| c.label.as_str()).collect();
    assert!(
        labels.contains(&"Delete it with the protected files…"),
        "{labels:?}"
    );
    let pick = labels
        .iter()
        .position(|l| l.starts_with("Delete it with"))
        .unwrap()
        + 1;
    app.handle_key(event::KeyEvent::new(
        KeyCode::Char(char::from_digit(pick as u32, 10).unwrap()),
        KeyModifiers::NONE,
    ))
    .unwrap();
    let sent: Vec<Request> = rx.try_iter().collect();
    if !super::delete_available() {
        assert!(sent.is_empty());
        return;
    }
    assert!(matches!(&sent[0], Request::DiscardPlan(f) if f == "fingerprint"));
    assert!(matches!(
        &sent[1],
        Request::PrepareDeleteAlone { id: 7, .. }
    ));

    let mut alone = plan_of(vec![piece(7, "omg-release/beta2")], vec![], vec![]);
    alone.with_protected = true;
    alone.protected = vec![b"omg-release/beta2/signed/release-public.pem".to_vec()];
    app.confirm_delete(alone, vec![7]);
    let menu = app.state.menu.as_ref().unwrap();
    let body: String = menu
        .body
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        body.contains("1 protected file(s) inside go with it"),
        "{body}"
    );
    assert!(body.contains("release-public.pem"), "{body}");
}

#[test]
fn protected_paths_scroll_without_changing_the_default_choice() {
    let (mut app, _rx) = test_app();
    let mut plan = plan_of(vec![piece(7, "release")], vec![], vec![]);
    plan.with_protected = true;
    plan.protected = (0..60)
        .map(|i| format!("release/{i}.pem").into_bytes())
        .collect();
    app.confirm_delete(plan, vec![7]);
    let page = |app: &mut App, key| {
        app.handle_key(event::KeyEvent::new(key, KeyModifiers::NONE))
            .unwrap();
        draw(&app.state, 80, 20)
    };
    let first = draw(&app.state, 80, 20);
    assert!(first.contains("0.pem") && first.contains("PgDn"), "{first}");
    let mut last = first.clone();
    for _ in 0..12 {
        last = page(&mut app, KeyCode::PageDown);
    }
    assert!(
        last.contains("59.pem") && last.contains("1. Cancel"),
        "{last}"
    );
    assert_eq!(app.state.menu.as_ref().unwrap().cursor, 0);
    for _ in 0..12 {
        last = page(&mut app, KeyCode::PageUp);
    }
    assert_eq!(last, first);
}

/// Several folders with protected files never offer the delete on its own.
#[test]
fn several_folders_with_protected_files_do_not_offer_it() {
    let (mut app, _rx) = test_app();
    let mut plan = plan_of(
        vec![],
        vec![
            (b"a".to_vec(), "contains 1 protected file(s) (x), for example a/k.pem; delete this folder on its own to remove it with them".into()),
            (b"b".to_vec(), "contains 1 protected file(s) (x), for example b/k.pem; delete this folder on its own to remove it with them".into()),
        ],
        vec![],
    );
    plan.alone = vec![1, 2];
    plan.requested = vec![1, 2];
    app.confirm_delete(plan, vec![1, 2]);
    if let Some(menu) = app.state.menu.as_ref() {
        assert!(
            menu.choices
                .iter()
                .all(|c| !c.label.starts_with("Delete it with"))
        );
    }
}

#[test]
fn options_offer_an_update_only_when_npm_can_install_it() {
    use crate::update::{Snapshot, State, Updater};
    let labels = |app: &App| {
        let menu = app.state.menu.as_ref().unwrap();
        (
            menu.choices
                .iter()
                .map(|c| c.label.clone())
                .collect::<Vec<_>>(),
            menu.body.iter().map(|b| b.0.clone()).collect::<Vec<_>>(),
        )
    };
    let (mut app, _rx) = test_app();
    app.open_menu();
    let (choices, body) = labels(&app);
    assert!(!choices.iter().any(|c| c.starts_with("Update")));
    assert!(body.is_empty());

    app.updater = Updater::fixed(Snapshot {
        state: State::Available,
        latest: Some("9.9.9".into()),
        automatic: true,
        command: "npm install -g oh-my-gigabytes@9.9.9".into(),
    });
    app.open_menu();
    let (choices, body) = labels(&app);
    assert!(
        choices.iter().any(|c| c == "Update to 9.9.9"),
        "{choices:?}"
    );
    assert!(
        body[0].starts_with("Version 9.9.9 is available"),
        "{body:?}"
    );

    app.updater = Updater::fixed(Snapshot {
        state: State::Available,
        latest: Some("9.9.9".into()),
        automatic: false,
        command: "npm install -g oh-my-gigabytes@9.9.9".into(),
    });
    app.open_menu();
    let (choices, body) = labels(&app);
    assert!(!choices.iter().any(|c| c.starts_with("Update")));
    assert!(
        body[0].ends_with("Quit omg and run: npm install -g oh-my-gigabytes@9.9.9"),
        "{body:?}"
    );
}
