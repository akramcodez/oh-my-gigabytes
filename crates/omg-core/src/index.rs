use crate::{
    model::{Entry, ScanReport, Status},
    platform,
};
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    time::Duration,
};

/// Progress of a scan, as recorded by whichever process is running it.
#[derive(Debug, Clone)]
pub struct RunningScan {
    pub started: i64,
    pub progress: u64,
    pub estimated_total: u64,
    pub finishing: bool,
    pub phase_at: Option<i64>,
}

/// Days a line of the deleted log is kept.
pub const DELETED_LOG_DAYS: i64 = 20;
/// Lines of automatic runs are kept longer, so the longest period still shows the last run.
pub const AUTO_DELETED_LOG_DAYS: i64 = 200;

/// One line of the deleted log: when, what kind (`files`, `auto` or `docker`), which path or Docker name
/// (raw bytes), and its estimated size.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DeletedRecord {
    pub id: i64,
    pub at: i64,
    pub source: String,
    pub path: Vec<u8>,
    pub bytes: u64,
}

fn deleted_log_cutoff(now: i64) -> i64 {
    now.saturating_sub(DELETED_LOG_DAYS * 86_400)
}

/// Writes only when something has expired, so reading the log does not wait behind a scan.
pub(crate) fn prune_deleted_log(db: &Connection, now: i64) -> Result<()> {
    let cutoff = deleted_log_cutoff(now);
    let auto_cutoff = now.saturating_sub(AUTO_DELETED_LOG_DAYS * 86_400);
    let expired: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM deleted_log WHERE at<?1 AND (source!='auto' OR at<?2))",
        [cutoff, auto_cutoff],
        |r| r.get(0),
    )?;
    if expired {
        db.execute(
            "DELETE FROM deleted_log WHERE at<?1 AND (source!='auto' OR at<?2)",
            [cutoff, auto_cutoff],
        )?;
    }
    Ok(())
}

pub(crate) fn log_deleted(
    db: &Connection,
    at: i64,
    source: &str,
    path: &[u8],
    bytes: u64,
) -> Result<i64> {
    db.execute(
        "INSERT INTO deleted_log(at,source,path,bytes) VALUES(?,?,?,?)",
        params![at, source, path, bytes.min(i64::MAX as u64) as i64],
    )?;
    let id = db.last_insert_rowid();
    prune_deleted_log(db, at)?;
    Ok(id)
}

pub(crate) fn add_to_deleted(db: &Connection, id: i64, bytes: u64) -> Result<()> {
    db.execute(
        "UPDATE deleted_log SET bytes=min(bytes+?,9223372036854775807) WHERE id=?",
        params![bytes.min(i64::MAX as u64) as i64, id],
    )?;
    Ok(())
}

pub struct Index {
    pub(crate) db: Connection,
    pub state: PathBuf,
    /// Delete plans issued by this session and not yet used. Memory only: a reopened index cannot
    /// delete a plan that a previous session showed.
    pub(crate) issued: crate::cleanup::IssuedPlans,
    /// The last full list of findings, reused while nothing it depends on changed.
    pub(crate) findings_memo: std::cell::RefCell<Option<crate::catalog::FindingsMemo>>,
    /// How the deleted log labels what this session deletes: `files`, or `auto` during an
    /// automatic run.
    pub(crate) delete_source: &'static str,
}
/// Native scanning maturity, as `omg doctor` reports it.
fn native_analysis() -> &'static str {
    if cfg!(windows) {
        "development Windows only (NTFS and ReFS scanning; FAT32/exFAT refused)"
    } else if cfg!(target_os = "macos") {
        "development macOS only (APFS, HFS+, exFAT, FAT scanning)"
    } else {
        "development Linux only"
    }
}
pub fn sqlite_version() -> String {
    rusqlite::version().to_string()
}

/// Diagnosis does not create state, migrate schemas or repair an index.
pub fn diagnose(state: &Path) -> Result<serde_json::Value> {
    let absolute = platform::absolute(state)?;
    let mut current = PathBuf::new();
    for part in absolute.components() {
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                bail!("diagnosis: unsafe state ancestor")
            }
            Ok(_) => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(
                    serde_json::json!({"platform":std::env::consts::OS,"sqlite":sqlite_version(),"state":"not initialized","cleanup":crate::capability::platform_permanent_delete().as_str(),"os_trash":crate::capability::os_trash().as_str(),"service":"see omg service status"}),
                );
            }
            Err(error) => return Err(error.into()),
        }
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = fs::symlink_metadata(&absolute)?;
        if metadata.uid() != rustix::process::geteuid().as_raw() || metadata.mode() & 0o077 != 0 {
            bail!("diagnosis: state directory is not private/current-user owned");
        }
        platform::native::open_root(&absolute)?;
    }
    #[cfg(windows)]
    {
        platform::native::open_root(&absolute)?;
        platform::windows_state::verify_private(&absolute)?;
    }
    let database = absolute.join("index.sqlite");
    if !database.exists() {
        return Ok(
            serde_json::json!({"state":"no index","output_schema":crate::OUTPUT_SCHEMA,"sqlite":sqlite_version(),"auto_delete":{"enabled":false},"cleanup":crate::capability::platform_permanent_delete().as_str(),"os_trash":crate::capability::os_trash().as_str(),"service":"see omg service status"}),
        );
    }
    for name in ["index.sqlite", "index.sqlite-wal", "index.sqlite-shm"] {
        if fs::symlink_metadata(absolute.join(name))
            .is_ok_and(|m| m.file_type().is_symlink() || !m.is_file())
        {
            bail!("diagnosis: unsafe database/sidecar");
        }
    }
    // Read-only queries may participate in existing WAL shared memory; no migrations or repairs.
    let db = Connection::open_with_flags(
        database,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(Duration::from_secs(2))?;
    let schema: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let integrity: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    Ok(
        serde_json::json!({"state":"existing index","output_schema":crate::OUTPUT_SCHEMA,"schema":schema,"schema_supported":schema<=15,"integrity":integrity,"sqlite":sqlite_version(),"cleanup":crate::capability::platform_permanent_delete().as_str(),"os_trash":crate::capability::os_trash().as_str(),"service":"see omg service status","native_analysis":native_analysis(),"auto_delete":crate::cleanup::auto::diagnosis(&db)}),
    )
}

/// One stretch of housekeeping under `scan.lock`, and the pause that follows it.
const PRUNE_SLICE: Duration = Duration::from_millis(300);
const PRUNE_REST: Duration = Duration::from_millis(150);

pub fn lock(state: &Path, name: &str) -> Result<File> {
    let path = state.join(name);
    if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file() || m.file_type().is_symlink()) {
        bail!("unsafe lock file");
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
    }
    let file = options.open(path)?;
    file.try_lock().map_err(|_| anyhow::Error::new(Busy))?;
    Ok(file)
}

/// How long a scan or a delete waits for a lock holder that is about to let go. Housekeeping works in
/// short slices (`PRUNE_SLICE`), so a wait of this length always reaches a gap between two slices.
pub const LOCK_WAIT: Duration = Duration::from_secs(2);

/// `lock`, but retries for up to `timeout` while another process holds it. Still `Busy` afterwards,
/// so a scan that really is running is reported as before, only a moment later.
pub fn lock_wait(state: &Path, name: &str, timeout: Duration) -> Result<File> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match lock(state, name) {
            Err(error)
                if error.downcast_ref::<Busy>().is_some()
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            other => return other,
        }
    }
}

/// Another process holds the kernel advisory lock for this operation.
#[derive(Debug)]
pub struct Busy;
impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("another omg process owns this operation; retry after it stops")
    }
}
impl std::error::Error for Busy {}

/// Whether some process currently holds a state-directory lock. Never creates the lock file.
pub fn lock_held(state: &Path, name: &str) -> bool {
    let path = state.join(name);
    if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file()) {
        return false;
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
    }
    match options.open(path) {
        Ok(file) => file.try_lock_shared().is_err(),
        Err(_) => false,
    }
}

pub const THEMES: [&str; 3] = ["auto", "dark", "light"];
const WEB_LAYOUTS: [&str; 3] = ["ruler", "map", "columns"];

impl Index {
    pub fn open(state: &Path) -> Result<Self> {
        if !platform::supported() {
            bail!(
                "native scanning/state support requires Linux, macOS or Windows; other platforms unverified"
            );
        }
        let state = platform::absolute(state)?;
        let mut current = PathBuf::new();
        for component in state.components() {
            current.push(component);
            match fs::symlink_metadata(&current) {
                Ok(meta) if !meta.is_dir() || meta.file_type().is_symlink() => {
                    if cfg!(target_os = "macos") {
                        bail!(
                            "state ancestor must be a real directory, not a link; on macOS /tmp and /var are links, so use /private/tmp"
                        )
                    }
                    bail!("state ancestor must be a real directory")
                }
                Ok(_) => (),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::DirBuilderExt;
                        fs::DirBuilder::new().mode(0o700).create(&current)?;
                    }
                    // Windows: a new directory gets an access list for you and SYSTEM only.
                    #[cfg(windows)]
                    platform::windows_state::create_private_dir(&current)?;
                }
                Err(error) => return Err(error.into()),
            }
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            use std::os::unix::fs::MetadataExt;
            let metadata = fs::symlink_metadata(&state)?;
            if metadata.uid() != rustix::process::geteuid().as_raw() || metadata.mode() & 0o077 != 0
            {
                bail!(
                    "state directory must be owned by current user with private (0700) permissions"
                );
            }
            platform::native::open_root(&state)?;
        }
        #[cfg(windows)]
        {
            // Must not be a link or mount point, sit on a supported volume, be owned by you and be
            // closed to every other user (the counterpart of the Unix 0700 check above).
            platform::native::open_root(&state)?;
            platform::windows_state::verify_private(&state)?;
        }
        // The maintenance lock is held only while another process opens/migrates; wait briefly
        // instead of failing a concurrent CLI or service scan.
        let mut waited = 0;
        let _maintenance = loop {
            match lock(&state, "database.lock") {
                Err(error) if error.downcast_ref::<Busy>().is_some() && waited < 250 => {
                    waited += 1;
                    std::thread::sleep(Duration::from_millis(20));
                }
                other => break other?,
            }
        };
        for name in ["index.sqlite", "index.sqlite-wal", "index.sqlite-shm"] {
            if fs::symlink_metadata(state.join(name))
                .is_ok_and(|m| !m.is_file() || m.file_type().is_symlink())
            {
                bail!("unsafe database sidecar");
            }
        }
        let db = Connection::open_with_flags(
            state.join("index.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE
                | rusqlite::OpenFlags::SQLITE_OPEN_CREATE
                | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        // Several local writers (scan, interface worker, housekeeping) share the database; wait
        // for a short write rather than failing a scan after two seconds.
        db.busy_timeout(Duration::from_secs(20))?;
        if rusqlite::version_number() < 3_051_003 {
            bail!("SQLite 3.51.3+ required for WAL safety baseline");
        }
        let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > 15 {
            bail!("index schema is newer than this omg build");
        }
        // quick_check reads the whole file (seconds on a multi-GB index), so very large indexes
        // are verified by `omg doctor` instead of on every command; SQLite still reports
        // corruption it hits while reading.
        let large = fs::metadata(state.join("index.sqlite")).is_ok_and(|m| m.len() > 256 << 20);
        let check: String = if large {
            db.query_row("PRAGMA schema_version", [], |r| r.get::<_, i64>(0))
                .context("index unreadable; keep the state folder and see the README, \"If the index is damaged\"")?;
            "ok".into()
        } else {
            db.query_row("PRAGMA quick_check", [], |r| r.get(0))
                .context("index unreadable; keep the state folder and see the README, \"If the index is damaged\"")?
        };
        if check != "ok" {
            bail!("index corruption detected; preserve state and rebuild inventory explicitly");
        }
        // Only a database without tables can take this; older ones convert after migration 012.
        if version == 0 {
            db.execute_batch("PRAGMA auto_vacuum=INCREMENTAL")?;
        }
        let mode: String = db.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        if mode != "wal" {
            bail!("WAL unavailable on state filesystem");
        }
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA cache_size=-4096; PRAGMA journal_size_limit=33554432;",
        )?;
        if version < 1 {
            db.execute_batch(include_str!("../../../migrations/001.sql"))?;
        }
        if version < 2 {
            db.execute_batch(include_str!("../../../migrations/002.sql"))?;
        }
        if version < 3 {
            db.execute_batch(include_str!("../../../migrations/003.sql"))?;
        }
        if version < 4 {
            db.execute_batch(include_str!("../../../migrations/004.sql"))?;
        }
        if version < 5 {
            db.execute_batch(include_str!("../../../migrations/005.sql"))?;
        }
        if version < 6 {
            db.execute_batch(include_str!("../../../migrations/006.sql"))?;
        }
        if version < 7 {
            db.execute_batch(include_str!("../../../migrations/007.sql"))?;
        }
        if version < 8 {
            db.execute_batch(include_str!("../../../migrations/008.sql"))?;
        }
        if version < 9 {
            db.execute_batch(include_str!("../../../migrations/009.sql"))?;
        }
        if version < 10 {
            db.execute_batch(include_str!("../../../migrations/010.sql"))?;
        }
        if version < 11 {
            db.execute_batch(include_str!("../../../migrations/011.sql"))?;
        }
        if version < 12 {
            db.execute_batch(include_str!("../../../migrations/012.sql"))?;
            // Best effort: without it the file works as before and just does not shrink.
            if version > 0 {
                let _ = db.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; VACUUM;");
            }
        }
        if version < 13 {
            db.execute_batch(include_str!("../../../migrations/013.sql"))?;
        }
        if version < 14 {
            db.execute_batch(include_str!("../../../migrations/014.sql"))?;
        }
        if version < 15 {
            db.execute_batch(include_str!("../../../migrations/015.sql"))?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for name in ["index.sqlite", "index.sqlite-wal", "index.sqlite-shm"] {
                if state.join(name).exists() {
                    fs::set_permissions(state.join(name), fs::Permissions::from_mode(0o600))?;
                }
            }
        }
        Ok(Self {
            db,
            state,
            issued: Default::default(),
            findings_memo: Default::default(),
            delete_source: "files",
        })
    }
    pub fn status(&self) -> Result<Status> {
        let active: Option<i64> = self
            .db
            .query_row("SELECT scan_id FROM active WHERE singleton=1", [], |r| {
                r.get(0)
            })
            .optional()?;
        let (entries, apparent, allocated) = if let Some(id) = active {
            // Totals are stored when a scan is published; recompute only for older indexes.
            let stored: (Option<i64>, Option<i64>, Option<i64>) = self.db.query_row(
                "SELECT entry_count,unique_apparent,unique_allocated FROM scans WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            if let (Some(n), Some(a), Some(b)) = stored {
                (n.max(0) as u64, a.max(0) as u64, b.max(0) as u64)
            } else {
                let entries = self.db.query_row(
                    "SELECT count(*) FROM entries WHERE scan_id=?",
                    [id],
                    |r| unsigned(r, 0),
                )?;
                let (apparent, allocated) = self.db.query_row("SELECT coalesce(sum(apparent),0),coalesce(sum(allocated),0) FROM (SELECT max(apparent) apparent,max(allocated) allocated FROM entries WHERE scan_id=? AND excluded IS NULL GROUP BY identity)", [id], |r| Ok((unsigned(r,0)?, unsigned(r,1)?)))?;
                (entries, apparent, allocated)
            }
        } else {
            (0, 0, 0)
        };
        let root = active
            .map(|id| {
                self.db
                    .query_row("SELECT root FROM scans WHERE id=?", [id], |r| r.get(0))
            })
            .transpose()?;
        let last_successful = active
            .map(|id| {
                self.db
                    .query_row("SELECT ended FROM scans WHERE id=?", [id], |r| r.get(0))
            })
            .transpose()?;
        let last_record: Option<(i64, String, Option<String>)> = self
            .db
            .query_row(
                "SELECT id,state,report FROM scans ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let last_report = last_record
            .map(|(id, state, json)| -> Result<ScanReport> {
                let mut report = match json {
                    Some(json) => serde_json::from_str(&json)?,
                    None => ScanReport {
                        id,
                        ..Default::default()
                    },
                };
                report.state = state;
                Ok(report)
            })
            .transpose()?;
        let volume: Option<(u64,u64,i64)> = self.db.query_row("SELECT capacity,available,sampled FROM scans WHERE capacity IS NOT NULL ORDER BY id DESC LIMIT 1", [], |r| Ok((unsigned(r,0)?,unsigned(r,1)?,r.get(2)?))).optional()?;
        Ok(Status { root, last_successful, last_report, entries, index_bytes: self.index_bytes(),
            unique_apparent: apparent, unique_allocated: allocated, capacity: volume.map(|v|v.0), available: volume.map(|v|v.1), volume_sample_at: volume.map(|v|v.2),
            scope_note: "Scoped metadata inventory, not whole-volume usage. Exclusions omitted; shared clones/snapshots unknown, so indexed bytes are not reclaimable-space estimates. Background service state is reported separately.".into() })
    }
    pub fn entries(&self, limit: usize, offset: usize) -> Result<Vec<Entry>> {
        let mut statement = self.db.prepare("SELECT CAST(parent||name AS BLOB) AS path,parent,kind,identity,apparent,allocated,links,modified_ns,changed_ns,excluded FROM entries WHERE scan_id=(SELECT scan_id FROM active WHERE singleton=1) ORDER BY allocated DESC,path LIMIT ? OFFSET ?")?;
        Ok(statement
            .query_map(
                params![limit.min(1000) as i64, i64::try_from(offset)?],
                row_entry,
            )?
            .collect::<rusqlite::Result<_>>()?)
    }
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pub(crate) fn recover_interrupted(&self) -> Result<()> {
        use crate::now;
        self.db.execute(
            "UPDATE scans SET state='interrupted',ended=? WHERE state='running'",
            [now()],
        )?;
        self.db.execute("DELETE FROM jobs", [])?;
        Ok(())
    }
    /// The scan currently running in any process, if one holds the scan lock.
    pub fn running_scan(&self) -> Result<Option<RunningScan>> {
        if !lock_held(&self.state, "scan.lock") {
            return Ok(None);
        }
        Ok(self
            .db
            .query_row(
                "SELECT started,coalesce(progress,0),coalesce(estimated_total,0),coalesce(phase,'walking'),phase_at FROM scans WHERE state='running' ORDER BY id DESC LIMIT 1",
                [],
                |r| {
                    Ok(RunningScan {
                        started: r.get(0)?,
                        progress: unsigned(r, 1)?,
                        estimated_total: unsigned(r, 2)?,
                        finishing: r.get::<_, String>(3)? == "finishing",
                        phase_at: r.get(4)?,
                    })
                },
            )
            .optional()?)
    }
    /// Delete rows of every scan that is not published, in chunks, give the freed pages back to the
    /// disk, and stop after `budget`. The latest scan keeps its record and issues, not its rows.
    /// Returns true when nothing stale remains. Safe to call repeatedly.
    ///
    /// It holds `scan.lock` only for a short slice at a time and lets go between slices, so a scan
    /// or a delete that arrives waits for the end of a slice instead of the whole budget (clearing
    /// the old generation of a full scan of a large disk takes tens of seconds). It stops at once
    /// when anything else holds the lock, and picks up where it stopped the next time.
    pub fn prune_stale(&self, budget: Duration) -> Result<bool> {
        let started = std::time::Instant::now();
        loop {
            // Never compete with a running scan for the write lock; it prunes when it finishes.
            let Ok(owner) = lock(&self.state, "scan.lock") else {
                return Ok(false);
            };
            let done = self.prune_stale_locked(PRUNE_SLICE)?;
            drop(owner);
            if done {
                return Ok(true);
            }
            if started.elapsed() >= budget {
                return Ok(false);
            }
            std::thread::sleep(PRUNE_REST);
        }
    }
    /// `prune_stale` for a caller that already owns the scan lock (the scanner itself).
    pub(crate) fn prune_stale_locked(&self, budget: Duration) -> Result<bool> {
        let started = std::time::Instant::now();
        let latest: Option<i64> = self
            .db
            .query_row("SELECT max(id) FROM scans", [], |r| r.get(0))?;
        let stale: Vec<i64> = {
            let mut statement = self.db.prepare(
                "SELECT id FROM scans WHERE state<>'running' AND id<>coalesce((SELECT scan_id FROM active WHERE singleton=1),-1) ORDER BY id",
            )?;
            statement
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        for id in stale {
            loop {
                let removed = self.db.execute(
                    "DELETE FROM entries WHERE scan_id=?1 AND (parent,name) IN (SELECT parent,name FROM entries WHERE scan_id=?1 LIMIT 4000)",
                    [id],
                )?;
                if removed == 0 {
                    break;
                }
                if started.elapsed() >= budget {
                    return Ok(false);
                }
            }
            if latest == Some(id) {
                self.db
                    .execute("DELETE FROM dir_totals WHERE scan_id=?", [id])?;
            } else {
                self.db.execute("DELETE FROM scans WHERE id=?", [id])?;
            }
        }
        self.reclaim_free_pages(started, budget)
    }
    /// Shrink the file by moving free pages out of it. The space leaves the disk at the next
    /// checkpoint, so a slice that runs out of time resumes without losing anything.
    fn reclaim_free_pages(&self, started: std::time::Instant, budget: Duration) -> Result<bool> {
        let mode: i64 = self
            .db
            .pragma_query_value(None, "auto_vacuum", |r| r.get(0))?;
        if mode != 2 {
            return Ok(true);
        }
        loop {
            let free: i64 = self
                .db
                .pragma_query_value(None, "freelist_count", |r| r.get(0))?;
            if free == 0 {
                break;
            }
            self.db.execute_batch("PRAGMA incremental_vacuum(2048)")?;
            if started.elapsed() >= budget {
                self.db.execute_batch("PRAGMA wal_checkpoint(PASSIVE)")?;
                return Ok(false);
            }
        }
        self.db.execute_batch("PRAGMA wal_checkpoint(PASSIVE)")?;
        Ok(true)
    }
    /// The interface colour theme: `auto` follows the terminal background.
    pub fn theme(&self) -> Result<&'static str> {
        let value: Option<Vec<u8>> = self
            .db
            .query_row("SELECT value FROM settings WHERE key='theme'", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(THEMES
            .into_iter()
            .find(|t| value.as_deref() == Some(t.as_bytes()))
            .unwrap_or("auto"))
    }
    pub fn set_theme(&self, name: &str) -> Result<()> {
        if !THEMES.contains(&name) {
            bail!("unknown theme {name:?}; choose auto, dark or light");
        }
        self.db.execute(
            "INSERT INTO settings VALUES('theme',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [name.as_bytes().to_vec()],
        )?;
        Ok(())
    }
    pub fn web_layout(&self) -> Result<&'static str> {
        let value: Option<Vec<u8>> = self
            .db
            .query_row(
                "SELECT value FROM settings WHERE key='web_layout'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(WEB_LAYOUTS
            .into_iter()
            .find(|name| value.as_deref() == Some(name.as_bytes()))
            .unwrap_or("ruler"))
    }
    pub fn set_web_layout(&self, name: &str) -> Result<()> {
        if !WEB_LAYOUTS.contains(&name) {
            bail!("unknown web layout");
        }
        self.db.execute(
            "INSERT INTO settings VALUES('web_layout',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [name.as_bytes()],
        )?;
        Ok(())
    }
    /// Space omg has freed so far, as recorded with each permanent deletion and Docker removal: the
    /// indexed size of what was deleted, and what the engine reported freeing. An estimate.
    pub fn freed_total(&self) -> Result<u64> {
        let mut statement = self.db.prepare(
            "SELECT kind,detail FROM operations WHERE kind IN ('delete','docker') AND outcome IN ('deleted','partial','cancelled','removed')",
        )?;
        let rows = statement.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })?;
        let mut total = 0u64;
        for row in rows {
            let (kind, detail) = row?;
            let Some(detail) =
                detail.and_then(|d| serde_json::from_str::<serde_json::Value>(&d).ok())
            else {
                continue;
            };
            let bytes = if kind == "delete" {
                detail["estimated_bytes"].as_u64().unwrap_or(0)
            } else {
                let listed: u64 = detail["removed"]
                    .as_array()
                    .map(|items| items.iter().filter_map(|i| i["bytes"].as_u64()).sum())
                    .unwrap_or(0);
                detail["reclaimed"].as_u64().unwrap_or(0).max(listed)
            };
            total = total.saturating_add(bytes);
        }
        Ok(total)
    }
    /// What omg deleted in the last `DELETED_LOG_DAYS` days (`AUTO_DELETED_LOG_DAYS` for automatic
    /// runs), newest first. Older rows are dropped.
    pub fn deleted_log(&self) -> Result<Vec<DeletedRecord>> {
        let now = crate::now();
        prune_deleted_log(&self.db, now)?;
        let mut statement = self.db.prepare(
            "SELECT id,at,source,path,bytes FROM deleted_log WHERE at>=?1 OR (source='auto' AND at>=?2) ORDER BY at DESC,id DESC",
        )?;
        let auto_cutoff = now.saturating_sub(AUTO_DELETED_LOG_DAYS * 86_400);
        let rows = statement.query_map([deleted_log_cutoff(now), auto_cutoff], |r| {
            Ok(DeletedRecord {
                id: r.get(0)?,
                at: r.get(1)?,
                source: r.get(2)?,
                path: r.get(3)?,
                bytes: r.get::<_, i64>(4)?.max(0) as u64,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    /// Remove lines of the deleted log (a text record only; nothing on disk changes). `None`
    /// clears the whole log.
    pub fn forget_deleted(&self, ids: Option<&[i64]>) -> Result<()> {
        match ids {
            None => {
                self.db.execute("DELETE FROM deleted_log", [])?;
            }
            Some(ids) => {
                for id in ids {
                    self.db
                        .execute("DELETE FROM deleted_log WHERE id=?", [id])?;
                }
            }
        }
        Ok(())
    }
    /// Bytes omg's own index takes on disk, including its write-ahead log.
    pub fn index_bytes(&self) -> u64 {
        ["index.sqlite", "index.sqlite-wal"]
            .iter()
            .filter_map(|name| fs::metadata(self.state.join(name)).ok())
            .map(|metadata| metadata.len())
            .sum()
    }
    pub fn issues(&self) -> Result<Vec<(Vec<u8>, String)>> {
        let mut stmt = self.db.prepare(
            "SELECT path,reason FROM issues WHERE scan_id=(SELECT max(id) FROM scans) LIMIT 100",
        )?;
        Ok(stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn options(&self) -> Result<Option<crate::ScanOptions>> {
        let root: Option<Vec<u8>> = self
            .db
            .query_row("SELECT value FROM settings WHERE key='root'", [], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(root) = root else { return Ok(None) };
        let exclusions: Option<Vec<u8>> = self
            .db
            .query_row(
                "SELECT value FROM settings WHERE key='exclusions'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let paths: Vec<Vec<u8>> = exclusions
            .map(|v| serde_json::from_slice(&v))
            .transpose()?
            .unwrap_or_default();
        Ok(Some(crate::ScanOptions {
            root: platform::path(&root)?,
            workers: 2,
            exclusions: paths
                .iter()
                .map(|p| platform::path(p))
                .collect::<Result<_>>()?,
            full: true,
            publish_partial: false,
        }))
    }
}
/// The `(parent, name)` key of a stored relative path. A nested `name` keeps its leading separator,
/// so `parent||name` gives back the exact bytes.
pub(crate) fn split_path(path: &[u8]) -> (&[u8], &[u8]) {
    match path.iter().rposition(|b| *b == b'/') {
        Some(end) => path.split_at(end),
        None => (&[], path),
    }
}

pub(crate) fn row_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        path: row.get(0)?,
        parent: row.get(1)?,
        kind: row.get(2)?,
        identity: row.get(3)?,
        apparent: unsigned(row, 4)?,
        allocated: unsigned(row, 5)?,
        links: unsigned(row, 6)?,
        modified_ns: row.get(7)?,
        changed_ns: row.get(8)?,
        excluded: row.get(9)?,
    })
}

pub(crate) fn unsigned(row: &rusqlite::Row<'_>, column: usize) -> rusqlite::Result<u64> {
    let value: i64 = row.get(column)?;
    u64::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(column, value))
}
