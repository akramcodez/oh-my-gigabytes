//! Keyboard-first terminal UI. A worker thread (`worker.rs`) owns the index; this thread only
//! handles keys, keeps an in-memory `AppState`, and redraws when something changed.
pub(crate) mod render;
pub(crate) mod theme;
pub(crate) mod worker;

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use omg_core::{
    Index, ScanOptions, ScanReport,
    cleanup::DeletePlan,
    platform,
    rollup::{Child, Totals},
};
use render::{render, row_count, visible_children, visible_findings};
use std::{
    collections::{BTreeSet, HashMap},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};
use worker::{Request, Response, Summary};

/// Whether this build on this platform can delete at all (the analysis-only build cannot).
/// Delete keys and menu entries are hidden when it cannot; `cleanup.rs` refuses regardless.
/// What a Docker plan never touches, in one line.
pub(crate) fn docker_kept(report: &omg_core::docker::Report) -> String {
    format!(
        "Kept: {} volume(s) ({}), {} running container(s), images in use.",
        report.volumes,
        omg_core::bytes(report.volume_bytes),
        report.running_containers
    )
}

pub fn auto_on(state: &AppState) -> bool {
    state
        .summary
        .as_ref()
        .and_then(|s| s.auto.settings.as_ref())
        .is_some_and(|a| a.active())
}

/// One line on what the next automatic run would take.
pub fn auto_next_line(preview: &omg_core::cleanup::auto::Preview, now: i64) -> String {
    if !preview.due.is_empty() {
        format!(
            "Next run takes {} item(s), ≈ {}.",
            preview.due.len(),
            omg_core::bytes(preview.due_bytes())
        )
    } else if let Some(at) = preview.next {
        let days = ((at - now).max(0) + 86_399) / 86_400;
        format!("Next item due in {days} day(s).")
    } else {
        "Nothing waiting.".into()
    }
}

/// How the interface names an auto delete period.
pub fn period_name(days: u32) -> String {
    match days {
        1 => "1 day".into(),
        30 => "1 month".into(),
        180 => "6 months".into(),
        n => format!("{n} days"),
    }
}

pub fn delete_available() -> bool {
    omg_core::capability::platform_permanent_delete() != omg_core::capability::Support::Unsupported
}

/// How often the disk gauge is read again. APFS can give space back after a delete has returned,
/// and other programs change the disk too.
const DISK_REFRESH: Duration = Duration::from_secs(2);

/// Why a delete freed less than the index expected, when that is what happened.
/// Why items of a delete were skipped, for the status line. Folders refused only for the key,
/// credential or database files inside them say how to remove them anyway.
pub(crate) fn skipped_note(skipped: &[&(Vec<u8>, String)]) -> String {
    match skipped {
        [] => String::new(),
        [(_, reason)] => format!(" · 1 skipped: {reason}"),
        many if many.iter().all(|(_, reason)| reason.contains(ALONE_HINT)) => format!(
            " · {} skipped: they hold key, credential or database files; delete each folder on its own to remove it with them",
            many.len()
        ),
        many => format!(" · {} skipped, for example: {}", many.len(), many[0].1),
    }
}

/// The end of the reason `prepare_delete` gives a folder that can be deleted on its own.
const ALONE_HINT: &str = "delete this folder on its own";

pub(crate) fn space_note(estimated: u64, observed: Option<i64>) -> &'static str {
    match observed {
        Some(change)
            if estimated >= 1 << 20
                && change < i64::try_from(estimated / 2).unwrap_or(i64::MAX) =>
        {
            " · less freed than shown (shared space)"
        }
        _ => "",
    }
}

/// Whether two disk readings look the same on screen, so a tiny change does not cause a redraw.
fn same_disk(a: Option<(u64, u64)>, b: Option<(u64, u64)>) -> bool {
    let shown = |v: Option<(u64, u64)>| v.map(|(c, u)| (omg_core::bytes(c), omg_core::bytes(u)));
    shown(a) == shown(b)
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Tab {
    #[default]
    Overview,
    Browse,
    Findings,
    Trash,
    Deleted,
}
impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Overview,
        Tab::Browse,
        Tab::Findings,
        Tab::Trash,
        Tab::Deleted,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Browse => "Browse",
            Tab::Findings => "Findings",
            Tab::Trash => "OMG Trash",
            Tab::Deleted => "Deleted",
        }
    }
}

pub struct ScanView {
    pub progress: Arc<AtomicU64>,
    pub total: u64,
    pub started: Instant,
    /// When traversal ended and the finishing phase began.
    pub finishing_since: Option<Instant>,
    pub label: &'static str,
}

/// A scan run by another process, polled from the database.
pub struct OtherScan {
    pub progress: u64,
    pub total: u64,
    pub walking_secs: f64,
    pub finishing_secs: Option<f64>,
}

pub struct DirView {
    pub children: Vec<Child>,
    pub marks: Vec<worker::RowMark>,
    pub total: Option<Totals>,
}

/// Where the Browse list was positioned when drilling into a child directory, so backing out
/// lands back on that folder instead of jumping to row 0.
#[derive(Clone, Default)]
pub struct BrowseCursor {
    pub path: Vec<u8>,
    pub cursor: usize,
    pub scroll: usize,
}

fn restore_cursor(children: &[Child], target: &BrowseCursor) -> usize {
    children
        .iter()
        .position(|c| c.path == target.path)
        .unwrap_or_else(|| target.cursor.min(children.len().saturating_sub(1)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Warn,
    Danger,
}

#[derive(Clone)]
pub enum Action {
    Scan(bool),
    Update,
    Go(Tab),
    Help,
    Quit,
    Mark,
    DeleteNow,
    DeleteSelected,
    EmptyTrash,
    Unmark,
    /// Ask before taking every item off the OMG Trash list; `UnmarkAllNow` does it.
    UnmarkAll,
    UnmarkAllNow,
    /// Remove the selected line of the deleted log.
    ForgetDeleted,
    /// Ask before clearing the deleted log; `ClearDeletedNow` does it.
    ClearDeleted,
    ClearDeletedNow,
    /// Close a question without doing anything.
    Dismiss,
    Preview,
    Open,
    /// The single "are you sure?" confirmation (warnings are shown in the same dialog).
    Confirm(Box<DeletePlan>),
    /// Dismissed a plan that was created by "delete now": take the item back out of OMG Trash.
    /// Cancel a delete confirmation: take back items it added, and tell the backend to discard the plan.
    CancelPlan {
        ids: Vec<i64>,
        fingerprint: String,
    },
    /// Replace a plan that cannot delete these cache folders whole with one that deletes everything
    /// in them except the protected items (shown for confirmation again).
    PrepareKeeping {
        ids: Vec<i64>,
        undo: Vec<i64>,
        discard: String,
    },
    /// Replace a plan that refused one folder for the key, credential or database files inside it
    /// with one that deletes the folder together with them (shown for confirmation again).
    PrepareAlone {
        id: i64,
        undo: Vec<i64>,
        discard: String,
    },
    ReviewFolders {
        ids: Vec<i64>,
        offset: usize,
        discard: Option<String>,
    },
    ReviewFolder(i64),
    AcknowledgePreview,
    ToggleAutoTrash,
    CycleTheme,
    /// The auto delete screen: choose a period when off, change settings when on.
    AutoDelete,
    /// The permission screen for these settings.
    AutoDeleteAsk {
        days: u32,
        risky: bool,
        plugged_in_only: bool,
    },
    AutoDeleteGrant {
        days: u32,
        risky: bool,
        plugged_in_only: bool,
    },
    AutoDeleteOff,
    AutoDeleteTune {
        days: Option<u32>,
        plugged_in_only: Option<bool>,
        narrow: bool,
    },
    /// Keep the item under the cursor out of automatic runs, or let it back in.
    Hold,
    /// Ask Docker what it can safely remove.
    DockerCheck,
    /// The confirmation of a reviewed Docker plan.
    DockerConfirm(Box<omg_core::docker::Plan>),
}

pub struct Choice {
    pub label: String,
    pub key: Option<char>,
    pub action: Action,
    pub tone: Tone,
}

pub struct Menu {
    pub title: String,
    pub body: Vec<(String, Tone)>,
    pub page: std::cell::Cell<usize>,
    pub choices: Vec<Choice>,
    pub cursor: usize,
    pub tone: Tone,
}

#[derive(Default)]
pub struct AppState {
    pub tab: Tab,
    pub summary: Option<Box<Summary>>,
    pub dirs: HashMap<Vec<u8>, DirView>,
    pub dir: Vec<u8>,
    pub cursor: usize,
    /// First visible row of the current list. Kept between frames so the view scrolls only when
    /// the cursor nears an edge (see `render::scroll_start`).
    pub scroll: std::cell::Cell<usize>,
    pub browse_history: HashMap<Vec<u8>, BrowseCursor>,
    pub browse_restore: Option<(Vec<u8>, BrowseCursor)>,
    pub details: bool,
    pub tier: usize,
    pub plan: Option<omg_core::planning::Plan>,
    pub menu: Option<Menu>,
    pub selected: BTreeSet<i64>,
    pub help: bool,
    pub message: String,
    pub scan: Option<ScanView>,
    pub other: Option<OtherScan>,
    /// Since when the scan lock has been held with no scan recorded (housekeeping, not a scan).
    pub waiting: Option<Instant>,
    /// A scan the user asked for (`Some(full)`) while the scan lock was busy. It starts once the
    /// lock is free, unless a scan by another process ran in the meantime.
    pub pending_scan: Option<bool>,
    pub watching: bool,
    pub busy: Option<String>,
    pub tick: usize,
    pub now: i64,
    pub wsl: bool,
}

impl AppState {
    pub fn absolute(&self, relative: &[u8]) -> String {
        let rel = theme::clean(relative);
        match self.summary.as_ref().and_then(|s| s.root.clone()) {
            Some(root) => root.join(&rel).display().to_string(),
            None => rel,
        }
    }
    pub fn shorten_home(&self, path: &str) -> String {
        let home = self
            .summary
            .as_ref()
            .and_then(|s| s.home.as_ref())
            .and_then(|h| h.to_str())
            .map(str::to_owned);
        match home {
            Some(home) if path == home => "~".into(),
            Some(home)
                if path
                    .strip_prefix(&home)
                    .is_some_and(|r| r.starts_with(std::path::is_separator)) =>
            {
                format!("~{}", &path[home.len()..])
            }
            _ => path.into(),
        }
    }
    pub fn current_dir(&self) -> Option<&DirView> {
        self.dirs.get(&self.dir)
    }
    /// The (root-relative path, estimated bytes) the cursor points at in Browse or Findings.
    fn target(&self) -> Option<(Vec<u8>, u64)> {
        match self.tab {
            Tab::Browse => visible_children(self)
                .get(self.cursor)
                .map(|c| (c.path.clone(), c.allocated)),
            Tab::Findings => visible_findings(self)
                .get(self.cursor)
                .map(|f| (f.entry.path.clone(), f.estimate)),
            _ => None,
        }
    }
    fn marked_ids(&self) -> Vec<i64> {
        self.summary
            .as_ref()
            .map(|s| s.marked.iter().map(|m| m.id).collect())
            .unwrap_or_default()
    }
}

type Job = std::thread::JoinHandle<Result<(ScanReport, Option<usize>)>>;

struct App {
    state: AppState,
    tx: Sender<Request>,
    cancel: Arc<AtomicBool>,
    job: Option<Job>,
    state_path: std::path::PathBuf,
    updater: crate::update::Updater,
}

impl App {
    /// Rows leave the list at once; the refreshed summary that follows the worker's reply
    /// would otherwise keep them on screen after the message says they are gone.
    fn drop_rows(&mut self, marked: &[i64], deleted: &[i64]) {
        if let Some(summary) = self.state.summary.as_mut() {
            summary.marked.retain(|m| !marked.contains(&m.id));
            summary.deleted.retain(|d| !deleted.contains(&d.id));
            let rows = match self.state.tab {
                Tab::Trash => summary.marked.len(),
                Tab::Deleted => summary.deleted.len(),
                _ => return,
            };
            self.state.cursor = self.state.cursor.min(rows.saturating_sub(1));
        }
    }
    fn request(&mut self, request: Request, busy: Option<&str>) {
        if let Some(label) = busy {
            self.state.busy = Some(label.into());
        }
        let _ = self.tx.send(request);
    }
    fn start_scan(&mut self, full: bool) -> Result<()> {
        if self.job.is_some() {
            self.state.message = "A scan is already running.".into();
            return Ok(());
        }
        if omg_core::index::lock_held(&self.state_path, "scan.lock") {
            // Whether this is a scan or housekeeping is only known from the next poll.
            self.state.message = "Waiting for another scan (esc cancels).".into();
            self.state.pending_scan = Some(full);
            self.state.watching = true;
            self.request(Request::PollRunning, None);
            return Ok(());
        }
        let index = Index::open(&self.state_path)?;
        let mut options = index.options()?.unwrap_or(ScanOptions {
            root: platform::home()?,
            workers: 2,
            exclusions: vec![],
            full: true,
            publish_partial: false,
        });
        let total = omg_core::scanner::estimate_entries(&index, &options.root).unwrap_or(0);
        drop(index);
        options.workers = omg_core::scanner::default_workers();
        options.full = full || options.full;
        // The interactive user sees the "partial" label, so unreadable folders must not hide results.
        options.publish_partial = true;
        let progress = Arc::new(AtomicU64::new(0));
        self.cancel.store(false, Ordering::Relaxed);
        self.state.scan = Some(ScanView {
            progress: progress.clone(),
            total,
            started: Instant::now(),
            finishing_since: None,
            label: theme::scan_label(),
        });
        let (path, flag) = (self.state_path.clone(), self.cancel.clone());
        self.job = Some(std::thread::spawn(move || {
            let mut index = Index::open(&path)?;
            // The lock may be held by housekeeping between two slices rather than by a scan, so a
            // refusal is retried for a moment; a scan that really is running stays busy.
            let waited = Instant::now();
            let report = loop {
                match omg_core::scanner::scan(&mut index, &options, flag.clone(), progress.clone())
                {
                    Err(error)
                        if error.downcast_ref::<omg_core::index::Busy>().is_some()
                            && waited.elapsed() < omg_core::index::LOCK_WAIT =>
                    {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    result => break result?,
                }
            };
            // Scan-time suggestions: regenerable caches go into OMG Trash (a list, not a deletion).
            let published = matches!(report.state.as_str(), "complete" | "partial");
            let suggested = if published && index.auto_trash()? {
                Some(index.suggest(&platform::home()?)?)
            } else {
                None
            };
            Ok((report, suggested))
        }));
        Ok(())
    }
    fn open_menu(&mut self) {
        let s = &self.state;
        let mut choices = vec![];
        let mut push = |label: &str, key: Option<char>, action: Action, tone: Tone| {
            choices.push(Choice {
                label: label.into(),
                key,
                action,
                tone,
            })
        };
        let update = self.updater.snapshot();
        let mut body = vec![];
        if let Some(note) = update.note() {
            body.push((note, Tone::Normal));
        }
        if update.automatic
            && matches!(
                update.state,
                crate::update::State::Available | crate::update::State::Failed(_)
            )
            && let Some(latest) = &update.latest
        {
            push(
                &format!("Update to {latest}"),
                None,
                Action::Update,
                Tone::Normal,
            );
        }
        if s.target().is_some() {
            push(
                "Add to / remove from OMG Trash",
                Some(' '),
                Action::Mark,
                Tone::Normal,
            );
            if delete_available() {
                push(
                    "Delete permanently…",
                    Some('d'),
                    Action::DeleteNow,
                    Tone::Danger,
                );
            }
        }
        if s.tab == Tab::Findings && s.target().is_some() {
            push("Dry-run preview", Some('p'), Action::Preview, Tone::Normal);
            push(
                "Show in file manager",
                Some('o'),
                Action::Open,
                Tone::Normal,
            );
        }
        if s.tab == Tab::Trash && !s.marked_ids().is_empty() && delete_available() {
            push(
                "Delete selected permanently…",
                Some('d'),
                Action::DeleteSelected,
                Tone::Danger,
            );
            push(
                "Empty OMG Trash permanently…",
                Some('D'),
                Action::EmptyTrash,
                Tone::Danger,
            );
        }
        if s.tab == Tab::Trash && !s.marked_ids().is_empty() && auto_on(s) {
            let held = s
                .summary
                .as_ref()
                .and_then(|x| x.marked.get(s.cursor))
                .is_some_and(|m| m.hold);
            push(
                if held {
                    "Allow auto delete"
                } else {
                    "Keep from auto delete"
                },
                Some('K'),
                Action::Hold,
                Tone::Normal,
            );
        }
        if s.tab == Tab::Trash && !s.marked_ids().is_empty() {
            push(
                "Remove from OMG Trash",
                Some('u'),
                Action::Unmark,
                Tone::Normal,
            );
            push(
                "Remove everything from OMG Trash…",
                Some('U'),
                Action::UnmarkAll,
                Tone::Normal,
            );
        }
        if s.tab == Tab::Deleted && s.summary.as_ref().is_some_and(|x| !x.deleted.is_empty()) {
            push(
                "Remove this line from the log",
                Some('u'),
                Action::ForgetDeleted,
                Tone::Normal,
            );
            push(
                "Clear the deleted log…",
                Some('U'),
                Action::ClearDeleted,
                Tone::Normal,
            );
        }
        if delete_available() {
            push(
                "Clean unused Docker data…",
                None,
                Action::DockerCheck,
                Tone::Normal,
            );
        }
        push("Scan now", Some('r'), Action::Scan(false), Tone::Normal);
        let auto = s.summary.as_ref().is_some_and(|x| x.auto_trash);
        push(
            if auto {
                "Auto-add findings on scan: ON"
            } else {
                "Auto-add findings on scan: OFF"
            },
            None,
            Action::ToggleAutoTrash,
            Tone::Normal,
        );
        if delete_available() {
            let auto = s.summary.as_ref().and_then(|x| x.auto.settings.clone());
            push(
                &match auto.filter(|a| a.active()) {
                    Some(a) => format!("Auto delete: ON, after {}…", period_name(a.period_days)),
                    None => "Auto delete: OFF…".into(),
                },
                None,
                Action::AutoDelete,
                Tone::Normal,
            );
        }
        let current = s.summary.as_ref().map_or("auto", |x| x.theme);
        push(
            &format!("Theme: {current} (change to {})", next_theme(current)),
            None,
            Action::CycleTheme,
            Tone::Normal,
        );
        push("Full rescan", Some('R'), Action::Scan(true), Tone::Normal);
        for tab in Tab::ALL {
            if tab != s.tab {
                push(
                    &format!("Go to {}", tab.name()),
                    None,
                    Action::Go(tab),
                    Tone::Normal,
                );
            }
        }
        push("Keyboard shortcuts", Some('?'), Action::Help, Tone::Normal);
        push("Quit", Some('q'), Action::Quit, Tone::Normal);
        self.state.menu = Some(Menu {
            page: Default::default(),
            title: "Options".into(),
            body,
            choices,
            cursor: 0,
            tone: Tone::Normal,
        });
    }
    fn ask(&mut self, title: &str, body: String, yes: &str, action: Action) {
        self.state.menu = Some(Menu {
            page: Default::default(),
            title: title.into(),
            body: vec![(body, Tone::Normal)],
            choices: vec![
                Choice {
                    label: "Cancel".into(),
                    key: None,
                    action: Action::Dismiss,
                    tone: Tone::Normal,
                },
                Choice {
                    label: yes.into(),
                    key: None,
                    action,
                    tone: Tone::Normal,
                },
            ],
            cursor: 0,
            tone: Tone::Normal,
        });
    }
    fn confirm_delete(&mut self, plan: DeletePlan, undo: Vec<i64>) {
        let s = &self.state;
        let (kept, skipped): (Vec<_>, Vec<_>) = plan
            .denied
            .iter()
            .partition(|(_, reason)| reason.starts_with("kept:"));
        // Folders that hold protected items cannot go whole; say that instead of "1 item".
        let whole_refused = plan.items.is_empty() && !plan.keepable.is_empty();
        let alone = (plan.items.is_empty() && plan.requested.len() <= 1)
            .then(|| plan.alone.first().copied())
            .flatten();
        let separate_only = plan.items.is_empty() && !plan.alone.is_empty();
        let mut body = vec![if alone.is_some() {
            (
                "holds key, credential or database files; a bigger delete never takes them"
                    .to_string(),
                Tone::Warn,
            )
        } else if separate_only {
            (
                "No folders can be deleted whole together.".into(),
                Tone::Warn,
            )
        } else if whole_refused {
            ("has protected items inside".to_string(), Tone::Warn)
        } else {
            (
                format!(
                    "{} item(s) · ≈ {} · bypasses system Trash or Recycle Bin · no undo",
                    plan.items.len(),
                    omg_core::bytes(plan.estimated)
                ),
                Tone::Danger,
            )
        }];
        for item in plan.items.iter().take(6) {
            body.push((
                format!(
                    "  {}  ({})",
                    s.shorten_home(&s.absolute(&item.path)),
                    omg_core::bytes(item.allocated)
                ),
                Tone::Normal,
            ));
        }
        if plan.items.len() > 6 {
            body.push((
                format!("  … and {} more", plan.items.len() - 6),
                Tone::Normal,
            ));
        }
        if let Some(warning) = plan.items.iter().find_map(|i| i.warning.clone()) {
            body.push((format!("⚠ {warning}"), Tone::Warn));
        }
        if plan.with_protected {
            body.push((
                format!(
                    "⚠ these {} protected file(s) inside go with it:",
                    plan.protected.len()
                ),
                Tone::Warn,
            ));
            for path in &plan.protected {
                body.push((
                    format!("  {}", s.shorten_home(&s.absolute(path))),
                    Tone::Warn,
                ));
            }
        }
        for (path, reason) in skipped {
            body.push((
                format!("skipped {}: {reason}", theme::clean(path)),
                Tone::Warn,
            ));
        }
        if let Some((first, _)) = kept.first() {
            body.push((
                format!(
                    "keeps {} protected item(s), e.g. {}",
                    kept.len(),
                    s.shorten_home(&s.absolute(first))
                ),
                Tone::Warn,
            ));
        }
        let review = (alone.is_none() && !plan.alone.is_empty()).then(|| Choice {
            label: format!("Review folders individually ({})…", plan.alone.len()),
            key: None,
            action: Action::ReviewFolders {
                ids: plan.alone.clone(),
                offset: 0,
                discard: Some(plan.fingerprint.clone()),
            },
            tone: Tone::Normal,
        });
        let mut choices = vec![Choice {
            label: "Cancel".into(),
            key: None,
            action: Action::CancelPlan {
                ids: undo.clone(),
                fingerprint: plan.fingerprint.clone(),
            },
            tone: Tone::Normal,
        }];
        let with_protected = alone.map(|id| Choice {
            label: "Delete it with the protected files…".into(),
            key: None,
            action: Action::PrepareAlone {
                id,
                undo: undo.clone(),
                discard: plan.fingerprint.clone(),
            },
            tone: Tone::Danger,
        });
        let keep = (!plan.keepable.is_empty()).then(|| Choice {
            label: "Delete all but protected…".into(),
            key: None,
            action: Action::PrepareKeeping {
                ids: if plan.requested.is_empty() {
                    plan.keepable.clone()
                } else {
                    plan.requested.clone()
                },
                undo,
                discard: plan.fingerprint.clone(),
            },
            tone: Tone::Danger,
        });
        if !plan.items.is_empty() {
            choices.push(Choice {
                label: "Yes, delete permanently".into(),
                key: None,
                action: Action::Confirm(Box::new(plan)),
                tone: Tone::Danger,
            });
        }
        choices.extend(keep);
        choices.extend(with_protected);
        choices.extend(review);
        self.state.menu = Some(Menu {
            page: Default::default(),
            title: if alone.is_some() {
                "Protected files inside".into()
            } else if separate_only {
                "Review separately".into()
            } else if whole_refused {
                "Cannot delete this whole".into()
            } else {
                "Are you sure?".into()
            },
            body,
            choices,
            cursor: 0,
            tone: Tone::Danger,
        });
    }
    fn review_folders(&mut self, ids: Vec<i64>, offset: usize) {
        let mut choices = vec![Choice {
            label: "Cancel".into(),
            key: None,
            action: Action::Dismiss,
            tone: Tone::Normal,
        }];
        let end = (offset + 6).min(ids.len());
        for &id in &ids[offset..end] {
            let label = self
                .state
                .summary
                .as_ref()
                .and_then(|s| s.marked.iter().find(|item| item.id == id))
                .map(|item| theme::truncate_middle(&theme::clean(&item.path), 60))
                .unwrap_or_else(|| format!("OMG Trash item {id}"));
            choices.push(Choice {
                label,
                key: None,
                action: Action::ReviewFolder(id),
                tone: Tone::Normal,
            });
        }
        let title = format!(
            "Review one folder ({} to {end} of {})",
            offset + 1,
            ids.len()
        );
        if end - offset < ids.len() {
            choices.push(Choice {
                label: if end == ids.len() {
                    "First folders…"
                } else {
                    "More folders…"
                }
                .into(),
                key: None,
                action: Action::ReviewFolders {
                    offset: end % ids.len(),
                    ids,
                    discard: None,
                },
                tone: Tone::Normal,
            });
        }
        self.state.menu = Some(Menu {
            page: Default::default(),
            title,
            body: vec![],
            choices,
            cursor: 0,
            tone: Tone::Normal,
        });
    }
    fn run_action(&mut self, action: Action) -> Result<bool> {
        self.state.menu = None;
        if matches!(
            action,
            Action::DeleteNow
                | Action::DeleteSelected
                | Action::EmptyTrash
                | Action::Confirm(_)
                | Action::PrepareKeeping { .. }
                | Action::PrepareAlone { .. }
                | Action::ReviewFolders { .. }
                | Action::ReviewFolder(_)
                | Action::DockerCheck
                | Action::DockerConfirm(_)
                | Action::AutoDelete
                | Action::AutoDeleteAsk { .. }
                | Action::AutoDeleteGrant { .. }
        ) && !delete_available()
        {
            self.state.message = if omg_core::PERMANENT_DELETE {
                "Delete isn't supported here.".into()
            } else {
                "Delete isn't in this build.".into()
            };
            return Ok(false);
        }
        match action {
            Action::Quit => return Ok(true),
            Action::CancelPlan { ids, fingerprint } => {
                self.request(
                    Request::CancelPlan {
                        fingerprint,
                        undo: ids,
                    },
                    None,
                );
                self.state.message = "Cancelled. Nothing was deleted.".into();
            }
            Action::Scan(full) => self.start_scan(full)?,
            Action::Update => {
                if !self.updater.install() {
                    self.state.message = "Nothing to update.".into();
                }
            }
            Action::Go(tab) => {
                self.state.tab = tab;
                self.state.cursor = 0;
                self.state.details = false;
            }
            Action::Help => self.state.help = true,
            Action::Dismiss => {}
            // Space toggles: a saved item is taken back out of OMG Trash.
            Action::Mark => {
                if let Some((path, allocated)) = self.state.target() {
                    let saved = self
                        .state
                        .summary
                        .as_ref()
                        .and_then(|s| s.marked.iter().find(|m| m.path == path))
                        .map(|m| m.id);
                    match saved {
                        Some(id) => self.request(Request::Unmark(vec![id]), None),
                        None => self.request(Request::Mark { path, allocated }, None),
                    }
                }
            }
            Action::DeleteNow => {
                if let Some((path, allocated)) = self.state.target() {
                    self.request(Request::DeleteNow { path, allocated }, Some("Checking"));
                }
            }
            Action::DeleteSelected => {
                let ids: Vec<i64> = if self.state.selected.is_empty() {
                    self.state
                        .summary
                        .as_ref()
                        .and_then(|s| s.marked.get(self.state.cursor))
                        .map(|m| vec![m.id])
                        .unwrap_or_default()
                } else {
                    self.state.selected.iter().copied().collect()
                };
                if !ids.is_empty() {
                    self.request(Request::PrepareDelete(ids), Some("Checking"));
                }
            }
            Action::EmptyTrash => {
                let ids = self.state.marked_ids();
                if !ids.is_empty() {
                    self.request(Request::PrepareDelete(ids), Some("Checking"));
                }
            }
            Action::Unmark => {
                let ids: Vec<i64> = if self.state.selected.is_empty() {
                    self.state
                        .summary
                        .as_ref()
                        .and_then(|s| s.marked.get(self.state.cursor))
                        .map(|m| vec![m.id])
                        .unwrap_or_default()
                } else {
                    std::mem::take(&mut self.state.selected)
                        .into_iter()
                        .collect()
                };
                if !ids.is_empty() {
                    self.drop_rows(&ids, &[]);
                    self.request(Request::Unmark(ids), None);
                }
            }
            Action::UnmarkAll => {
                let count = self.state.marked_ids().len();
                if count > 0 {
                    self.ask(
                        "Remove everything from OMG Trash?",
                        format!("{count} item(s) leave the list."),
                        "Yes, remove all from the list",
                        Action::UnmarkAllNow,
                    );
                }
            }
            Action::UnmarkAllNow => {
                let ids = self.state.marked_ids();
                self.state.selected.clear();
                self.state.cursor = 0;
                if !ids.is_empty() {
                    self.drop_rows(&ids, &[]);
                    self.request(Request::Unmark(ids), None);
                }
            }
            Action::ForgetDeleted => {
                let id = self
                    .state
                    .summary
                    .as_ref()
                    .and_then(|s| s.deleted.get(self.state.cursor))
                    .map(|d| d.id);
                if let Some(id) = id {
                    self.drop_rows(&[], &[id]);
                    self.request(Request::ForgetDeleted(Some(vec![id])), None);
                }
            }
            Action::ClearDeleted => {
                let count = self.state.summary.as_ref().map_or(0, |s| s.deleted.len());
                if count > 0 {
                    self.ask(
                        "Clear the deleted log?",
                        format!("{count} log line(s) go."),
                        "Yes, clear the log",
                        Action::ClearDeletedNow,
                    );
                }
            }
            Action::ClearDeletedNow => {
                self.state.cursor = 0;
                if let Some(summary) = self.state.summary.as_mut() {
                    summary.deleted.clear();
                }
                self.request(Request::ForgetDeleted(None), None);
            }
            Action::Preview => {
                if let Some(f) = visible_findings(&self.state).get(self.state.cursor) {
                    let id = f.id.clone();
                    self.request(Request::Preview(id), Some("Preparing preview"));
                }
            }
            Action::AcknowledgePreview => {
                if let Some(plan) = self.state.plan.take() {
                    self.request(Request::RecordPreview(Box::new(plan)), None);
                }
            }
            Action::Open => {
                let target = visible_findings(&self.state)
                    .get(self.state.cursor)
                    .map(|f| f.entry.clone());
                let root = self.state.summary.as_ref().and_then(|s| s.root.clone());
                if let (Some(entry), Some(root)) = (target, root) {
                    self.state.message = match omg_core::planning::open_location(&root, &entry) {
                        Ok(()) => "Opened.".into(),
                        Err(error) => error.to_string(),
                    };
                }
            }
            // One confirmation is enough: warnings were already shown in that dialog.
            Action::Confirm(plan) => self.request(Request::Delete(plan), Some("Deleting")),
            Action::PrepareKeeping { ids, undo, discard } => {
                self.request(Request::DiscardPlan(discard), None);
                self.request(
                    Request::PrepareDeleteKeeping { ids, undo },
                    Some("Checking"),
                );
            }
            Action::ReviewFolders {
                ids,
                offset,
                discard,
            } => {
                if let Some(discard) = discard {
                    self.request(Request::DiscardPlan(discard), None);
                }
                self.review_folders(ids, offset);
            }
            Action::ReviewFolder(id) => {
                self.request(Request::PrepareDelete(vec![id]), Some("Checking"))
            }
            Action::PrepareAlone { id, undo, discard } => {
                self.request(Request::DiscardPlan(discard), None);
                self.request(Request::PrepareDeleteAlone { id, undo }, Some("Checking"));
            }
            Action::ToggleAutoTrash => {
                let on = !self.state.summary.as_ref().is_some_and(|x| x.auto_trash);
                self.request(Request::SetAutoTrash(on), None);
            }
            Action::CycleTheme => {
                let current = self.state.summary.as_ref().map_or("auto", |x| x.theme);
                self.request(Request::SetTheme(next_theme(current)), None);
            }
            Action::AutoDelete => self.auto_delete_menu(),
            Action::AutoDeleteAsk {
                days,
                risky,
                plugged_in_only,
            } => self.auto_delete_permission(days, risky, plugged_in_only),
            Action::AutoDeleteGrant {
                days,
                risky,
                plugged_in_only,
            } => self.request(
                Request::AutoDeleteGrant {
                    days,
                    risky,
                    plugged_in_only,
                },
                Some("Turning on auto delete"),
            ),
            Action::AutoDeleteOff => self.request(Request::AutoDeleteOff, None),
            Action::AutoDeleteTune {
                days,
                plugged_in_only,
                narrow,
            } => self.request(
                Request::AutoDeleteTune {
                    days,
                    plugged_in_only,
                    narrow,
                },
                None,
            ),
            Action::Hold => {
                let item = self
                    .state
                    .summary
                    .as_ref()
                    .and_then(|s| s.marked.get(self.state.cursor))
                    .map(|m| (m.id, m.hold));
                if let Some((id, held)) = item {
                    self.request(Request::Hold(id, !held), None);
                }
            }
            Action::DockerCheck => self.request(Request::DockerPlan, Some("Asking Docker")),
            Action::DockerConfirm(plan) => {
                self.request(Request::DockerRemove(plan), Some("Removing through Docker"))
            }
        }
        Ok(false)
    }
    fn auto_delete_menu(&mut self) {
        let settings = self
            .state
            .summary
            .as_ref()
            .and_then(|s| s.auto.settings.clone())
            .unwrap_or_default();
        let choice = |label: String, action: Action, tone: Tone| Choice {
            label,
            key: None,
            action,
            tone,
        };
        if !settings.active() {
            let mut choices = vec![choice("Cancel".into(), Action::Dismiss, Tone::Normal)];
            for days in omg_core::cleanup::auto::PERIODS {
                choices.push(choice(
                    format!(
                        "Delete what has been in OMG Trash for {}…",
                        period_name(days)
                    ),
                    Action::AutoDeleteAsk {
                        days,
                        risky: false,
                        plugged_in_only: true,
                    },
                    Tone::Normal,
                ));
            }
            self.state.menu = Some(Menu {
                page: Default::default(),
                title: "Auto delete".into(),
                body: vec![
                    (
                        "Deletes OMG Trash items after a set time.".into(),
                        Tone::Normal,
                    ),
                    ("Changed items wait again.".into(), Tone::Normal),
                ],
                choices,
                cursor: 0,
                tone: Tone::Normal,
            });
            return;
        }
        let preview = self
            .state
            .summary
            .as_ref()
            .map(|s| s.auto.clone())
            .unwrap_or_default();
        let mut body = vec![(
            format!(
                "On: after {} in OMG Trash.",
                period_name(settings.period_days)
            ),
            Tone::Normal,
        )];
        body.push((auto_next_line(&preview, self.state.now), Tone::Normal));
        if let Some(at) = settings.last_run {
            body.push((
                format!("Last run: {}", theme::ago(self.state.now, Some(at))),
                Tone::Normal,
            ));
        }
        let mut choices = vec![
            choice("Close".into(), Action::Dismiss, Tone::Normal),
            choice(
                "Turn auto delete off now".into(),
                Action::AutoDeleteOff,
                Tone::Danger,
            ),
        ];
        for days in omg_core::cleanup::auto::PERIODS {
            if days != settings.period_days {
                choices.push(choice(
                    format!("Change the period to {}", period_name(days)),
                    Action::AutoDeleteTune {
                        days: Some(days),
                        plugged_in_only: None,
                        narrow: false,
                    },
                    Tone::Normal,
                ));
            }
        }
        choices.push(choice(
            if settings.plugged_in_only {
                "Only while plugged in: ON".into()
            } else {
                "Only while plugged in: OFF".into()
            },
            Action::AutoDeleteTune {
                days: None,
                plugged_in_only: Some(!settings.plugged_in_only),
                narrow: false,
            },
            Tone::Normal,
        ));
        choices.push(if settings.include_risky {
            choice(
                "Repos, app data, toolchains: INCLUDED".into(),
                Action::AutoDeleteTune {
                    days: None,
                    plugged_in_only: None,
                    narrow: true,
                },
                Tone::Normal,
            )
        } else {
            choice(
                "Repos, app data, toolchains: LEFT FOR YOU…".into(),
                Action::AutoDeleteAsk {
                    days: settings.period_days,
                    risky: true,
                    plugged_in_only: settings.plugged_in_only,
                },
                Tone::Warn,
            )
        });
        self.state.menu = Some(Menu {
            page: Default::default(),
            title: "Auto delete".into(),
            body,
            choices,
            cursor: 0,
            tone: Tone::Normal,
        });
    }
    fn auto_delete_permission(&mut self, days: u32, risky: bool, plugged_in_only: bool) {
        let line = |text: &str| (text.to_string(), Tone::Normal);
        let body = vec![
            (
                format!(
                    "Deletes items after {} in OMG Trash, without asking.",
                    period_name(days)
                ),
                Tone::Danger,
            ),
            line("Changed items wait again."),
            line("Protected items are never deleted."),
            line(if risky {
                "Repos, app data, toolchains: included."
            } else {
                "Repos, app data, toolchains: left for you."
            }),
            line(if plugged_in_only {
                "Only while plugged in."
            } else {
                "On battery too."
            }),
            line("K keeps an item out."),
            (
                "Bypasses system Trash or Recycle Bin. No undo.".into(),
                Tone::Danger,
            ),
        ];
        self.state.menu = Some(Menu {
            page: Default::default(),
            title: "Allow auto delete?".into(),
            body,
            choices: vec![
                Choice {
                    label: "Cancel".into(),
                    key: None,
                    action: Action::Dismiss,
                    tone: Tone::Normal,
                },
                Choice {
                    label: "Yes, I give permission".into(),
                    key: None,
                    action: Action::AutoDeleteGrant {
                        days,
                        risky,
                        plugged_in_only,
                    },
                    tone: Tone::Danger,
                },
            ],
            cursor: 0,
            tone: Tone::Danger,
        });
    }
    fn confirm_docker(&mut self, plan: omg_core::docker::Plan, report: omg_core::docker::Report) {
        if plan.items.is_empty() {
            self.state.message = format!("Docker: nothing to remove. {}", docker_kept(&report));
            return;
        }
        let mut body = vec![(
            format!(
                "{} item(s) · ≈ {} · no undo",
                plan.items.len(),
                omg_core::bytes(plan.bytes)
            ),
            Tone::Danger,
        )];
        for item in plan.items.iter().take(6) {
            body.push((
                format!(
                    "  {}  {}  ({})",
                    item.kind.label(),
                    theme::clean(item.name.as_bytes()),
                    omg_core::bytes(item.bytes)
                ),
                Tone::Normal,
            ));
        }
        if plan.items.len() > 6 {
            body.push((
                format!("  … and {} more", plan.items.len() - 6),
                Tone::Normal,
            ));
        }
        body.push((docker_kept(&report), Tone::Normal));
        if cfg!(any(target_os = "macos", windows)) {
            body.push(("Docker's disk may shrink slowly.".into(), Tone::Warn));
        }
        self.state.menu = Some(Menu {
            page: Default::default(),
            title: "Remove unused Docker data?".into(),
            body,
            choices: vec![
                Choice {
                    label: "Cancel".into(),
                    key: None,
                    action: Action::AcknowledgePreview,
                    tone: Tone::Normal,
                },
                Choice {
                    label: "Yes, remove through Docker".into(),
                    key: None,
                    action: Action::DockerConfirm(Box::new(plan)),
                    tone: Tone::Danger,
                },
            ],
            cursor: 0,
            tone: Tone::Danger,
        });
    }
    fn on_response(&mut self, response: Response) {
        let mut start = None;
        let s = &mut self.state;
        match response {
            Response::Summary(summary) => {
                s.busy = None;
                if s.summary.is_none()
                    && s.message.is_empty()
                    && let Some(r) = summary.status.last_report.as_ref().filter(|r| {
                        r.state == "partial" && r.errors > 0 && !crate::gap_hint().is_empty()
                    })
                {
                    s.message = format!(
                        "The last scan could not read {} folders.{}",
                        r.errors,
                        crate::gap_hint()
                    );
                }
                s.summary = Some(summary);
                s.selected.retain(|id| {
                    s.summary
                        .as_ref()
                        .is_some_and(|m| m.marked.iter().any(|x| x.id == *id))
                });
                s.cursor = s.cursor.min(row_count(s).saturating_sub(1));
            }
            // A failed reading keeps the last good one instead of hiding the gauge.
            Response::Volume(volume) => {
                if let (Some(reading), Some(summary)) = (volume, s.summary.as_mut()) {
                    summary.volume = Some(reading);
                }
            }
            Response::Running { scan: Some(r), .. } => {
                let now = omg_core::now();
                let since_phase = r.phase_at.map(|t| (now - t).max(0) as f64);
                s.waiting = None;
                s.other = Some(OtherScan {
                    progress: r.progress,
                    total: r.estimated_total,
                    walking_secs: if r.finishing {
                        ((r.phase_at.unwrap_or(now) - r.started).max(1)) as f64
                    } else {
                        ((now - r.started).max(1)) as f64
                    },
                    finishing_secs: if r.finishing { since_phase } else { None },
                });
            }
            Response::Running {
                scan: None,
                locked: true,
            } => {
                // Held, but no scan is recorded: housekeeping, or a scan about to record itself.
                // Say so, and keep polling until the lock is free.
                s.waiting.get_or_insert_with(Instant::now);
                s.other = None;
                s.watching = true;
            }
            Response::Running {
                scan: None,
                locked: false,
            } => {
                let other_finished = s.other.take().is_some();
                let waited = s.waiting.take().is_some();
                s.watching = false;
                if other_finished {
                    // That scan produced fresh results, so there is nothing left for ours to do.
                    s.pending_scan = None;
                    s.message = "Other scan finished.".into();
                    s.dirs.clear();
                    let dir = s.dir.clone();
                    let _ = self.tx.send(Request::Summary);
                    let _ = self.tx.send(Request::Dir(dir));
                } else if waited {
                    s.message = "Housekeeping finished.".into();
                }
                start = s.pending_scan.take();
            }
            Response::Dir {
                path,
                children,
                marks,
                total,
            } => {
                s.busy = None;
                if let Some((restore_dir, target)) = s.browse_restore.take() {
                    if path == restore_dir && s.dir == restore_dir {
                        s.cursor = restore_cursor(&children, &target);
                        s.scroll.set(target.scroll);
                    } else if s.dir == restore_dir {
                        s.browse_restore = Some((restore_dir, target));
                    }
                }
                s.dirs.insert(
                    path,
                    DirView {
                        children,
                        marks,
                        total,
                    },
                );
                s.cursor = s.cursor.min(row_count(s).saturating_sub(1));
            }
            Response::Plan(plan) => {
                s.busy = None;
                s.plan = Some(*plan);
            }
            Response::DeletePlan { plan, undo } => {
                s.busy = None;
                self.confirm_delete(*plan, undo);
            }
            Response::Deleted(report) => {
                s.busy = None;
                s.dirs.clear();
                s.selected.clear();
                let observed = report
                    .observed_free_change
                    .map(|d| {
                        format!(
                            " · free space {}{}",
                            if d >= 0 { "+" } else { "−" },
                            omg_core::bytes(d.unsigned_abs())
                        )
                    })
                    .unwrap_or_default();
                let stop = if report.cancelled {
                    " · cancelled"
                } else {
                    ""
                };
                let stale = if report.needs_reconcile {
                    " · rescan to refresh totals"
                } else {
                    ""
                };
                // Protected items left in place on purpose are not failures.
                let (kept, skipped): (Vec<_>, Vec<_>) = report
                    .skipped
                    .iter()
                    .partition(|(_, reason)| reason.starts_with("kept:"));
                let note = space_note(report.estimated_bytes, report.observed_free_change);
                s.message = format!(
                    "Deleted {} item(s), ≈ {}{observed}{note}{stop}{stale}{}{}{}",
                    report.deleted.len(),
                    omg_core::bytes(report.estimated_bytes),
                    if kept.is_empty() {
                        String::new()
                    } else {
                        format!(" · kept {} protected item(s) in place", kept.len())
                    },
                    skipped_note(&skipped),
                    if s.wsl {
                        " · WSL: compact the disk (see ?)"
                    } else {
                        ""
                    }
                );
                let dir = s.dir.clone();
                let _ = self.tx.send(Request::Dir(dir));
            }
            Response::Info(text) => {
                s.busy = None;
                s.message = text;
            }
            Response::DockerPlan(plan, report) => {
                s.busy = None;
                self.confirm_docker(*plan, *report);
            }
            Response::DockerRemoved(outcome) => {
                s.busy = None;
                s.message = format!(
                    "Docker removed {} item(s), ≈ {}{}",
                    outcome.removed.len(),
                    omg_core::bytes(outcome.reclaimed),
                    outcome
                        .skipped
                        .first()
                        .map(|(item, why)| format!(
                            " · {} kept: {} ({why})",
                            outcome.skipped.len(),
                            theme::clean(item.name.as_bytes())
                        ))
                        .unwrap_or_default()
                );
            }
            Response::Error(text) => {
                s.busy = None;
                s.message = format!("⚠ {text}");
            }
        }
        if let Some(full) = start
            && let Err(error) = self.start_scan(full)
        {
            self.state.message = format!("⚠ {error}");
        }
    }
    fn enter_dir(&mut self, path: Vec<u8>, restore: Option<BrowseCursor>) {
        self.state.dir = path.clone();
        self.state.browse_restore = None;
        if let Some(target) = restore {
            if let Some(view) = self.state.dirs.get(&path) {
                self.state.cursor = restore_cursor(&view.children, &target);
                self.state.scroll.set(target.scroll);
            } else {
                self.state.cursor = 0;
                self.state.scroll.set(0);
                self.state.browse_restore = Some((path.clone(), target));
            }
        } else {
            self.state.cursor = 0;
            self.state.scroll.set(0);
        }
        if !self.state.dirs.contains_key(&path) {
            self.request(Request::Dir(path), Some("Loading"));
        }
    }
    /// Returns true to quit.
    fn handle_key(&mut self, key: event::KeyEvent) -> Result<bool> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Ok(true);
        }
        if let Some(menu) = &mut self.state.menu {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    let cancel = menu
                        .choices
                        .first()
                        .map(|c| c.action.clone())
                        .filter(|a| matches!(a, Action::CancelPlan { .. }));
                    self.state.menu = None;
                    if let Some(action) = cancel {
                        return self.run_action(action);
                    }
                }
                KeyCode::PageUp => menu.page.set(menu.page.get().saturating_sub(1)),
                KeyCode::PageDown => menu.page.set(menu.page.get().saturating_add(1)),
                KeyCode::Up | KeyCode::Char('k') => menu.cursor = menu.cursor.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    menu.cursor = (menu.cursor + 1).min(menu.choices.len().saturating_sub(1))
                }
                KeyCode::Enter => {
                    let action = menu.choices[menu.cursor].action.clone();
                    return self.run_action(action);
                }
                KeyCode::Char(c @ '1'..='9') => {
                    let n = c as usize - '1' as usize;
                    if let Some(choice) = menu.choices.get(n) {
                        let action = choice.action.clone();
                        return self.run_action(action);
                    }
                }
                _ => {}
            }
            return Ok(false);
        }
        if self.state.help {
            self.state.help = false;
            return Ok(false);
        }
        if let Some(_plan) = &self.state.plan {
            match key.code {
                KeyCode::Enter | KeyCode::Char('y') => {
                    return self.run_action(Action::AcknowledgePreview);
                }
                KeyCode::Esc | KeyCode::Char('q') => self.state.plan = None,
                _ => {}
            }
            return Ok(false);
        }
        let rows = row_count(&self.state);
        let tab = self.state.tab;
        match key.code {
            KeyCode::Char('q') => return Ok(true),
            KeyCode::Char('?') => self.state.help = true,
            KeyCode::Char('m') | KeyCode::Char(':') | KeyCode::Char('/') => self.open_menu(),
            KeyCode::Esc => {
                if self.state.scan.is_some() {
                    self.cancel.store(true, Ordering::Relaxed);
                    self.state.message = "Stopping the scan…".into();
                } else if self.state.pending_scan.take().is_some() {
                    self.state.message = "Cancelled the waiting scan.".into();
                } else if self.state.details {
                    self.state.details = false;
                } else if tab == Tab::Browse && !self.state.dir.is_empty() {
                    self.go_up();
                }
            }
            KeyCode::Char(c @ '1'..='5') => self
                .run_action(Action::Go(Tab::ALL[c as usize - '1' as usize]))
                .map(|_| ())?,
            KeyCode::Tab => {
                let next = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0) + 1;
                self.run_action(Action::Go(Tab::ALL[next % Tab::ALL.len()]))?;
            }
            KeyCode::BackTab => {
                let i = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0);
                self.run_action(Action::Go(
                    Tab::ALL[(i + Tab::ALL.len() - 1) % Tab::ALL.len()],
                ))?;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.state.cursor = (self.state.cursor + 1).min(rows.saturating_sub(1))
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.state.cursor = self.state.cursor.saturating_sub(1)
            }
            KeyCode::PageDown => {
                self.state.cursor = (self.state.cursor + 10).min(rows.saturating_sub(1))
            }
            KeyCode::PageUp => self.state.cursor = self.state.cursor.saturating_sub(10),
            KeyCode::Char('r') => self.start_scan(false)?,
            KeyCode::Char('R') => self.start_scan(true)?,
            KeyCode::Enter | KeyCode::Right if tab == Tab::Browse => {
                let next = visible_children(&self.state)
                    .get(self.state.cursor)
                    .filter(|c| c.kind == "directory")
                    .map(|c| c.path.clone());
                if let Some(path) = next {
                    self.state.browse_history.insert(
                        self.state.dir.clone(),
                        BrowseCursor {
                            path: path.clone(),
                            cursor: self.state.cursor,
                            scroll: self.state.scroll.get(),
                        },
                    );
                    self.enter_dir(path, None);
                }
            }
            KeyCode::Backspace | KeyCode::Left if tab == Tab::Browse => self.go_up(),
            KeyCode::Enter if tab == Tab::Findings => self.state.details = !self.state.details,
            KeyCode::Char(' ') if matches!(tab, Tab::Browse | Tab::Findings) => {
                self.run_action(Action::Mark).map(|_| ())?
            }
            KeyCode::Char(' ') if tab == Tab::Trash => {
                if let Some(id) = self
                    .state
                    .summary
                    .as_ref()
                    .and_then(|s| s.marked.get(self.state.cursor))
                    .map(|m| m.id)
                {
                    if !self.state.selected.remove(&id) {
                        self.state.selected.insert(id);
                    }
                    self.state.cursor = (self.state.cursor + 1).min(rows.saturating_sub(1));
                }
            }
            KeyCode::Char('d') if matches!(tab, Tab::Browse | Tab::Findings) => {
                self.run_action(Action::DeleteNow).map(|_| ())?
            }
            KeyCode::Char('d') if tab == Tab::Trash => {
                self.run_action(Action::DeleteSelected).map(|_| ())?
            }
            KeyCode::Char('D') if tab == Tab::Trash => {
                self.run_action(Action::EmptyTrash).map(|_| ())?
            }
            KeyCode::Char('u') if tab == Tab::Trash => {
                self.run_action(Action::Unmark).map(|_| ())?
            }
            KeyCode::Char('K') if tab == Tab::Trash && auto_on(&self.state) => {
                self.run_action(Action::Hold).map(|_| ())?
            }
            KeyCode::Char('U') if tab == Tab::Trash => {
                self.run_action(Action::UnmarkAll).map(|_| ())?
            }
            KeyCode::Char('u') if tab == Tab::Deleted => {
                self.run_action(Action::ForgetDeleted).map(|_| ())?
            }
            KeyCode::Char('U') if tab == Tab::Deleted => {
                self.run_action(Action::ClearDeleted).map(|_| ())?
            }
            KeyCode::Char('t') if tab == Tab::Findings => {
                self.state.tier = (self.state.tier + 1) % 4;
                self.state.cursor = 0;
            }
            KeyCode::Char('p') if tab == Tab::Findings => {
                self.run_action(Action::Preview).map(|_| ())?
            }
            KeyCode::Char('o') if tab == Tab::Findings => {
                self.run_action(Action::Open).map(|_| ())?
            }
            _ => {}
        }
        Ok(false)
    }
    fn go_up(&mut self) {
        if self.state.dir.is_empty() {
            return;
        }
        let child = self.state.dir.clone();
        let cut = child.iter().rposition(|b| *b == b'/').unwrap_or(0);
        let mut parent = child.clone();
        parent.truncate(cut);
        let target = self
            .state
            .browse_history
            .remove(&parent)
            .unwrap_or(BrowseCursor {
                path: child,
                cursor: 0,
                scroll: 0,
            });
        self.enter_dir(parent, Some(target));
    }
}

fn next_theme(current: &str) -> &'static str {
    let at = omg_core::index::THEMES
        .iter()
        .position(|t| *t == current)
        .unwrap_or(0);
    omg_core::index::THEMES[(at + 1) % omg_core::index::THEMES.len()]
}

pub fn run(index: Index) -> Result<()> {
    let (mode, auto) = (theme::Theme::detect_mode(), theme::Theme::auto_palette());
    let mut choice = index.theme()?;
    let mut theme = theme::Theme::resolve(mode, choice, auto);
    let state_path = index.state.clone();
    let has_scan = index.status()?.root.is_some();
    drop(index);
    let (tx, rx) = worker::spawn(state_path.clone());
    let _ = tx.send(Request::Summary);
    let _ = tx.send(Request::Dir(Vec::new()));
    // Housekeeping off the UI thread: drop rows of superseded scans.
    let prune_path = state_path.clone();
    std::thread::spawn(move || {
        if let Ok(index) = Index::open(&prune_path) {
            let _ = index.prune_stale(Duration::from_secs(120));
        }
    });
    let mut app = App {
        state: AppState {
            message: "Press r to scan, m for options.".into(),
            busy: Some("Loading".into()),
            wsl: crate::is_wsl(),
            ..Default::default()
        },
        tx,
        cancel: Arc::new(AtomicBool::new(false)),
        job: None,
        state_path,
        updater: crate::update::Updater::start(),
    };
    let mut update = app.updater.snapshot();
    if omg_core::index::lock_held(&app.state_path, "scan.lock") {
        app.state.watching = true;
        app.state.message = "Scan busy, checking…".into();
        // A first run has no results to show, so it scans as soon as the lock is free.
        if !has_scan {
            app.state.pending_scan = Some(false);
        }
        app.request(Request::PollRunning, None);
    } else if !has_scan {
        app.start_scan(false)?;
    }
    ratatui::run(|terminal| {
        let mut dirty = true;
        let started = Instant::now();
        let mut last_poll = Instant::now();
        let mut last_disk = Instant::now();
        let result = (|| -> Result<()> {
            loop {
                while let Ok(response) = rx.try_recv() {
                    let unchanged = match &response {
                        Response::Volume(volume) => {
                            volume.is_none()
                                || same_disk(
                                    *volume,
                                    app.state.summary.as_ref().and_then(|s| s.volume),
                                )
                        }
                        _ => false,
                    };
                    app.on_response(response);
                    dirty |= !unchanged;
                }
                if last_disk.elapsed() >= DISK_REFRESH && app.state.busy.is_none() {
                    last_disk = Instant::now();
                    if let Some(root) = app.state.summary.as_ref().and_then(|s| s.root.clone()) {
                        app.request(Request::Volume(root), None);
                    }
                }
                if app.job.as_ref().is_some_and(|j| j.is_finished()) {
                    app.state.message = match app.job.take().map(|j| j.join()) {
                        Some(Ok(Ok((r, suggested)))) => format!(
                            "Scan {}: {} entries, {} unreadable folders.{}{}",
                            r.state,
                            theme::count(r.entries),
                            r.errors,
                            suggested
                                .map(|n| format!(" {n} in OMG Trash (4)."))
                                .unwrap_or_default(),
                            if r.errors > 0 { crate::gap_hint() } else { "" }
                        ),
                        Some(Ok(Err(e))) => {
                            format!("⚠ Scan failed: {e:#}. Old index kept.")
                        }
                        _ => "⚠ Scan failed. Old index kept.".into(),
                    };
                    app.state.scan = None;
                    app.state.dirs.clear();
                    let dir = app.state.dir.clone();
                    app.request(Request::Summary, None);
                    app.request(Request::Dir(dir), None);
                    dirty = true;
                }
                if let Some(scan) = &mut app.state.scan
                    && scan.finishing_since.is_none()
                    && scan.progress.load(Ordering::Relaxed) & omg_core::scanner::FINISHING != 0
                {
                    scan.finishing_since = Some(Instant::now());
                }
                let now = app.updater.snapshot();
                if now != update {
                    update = now;
                    if let Some(note) = update.note() {
                        app.state.message = match update.state {
                            crate::update::State::Available if update.automatic => {
                                format!("{note} Press m, then Update.")
                            }
                            _ => note,
                        };
                        dirty = true;
                    }
                }
                if app.state.watching && last_poll.elapsed() >= Duration::from_millis(800) {
                    last_poll = Instant::now();
                    app.request(Request::PollRunning, None);
                }
                let animating =
                    app.state.scan.is_some() || app.state.busy.is_some() || app.state.watching;
                // Spinner speed follows the clock, so the loop can poll quickly for worker replies.
                let tick = (started.elapsed().as_millis() / 100) as usize;
                if animating && tick != app.state.tick {
                    app.state.tick = tick;
                    dirty = true;
                }
                if let Some(saved) = app.state.summary.as_ref().map(|x| x.theme)
                    && saved != choice
                {
                    choice = saved;
                    theme = theme::Theme::resolve(mode, choice, auto);
                    dirty = true;
                }
                if dirty {
                    app.state.now = omg_core::now();
                    terminal.draw(|frame| render(frame, &app.state, &theme))?;
                    dirty = false;
                }
                if !event::poll(Duration::from_millis(if animating { 15 } else { 250 }))? {
                    continue;
                }
                match event::read()? {
                    Event::Key(key) if key.kind == KeyEventKind::Press => {
                        dirty = true;
                        if app.handle_key(key)? {
                            break;
                        }
                    }
                    Event::Resize(..) => dirty = true,
                    _ => {}
                }
            }
            Ok(())
        })();
        app.cancel.store(true, Ordering::Relaxed);
        if let Some(handle) = app.job.take() {
            let _ = handle.join();
        }
        // Let the worker undo any unconfirmed reviews before the process exits.
        drop(app.tx);
        let mut result = result;
        for response in rx {
            if let Response::Error(message) = response {
                result = Err(anyhow::anyhow!(message));
            }
        }
        result
    })
}

#[cfg(test)]
mod tests;
