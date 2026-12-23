use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use omg_core::{Index, ScanOptions, platform};
#[cfg(target_os = "linux")]
mod svc;
use std::{
    io::IsTerminal,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};
mod tui;
mod update;
mod web;

fn is_wsl() -> bool {
    cfg!(target_os = "linux")
        && std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .is_ok_and(|v| v.to_ascii_lowercase().contains("microsoft"))
}

/// Rust reports an MSYS or Cygwin pty (mintty) as a terminal, but it is a pipe: the console the
/// interface reads keys from never sees them, and mintty echoes them instead.
#[cfg(windows)]
fn console_input() -> bool {
    use std::os::windows::io::AsRawHandle;
    let mut mode = 0;
    unsafe {
        windows_sys::Win32::System::Console::GetConsoleMode(
            std::io::stdin().as_raw_handle(),
            &mut mode,
        ) != 0
    }
}

#[cfg(not(windows))]
fn console_input() -> bool {
    true
}

#[derive(Parser)]
#[command(name = "omg", version)]
#[cfg_attr(
    feature = "permanent-delete",
    command(
        about = "Local-first storage intelligence. Development build: permanent delete is offered on some systems, unqualified."
    )
)]
#[cfg_attr(
    not(feature = "permanent-delete"),
    command(about = "Local-first storage intelligence. Analysis-only development build.")
)]
struct Cli {
    #[arg(long, global = true)]
    state_dir: Option<PathBuf>,
    /// Service configuration file (default: $XDG_CONFIG_HOME/omg/config.toml)
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}
#[derive(Subcommand)]
enum Command {
    /// Index a folder's metadata (default: the saved root, else your home); never changes files
    Scan {
        /// Folder to scan (give the real path; on macOS /private/tmp, not /tmp)
        #[arg(long)]
        root: Option<PathBuf>,
        #[arg(long)]
        full: bool,
        /// Publish the result even if some directories were unreadable (labelled partial)
        #[arg(long)]
        accept_gaps: bool,
        /// Don't add regenerable cache folders to OMG Trash after this scan
        #[arg(long)]
        no_suggest: bool,
        /// Scanner threads (default: up to 8, based on CPU count)
        #[arg(long)]
        workers: Option<usize>,
        #[arg(long)]
        exclude: Vec<PathBuf>,
    },
    /// Summary of the published index: totals, scan state and explained estimate
    Status,
    /// Show OMG Trash (saved paths waiting for your decision; nothing has been deleted)
    Trash {
        /// Recompute scan suggestions from the current index first (no rescan)
        #[arg(long)]
        refresh: bool,
        /// Add a scanned path to OMG Trash (nothing moves or is deleted)
        #[arg(long, value_name = "PATH")]
        add: Vec<PathBuf>,
        /// Take a path back out of OMG Trash
        #[arg(long, value_name = "PATH")]
        remove: Vec<PathBuf>,
    },
    /// Open the interface in your browser, served on 127.0.0.1 only
    Web {
        /// Port to listen on (0 picks a free one)
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Print the link without opening a browser
        #[arg(long)]
        no_open: bool,
    },
    /// Finish removing rows of superseded scans (housekeeping; scans only prune for a few seconds)
    Prune,
    /// Show or set the interface colours: auto (follows the terminal), dark or light
    Theme {
        #[arg(value_parser = ["auto", "dark", "light"])]
        name: Option<String>,
    },
    /// Read-only check of this build, platform capabilities and the state directory
    Doctor {
        /// Print only JSON (for scripts)
        #[arg(long)]
        json: bool,
    },
    /// Start the scan-only background service (asks before registering it)
    Start,
    /// Stop the background service
    Stop,
    /// Background service registration and control (never cleans up files)
    Service {
        #[command(subcommand)]
        command: ServiceCommand,
    },
    /// Daily scan on macOS (launchd) or Windows (Task Scheduler); scan-only, never deletes
    Schedule {
        #[command(subcommand)]
        command: ScheduleCommand,
    },
    /// Delete what has waited in OMG Trash for a chosen period, in the background, with your permission
    AutoDelete {
        #[command(subcommand)]
        command: AutoDeleteCommand,
    },
    /// Observed free-space and growth history from local scans
    Trends {
        #[arg(long, default_value_t = 30)]
        days: u64,
    },
    /// Folders that grew between the last two complete scans, innermost first
    Grew {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Largest folders that no finding explains, with the part left after the findings inside
    Unexplained {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Largest subdirectories and files under a path in the scanned scope (subtree totals)
    Tree {
        /// Path inside the scan root (absolute or root-relative); default is the root
        path: Option<PathBuf>,
        #[arg(long, default_value_t = 25)]
        limit: usize,
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
    /// Known developer caches and large files in the index, with explanations
    Findings {
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
    /// Show, import (signed) or roll back the rule catalog
    Catalog {
        #[command(subcommand)]
        command: CatalogCommand,
    },
    /// List ignored findings, or remove one with --remove ID
    Ignores {
        #[arg(long)]
        remove: Option<i64>,
    },
    /// Record a dry-run preview for finding ids; never changes files
    Cleanup {
        #[arg(long, required = true)]
        dry_run: bool,
        #[arg(long,required=true,num_args=1..)]
        candidate: Vec<String>,
    },
    /// Preview matching findings and a fingerprint. With --confirm, permanently delete the
    /// reviewed selection without using the system Trash or Recycle Bin.
    Clean {
        /// Category to include (repeat for more), e.g. build_artifacts or package_caches
        #[arg(long, required = true)]
        category: Vec<String>,
        /// Only items unchanged for this long, as days: 30 or 30d
        #[arg(long, value_parser = parse_days)]
        older_than: Option<u64>,
        /// The fingerprint printed by the same command without --confirm
        #[arg(long)]
        confirm: Option<String>,
    },
    /// Recorded dry-run previews
    History,
    /// Unused Docker data (dangling images, build cache), found and removed through Docker itself
    Docker {
        #[command(subcommand)]
        command: Option<DockerCommand>,
    },
}

#[derive(Subcommand)]
enum ScheduleCommand {
    /// Register a daily scan for this user
    Enable {
        /// Local hour of the day to scan, 0 to 23
        #[arg(long, default_value_t = 12)]
        hour: u8,
    },
    /// Remove the daily scan
    Disable,
    /// Show whether the daily scan is registered
    Status,
}

#[derive(Subcommand)]
enum AutoDeleteCommand {
    /// Show the settings, the job and what the next run would delete
    Status {
        /// List each item in OMG Trash and why it is due, waiting, kept, changed or left for you
        #[arg(long)]
        items: bool,
    },
    /// Give permission and turn auto delete on (asks you to type yes)
    On {
        /// Days an item waits in OMG Trash before it is deleted: 1, 7, 30 or 180
        #[arg(long, value_parser = parse_period, default_value = "7")]
        every: u32,
        /// Also delete whole repositories, application data, toolchains, models, SDKs and old downloads
        #[arg(long)]
        include_risky: bool,
        /// Run on battery power too
        #[arg(long)]
        allow_battery: bool,
    },
    /// Turn auto delete off at once and remove the job; a run in progress stops before its next item
    Off,
    /// One run: scan, then delete what is due. The scheduled job runs this
    Run,
}

#[derive(Subcommand)]
enum DockerCommand {
    /// Show what a removal would include; with --confirm, remove exactly that
    Clean {
        /// Also include tagged images no container uses (they can be pulled or built again)
        #[arg(long)]
        include_unused_images: bool,
        /// Also include stopped containers (their changes outside volumes are lost)
        #[arg(long)]
        include_stopped_containers: bool,
        /// The fingerprint printed by the same command without --confirm
        #[arg(long)]
        confirm: Option<String>,
    },
}
// Only the Linux service controller (svc.rs) reads these fields.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Subcommand)]
enum ServiceCommand {
    /// Register a per-user systemd service (explicit approval required)
    Install {
        /// Also start it at login
        #[arg(long)]
        enable: bool,
        /// Approve registration non-interactively
        #[arg(long)]
        yes: bool,
    },
    /// Stop and remove the per-user registration; local state is kept
    Uninstall,
    Start {
        #[arg(long)]
        yes: bool,
    },
    Stop,
    Status,
    /// Ask a running service for a low-priority scan
    Scan,
    /// Run the service in the foreground (used by the registered unit)
    Run,
}
#[derive(Subcommand)]
enum CatalogCommand {
    Status,
    Import {
        payload: PathBuf,
        signature: PathBuf,
    },
    Rollback,
    /// Print a draft rule for a tool's store folder, read from folder listings only
    Draft {
        path: PathBuf,
    },
}
/// Live one-line progress on stderr (terminals only); the JSON report on stdout is unaffected.
struct Meter {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}
impl Meter {
    fn finish(mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
/// A path given on the command line (absolute, or relative to the working directory) as a raw
/// path relative to the scanned root. Links are not resolved.
fn trash_path(index: &omg_core::index::Index, path: &std::path::Path) -> Result<Vec<u8>> {
    let root = platform::path(
        &index
            .status()?
            .root
            .ok_or_else(|| anyhow::anyhow!("no scan yet; run `omg scan`"))?,
    )?;
    let absolute = std::path::absolute(path)?;
    let relative = absolute
        .strip_prefix(&root)
        .map_err(|_| anyhow::anyhow!("{} is outside the scanned root", path.display()))?;
    if relative.as_os_str().is_empty() || !omg_core::policy::safe_relative(relative) {
        bail!(
            "{} must be inside the scanned root without `..` components",
            path.display()
        );
    }
    platform::raw(relative)
}
/// The likely cause of unreadable folders where the platform has a known one (no paths named).
fn gap_hint() -> &'static str {
    if cfg!(target_os = "macos") {
        " macOS privacy protection can block folders such as Desktop, Documents, Downloads and the Photos and Photo Booth libraries, so their sizes are missing; allow your terminal app in System Settings › Privacy & Security › Full Disk Access (or Files and Folders), then scan again."
    } else {
        ""
    }
}
fn progress_meter(total: u64, progress: Arc<std::sync::atomic::AtomicU64>) -> Meter {
    let stop = Arc::new(AtomicBool::new(false));
    if !std::io::stderr().is_terminal() {
        return Meter { stop, handle: None };
    }
    let flag = stop.clone();
    let handle = std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let label = tui::theme::scan_label();
        let mut walked: Option<f64> = None;
        while !flag.load(std::sync::atomic::Ordering::Relaxed) {
            let raw = progress.load(std::sync::atomic::Ordering::Relaxed);
            let done = raw & !omg_core::scanner::FINISHING;
            let secs = started.elapsed().as_secs_f64().max(0.001);
            let finishing = raw & omg_core::scanner::FINISHING != 0;
            if finishing && walked.is_none() {
                walked = Some(secs);
            }
            let left = omg_core::scanner::eta(
                done,
                total,
                walked.unwrap_or(secs),
                walked.map(|w| secs - w),
            );
            let tick = (started.elapsed().as_millis() / 100) as usize;
            let detail = if finishing {
                format!(
                    "finishing up: comparing, totalling folders, saving · {done} entries · ~{left:.0}s left"
                )
            } else if total > 0 && done > 0 {
                let fraction = (done as f64 / total as f64).min(1.0);
                format!(
                    "{} {} / ~{} · ≤{:.0}% · {:.0}/s · ~{:.0}s left",
                    munch_text(fraction, tick),
                    done,
                    total,
                    fraction * 100.0,
                    done as f64 / secs,
                    left
                )
            } else {
                format!("{done} entries · {:.0}/s", done as f64 / secs)
            };
            let frame = tui::theme::FRAMES[tick % tui::theme::FRAMES.len()];
            eprint!("\r\x1b[2K{frame} {label} {detail}");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        eprint!("\r\x1b[2K");
    });
    Meter {
        stop,
        handle: Some(handle),
    }
}
/// The scan muncher for a plain terminal line: the trail and the cells ahead are dimmed.
fn munch_text(fraction: f64, tick: usize) -> String {
    use tui::theme::Munch;
    tui::theme::muncher(fraction, 12, tick)
        .into_iter()
        .map(|cell| match cell {
            Munch::Eaten | Munch::Ahead(_) => format!("\x1b[2m{}\x1b[22m", cell.glyph()),
            Munch::Head(_) => format!("\x1b[1m{}\x1b[22m", cell.glyph()),
            Munch::Blink | Munch::Spark(_) => cell.glyph(),
        })
        .collect()
}

fn main() {
    if let Err(error) = run() {
        eprintln!("omg: {error:#}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let cli = Cli::parse();
    #[cfg(target_os = "linux")]
    if matches!(
        cli.command,
        Some(Command::Start | Command::Stop | Command::Service { .. })
    ) {
        return svc::control(&cli);
    }
    #[cfg(not(target_os = "linux"))]
    if matches!(
        cli.command,
        Some(Command::Start | Command::Stop | Command::Service { .. })
    ) {
        bail!("background service is not supported on this platform");
    }
    if let Some(Command::Schedule { command }) = &cli.command {
        let state = match &cli.state_dir {
            Some(state) => state.clone(),
            None => platform::default_state()?,
        };
        return schedule(command, state);
    }
    if let Some(Command::AutoDelete { command }) = &cli.command {
        let state = match &cli.state_dir {
            Some(state) => state.clone(),
            None => platform::default_state()?,
        };
        return auto_delete(command, state);
    }
    if matches!(cli.command, Some(Command::Doctor { .. })) && !platform::supported() {
        println!("omg: this platform is not certified; native scanning and cleanup disabled");
        return Ok(());
    }
    let default_profile = cli.state_dir.as_ref().is_none_or(|dir| {
        platform::default_state()
            .is_ok_and(|d| platform::absolute(dir).ok() == platform::absolute(&d).ok())
    });
    let state = cli.state_dir.unwrap_or(platform::default_state()?);
    if let Some(Command::Doctor { json }) = cli.command {
        let mut diagnosis = omg_core::index::diagnose(&state)?;
        let home = platform::home()?;
        diagnosis["auto_delete"]["job"] = job_report(
            &home,
            omg_core::scheduled::Job::AutoDelete,
            &state,
            default_profile,
        );
        if cfg!(any(target_os = "macos", windows)) {
            diagnosis["daily_scan"] = job_report(
                &home,
                omg_core::scheduled::Job::Scan,
                &state,
                default_profile,
            );
        }
        if json {
            diagnosis["permanent_delete"] = omg_core::capability::platform_permanent_delete()
                .as_str()
                .into();
            println!("{}", serde_json::to_string_pretty(&diagnosis)?);
            return Ok(());
        }
        println!("omg: {}", serde_json::to_string_pretty(&diagnosis)?);
        let scope = if !omg_core::PERMANENT_DELETE {
            "(not included in this analysis-only build)"
        } else if cfg!(windows) {
            "(Windows: NTFS only; ReFS and FAT32 refused; cloud placeholders never deleted)"
        } else if cfg!(target_os = "macos") {
            "(macOS: APFS only; cloud placeholders, locked items and app bundles never deleted)"
        } else {
            "(Linux: ext-family, tmpfs and Btrfs only; XFS is scan-only; unknown filesystems refused)"
        };
        println!(
            "permanent delete: {} {scope}; OS Trash: {}; cloud/FUSE/remote profiles excluded",
            omg_core::capability::platform_permanent_delete().as_str(),
            omg_core::capability::os_trash().as_str()
        );
        println!(
            "auto delete: {}",
            auto_delete_line(&diagnosis["auto_delete"])
        );
        for job in [&diagnosis["auto_delete"]["job"], &diagnosis["daily_scan"]] {
            if job["executable_missing"] == true {
                println!("warning: {}", job["detail"].as_str().unwrap_or_default());
            }
        }
        #[cfg(target_os = "linux")]
        if default_profile {
            println!(
                "service: {}",
                serde_json::to_string_pretty(&svc::registration()?)?
            );
        } else {
            println!(
                "service: not checked; the background service uses the default state folder, not --state-dir"
            );
        }
        return Ok(());
    }
    // Refuse before opening state: a nonterminal run must not create or migrate anything.
    if cli.command.is_none()
        && (!std::io::stdin().is_terminal() || !std::io::stdout().is_terminal())
    {
        bail!("interactive TUI requires a terminal; use omg status or omg scan --root PATH");
    }
    if cli.command.is_none() && !console_input() {
        bail!(
            "the interactive interface needs a Windows console, but this window passes keys through a pipe \
             (Git Bash's default mintty window does). Run `winpty omg.cmd`, open Git Bash in Windows Terminal, \
             or use PowerShell or Command Prompt. Commands such as omg status and omg scan work here."
        );
    }
    let mut index = Index::open(&state)?;
    match cli.command {
        Some(Command::Scan {
            root,
            full,
            accept_gaps,
            no_suggest,
            workers,
            exclude,
        }) => {
            let saved = index.options()?;
            let root = root
                .or_else(|| saved.as_ref().map(|o| o.root.clone()))
                .unwrap_or(platform::home()?);
            let exclusions = if exclude.is_empty() {
                saved.map(|o| o.exclusions).unwrap_or_default()
            } else {
                exclude
            };
            let cancel = Arc::new(AtomicBool::new(false));
            let signal = cancel.clone();
            ctrlc::set_handler(move || signal.store(true, std::sync::atomic::Ordering::Relaxed))?;
            let options = ScanOptions {
                workers: workers.unwrap_or_else(omg_core::scanner::default_workers),
                root,
                exclusions,
                full,
                publish_partial: accept_gaps,
            };
            let progress = Arc::new(std::sync::atomic::AtomicU64::new(0));
            let meter = progress_meter(
                omg_core::scanner::estimate_entries(&index, &options.root).unwrap_or(0),
                progress.clone(),
            );
            #[cfg(target_os = "linux")]
            let report = svc::scan_with_handoff(&mut index, &options, cancel, progress);
            #[cfg(not(target_os = "linux"))]
            let report = omg_core::scanner::scan(&mut index, &options, cancel, progress);
            meter.finish();
            let report = report?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            match (report.state.as_str(), accept_gaps) {
                ("complete", _) => (),
                ("partial", true) => eprintln!(
                    "omg: published as partial: {} directories could not be read (permission or changes during scan); their sizes are shown as unknown or as a lower bound.{}",
                    report.errors,
                    gap_hint()
                ),
                ("partial", false) => bail!(
                    "scan finished with {} unreadable/changed directories and was not published; re-run with --accept-gaps to publish it labelled partial.{}",
                    report.errors,
                    gap_hint()
                ),
                _ => bail!("scan incomplete; last valid index retained"),
            }
            if !no_suggest && index.auto_trash()? {
                let listed = index.suggest(&platform::home()?)?;
                eprintln!(
                    "omg: {listed} item(s) are suggested in OMG Trash (nothing deleted; review with `omg trash`)"
                );
            }
        }
        Some(Command::Status) => {
            #[allow(unused_mut)]
            let mut value = serde_json::to_value(index.status()?)?;
            // Estimate only: deduplicated finding totals, not reclaimable or freed space.
            value["explained_estimate_bytes"] = index
                .findings(1000, 0, false)?
                .iter()
                .filter(|f| f.effective_tier != "protected")
                .map(|f| f.estimate)
                .sum::<u64>()
                .into();
            value["freed_total_bytes"] = index.freed_total()?.into();
            value["output_schema"] = omg_core::OUTPUT_SCHEMA.into();
            #[cfg(target_os = "linux")]
            {
                value["service"] = omg_core::service::daemon::health(&index)?;
            }
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        Some(Command::Trash {
            refresh,
            add,
            remove,
        }) => {
            if refresh {
                index.suggest(&platform::home()?)?;
            }
            if !add.is_empty() || !remove.is_empty() {
                let home = platform::home()?;
                for path in &add {
                    let raw = trash_path(&index, path)?;
                    let allocated = match index.subtree(&raw)? {
                        Some(totals) => totals.allocated,
                        None => {
                            index
                                .entry(&raw)?
                                .ok_or_else(|| {
                                    anyhow::anyhow!(
                                        "{} is not in the current index; rescan first",
                                        path.display()
                                    )
                                })?
                                .allocated
                        }
                    };
                    index
                        .mark(&raw, allocated, &home)
                        .with_context(|| path.display().to_string())?;
                }
                let marked = index.marked()?;
                for path in &remove {
                    let raw = trash_path(&index, path)?;
                    let item = marked
                        .iter()
                        .find(|m| m.path == raw)
                        .ok_or_else(|| anyhow::anyhow!("{} is not in OMG Trash", path.display()))?;
                    index.unmark(item.id)?;
                }
            }
            let items: Vec<_> = index
                .marked()?
                .into_iter()
                .map(|m| {
                    serde_json::json!({
                        "id": m.id,
                        "path": omg_core::display_path(&m.path),
                        "size": omg_core::bytes(m.allocated),
                        "allocated": m.allocated,
                        "source": m.source,
                        "warning": m.warning,
                    })
                })
                .collect();
            println!("{}", serde_json::to_string_pretty(&items)?);
        }
        Some(Command::Prune) => {
            let done = index.prune_stale(std::time::Duration::from_secs(600))?;
            println!(
                "{}",
                if done {
                    "nothing stale remains"
                } else {
                    "more stale data remains; run `omg prune` again"
                }
            );
        }
        Some(Command::Theme { name }) => {
            if let Some(name) = name {
                index.set_theme(&name)?;
            }
            println!("{}", index.theme()?);
        }
        Some(Command::Tree {
            path,
            limit,
            offset,
        }) => {
            let status = index.status()?;
            let root = platform::path(
                &status
                    .root
                    .clone()
                    .ok_or_else(|| anyhow::anyhow!("no scan yet; run `omg scan`"))?,
            )?;
            if !index.rollups_available()? {
                bail!("directory totals are unavailable for this index; run `omg scan` once");
            }
            let relative = match &path {
                None => PathBuf::new(),
                Some(p) if p.is_absolute() => p
                    .strip_prefix(&root)
                    .map_err(|_| anyhow::anyhow!("path is outside the scanned root"))?
                    .to_path_buf(),
                Some(p) => p.clone(),
            };
            if !relative.as_os_str().is_empty() && !omg_core::policy::safe_relative(&relative) {
                bail!("path must be inside the scanned root without `..` components");
            }
            let raw = platform::raw(&relative)?;
            let totals = index
                .subtree(&raw)?
                .ok_or_else(|| anyhow::anyhow!("not a scanned directory"))?;
            let children: Vec<_> = index
                .children(&raw, limit, offset)?
                .into_iter()
                .map(|c| {
                    serde_json::json!({
                        "path": omg_core::display_path(&c.path),
                        "kind": c.kind,
                        "allocated": c.allocated,
                        "allocated_human": c.allocated_label(),
                        "apparent": c.apparent,
                        "files": c.files,
                        "directories": c.dirs,
                        "protected_or_excluded": c.protected,
                        // Some folder at or below this one was unreadable: the numbers are a lower bound.
                        "incomplete": c.incomplete,
                        // Excluded by policy and never opened: its size is unknown.
                        "excluded": c.excluded,
                    })
                })
                .collect();
            let excluded = if raw.is_empty() {
                None
            } else {
                index.entry(&raw)?.and_then(|e| e.excluded)
            };
            let mut totals_value = serde_json::to_value(&totals)?;
            if excluded.is_some() {
                for field in ["allocated", "apparent", "files", "dirs"] {
                    totals_value[field] = serde_json::Value::Null;
                }
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "directory": omg_core::display_path(&raw),
                    // Some folder below could not be read: the totals are a lower bound.
                    "incomplete": totals.incomplete,
                    // Excluded by policy and never opened: its size is unknown.
                    "excluded": excluded,
                    "totals": totals_value,
                    "scan_state": status.last_report.as_ref().map(|r| r.state.clone()),
                    "last_successful": status.last_successful,
                    "note": "Allocated bytes from scan metadata; hard links counted once; shared/cloned blocks unknown; excluded entries are counted but not traversed.",
                    "children": children,
                }))?
            );
        }
        Some(Command::Grew { limit }) => {
            let mut value = serde_json::to_value(index.grew(limit)?)?;
            for item in value["items"].as_array_mut().into_iter().flatten() {
                let raw: Option<Vec<u8>> = serde_json::from_value(item["path"].clone()).ok();
                if let Some(raw) = raw {
                    item["path"] = omg_core::display_path(&raw).into();
                }
            }
            if value["since"].is_null() {
                eprintln!("omg: scan twice to see what grew between scans");
            }
            println!("{}", serde_json::to_string_pretty(&value)?)
        }
        Some(Command::Unexplained { limit }) => {
            let items: Vec<serde_json::Value> = index
                .unexplained(limit)?
                .into_iter()
                .map(|u| {
                    serde_json::json!({
                        "path": omg_core::display_path(&u.path),
                        "allocated": u.allocated,
                        "unexplained": u.unexplained,
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({ "items": items }))?
            )
        }
        Some(Command::Trends { days }) => {
            println!("{}", serde_json::to_string_pretty(&index.trend(days)?)?)
        }
        Some(Command::Cleanup {
            dry_run: _,
            candidate,
        }) => {
            let plan = index.preview(&candidate)?;
            index.record_preview(&plan)?;
            println!("{}", serde_json::to_string_pretty(&plan)?);
        }
        Some(Command::History) => println!("{}", serde_json::to_string_pretty(&index.history()?)?),
        Some(Command::Docker { command }) => docker(&index, command)?,
        Some(Command::Clean {
            category,
            older_than,
            confirm,
        }) => clean(index, &category, older_than, confirm)?,
        Some(Command::Findings { offset }) => {
            let mut findings = serde_json::to_value(index.findings(1000, offset, false)?)?;
            // `entry.path` stays the raw bytes (the path authority); `path` is for reading only.
            for finding in findings.as_array_mut().into_iter().flatten() {
                let raw: Option<Vec<u8>> =
                    serde_json::from_value(finding["entry"]["path"].clone()).ok();
                if let Some(raw) = raw {
                    finding["path"] = omg_core::display_path(&raw).into();
                }
            }
            println!("{}", serde_json::to_string_pretty(&findings)?);
        }
        Some(Command::Ignores { remove }) => {
            if let Some(id) = remove {
                index.remove_ignore(id)?;
            }
            println!("{}", serde_json::to_string_pretty(&index.ignores()?)?);
        }
        Some(Command::Catalog { command }) => match command {
            CatalogCommand::Status => {
                let (catalog, digest) = index.catalog()?;
                println!(
                    "catalog {} digest {} (inventory-only)",
                    catalog.version, digest
                );
            }
            CatalogCommand::Import { payload, signature } => {
                use std::io::Read;
                let mut text = String::new();
                std::fs::File::open(payload)?
                    .take((omg_core::catalog::MAX_CATALOG + 1) as u64)
                    .read_to_string(&mut text)?;
                let mut sig = vec![];
                std::fs::File::open(signature)?
                    .take(65)
                    .read_to_end(&mut sig)?;
                println!(
                    "activated verified catalog {}",
                    index.import_catalog(&text, &sig)?
                );
            }
            CatalogCommand::Rollback => {
                index.rollback_catalog()?;
                println!("rolled back to previous verified catalog");
            }
            CatalogCommand::Draft { path } => {
                print!(
                    "{}",
                    omg_core::catalog::draft_rule(&path, &omg_core::platform::home()?)?
                );
            }
        },
        None => {
            tui::run(index)?;
        }
        Some(Command::Web { port, no_open }) => {
            web::run(index, port, !no_open)?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn schedule(command: &ScheduleCommand, state: PathBuf) -> Result<()> {
    use omg_core::scheduled::{Scheduler, Spec};
    let scheduler = Scheduler::discover(&platform::home()?)?;
    match command {
        ScheduleCommand::Enable { hour } => {
            let executable = std::env::current_exe()?;
            let spec = Spec {
                job: omg_core::scheduled::Job::Scan,
                executable,
                state_dir: state,
                hour: *hour,
            };
            scheduler.enable(&spec)?;
            println!(
                "omg: a scan runs every day at {hour:02}:00 while you are signed in; it never deletes anything. Remove it with `omg schedule disable`"
            );
        }
        ScheduleCommand::Disable => {
            if scheduler.disable()? {
                println!("omg: daily scan removed");
            } else {
                println!("omg: no daily scan was registered");
            }
        }
        ScheduleCommand::Status => {
            println!("{}", serde_json::to_string_pretty(&scheduler.state()?)?)
        }
    }
    Ok(())
}

/// A scheduled job's registration for doctor. With `--state-dir` it shows only a job for that folder.
fn job_report(
    home: &std::path::Path,
    job: omg_core::scheduled::Job,
    state: &std::path::Path,
    default_profile: bool,
) -> serde_json::Value {
    match omg_core::scheduled::Scheduler::for_job(home, job).and_then(|s| s.state()) {
        Ok(found)
            if default_profile
                || found.state_dir.as_deref().is_some_and(|d| {
                    platform::absolute(d).ok() == platform::absolute(state).ok()
                }) =>
        {
            serde_json::to_value(found).unwrap_or_default()
        }
        Ok(_) => serde_json::json!({
            "registered": false,
            "detail": "no job for this state folder",
            "executable_missing": false,
        }),
        Err(error) => serde_json::json!({
            "registered": false,
            "detail": format!("{error:#}"),
            "executable_missing": false,
        }),
    }
}

fn auto_delete_line(auto: &serde_json::Value) -> String {
    if auto["enabled"] != true {
        return format!(
            "off; job {}",
            if auto["job"]["registered"] == true {
                "still registered (it does nothing; `omg auto-delete off` removes it)"
            } else {
                "not registered"
            }
        );
    }
    let last = match auto["last_run"].as_i64() {
        Some(at) => {
            let hours = (now_secs() - at).max(0) / 3600;
            if hours < 48 {
                format!("{hours} h ago")
            } else {
                format!("{} days ago", hours / 24)
            }
        }
        None => "never".into(),
    };
    format!(
        "on, every {} day(s){}{}; last run {last}; job {}",
        auto["period_days"],
        if auto["include_risky"] == true {
            ", whole repositories and app data included"
        } else {
            ""
        },
        if auto["plugged_in_only"] == true {
            ", plugged in only"
        } else {
            ""
        },
        auto["job"]["detail"].as_str().unwrap_or("unknown"),
    )
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn standing_text(standing: &omg_core::cleanup::auto::Standing) -> String {
    use omg_core::cleanup::auto::Standing;
    match standing {
        Standing::Due => "due: the next run deletes it, after checking it again".into(),
        Standing::Waiting(at) => format!(
            "waiting: due in {} day(s)",
            ((at - now_secs()).max(0) + 86_399) / 86_400
        ),
        Standing::Held => "kept: you chose to keep it out of auto delete".into(),
        Standing::NeedsPermission => {
            "left for you: a whole repository, application data or a toolchain, which needs --include-risky".into()
        }
        Standing::ByHand => {
            "left for you: large files, media, copies, app data and unknown stores are never deleted automatically".into()
        }
        Standing::Changed(why) => format!("changed: {why}; its wait starts again at the next run"),
        Standing::Unknown(why) => format!("unknown: {why}; it waits for a scan that reads it"),
    }
}

fn parse_period(text: &str) -> std::result::Result<u32, String> {
    text.strip_suffix('d')
        .unwrap_or(text)
        .parse::<u32>()
        .ok()
        .filter(|d| omg_core::cleanup::auto::PERIODS.contains(d))
        .ok_or_else(|| "choose 1, 7, 30 or 180 days".into())
}

fn auto_delete(command: &AutoDeleteCommand, state: PathBuf) -> Result<()> {
    use omg_core::scheduled::{Job, Scheduler, Spec};
    let home = platform::home()?;
    let scheduler = || Scheduler::for_job(&home, Job::AutoDelete);
    match command {
        AutoDeleteCommand::Status { items: true } => {
            let index = Index::open(&state)?;
            let rows: Vec<_> = index
                .auto_standing(&home)?
                .into_iter()
                .map(|(m, standing)| {
                    serde_json::json!({
                        "id": m.id,
                        "path": omg_core::display_path(&m.path),
                        "size": omg_core::bytes(m.allocated),
                        "allocated": m.allocated,
                        "added": m.added,
                        "explanation": standing_text(&standing),
                        "standing": standing,
                    })
                })
                .collect();
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        AutoDeleteCommand::Status { items: false } => {
            let index = Index::open(&state)?;
            let preview = index.auto_preview(&home)?;
            let job = scheduler()
                .and_then(|s| s.state())
                .map_err(|e| format!("{e:#}"));
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "settings": preview.settings,
                    "due_items": preview.due.len(),
                    "due_bytes": preview.due_bytes(),
                    "next_due": preview.next,
                    "waiting": preview.waiting,
                    "kept": preview.held,
                    "skipped": preview.excluded,
                    "job": match job {
                        Ok(job) => serde_json::to_value(job)?,
                        Err(error) => serde_json::json!({ "registered": false, "detail": error }),
                    },
                }))?
            );
        }
        AutoDeleteCommand::On {
            every,
            include_risky,
            allow_battery,
        } => {
            if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
                bail!(
                    "auto delete needs your permission in a terminal (or in the interface); it cannot be turned on from a script"
                );
            }
            let index = Index::open(&state)?;
            println!(
                "Auto delete permanently deletes items that have been in OMG Trash for {every} day(s), in the background, without asking each time.\n\
                 - Only items that have not changed since they were added; changed items wait again.\n\
                 - Every item is checked again just before deletion; protected items are never deleted.\n\
                 - {}\n\
                 - {}\n\
                 - You get a notification after each run that deletes something. Turn it off any time with `omg auto-delete off`.\n\
                 Deletion bypasses the system Trash or Recycle Bin and cannot be undone.",
                if *include_risky {
                    "Whole repositories, application data, toolchains, models, SDKs and old downloads are included."
                } else {
                    "Whole repositories, application data, toolchains, models, SDKs and old downloads are left for you."
                },
                if *allow_battery {
                    "Runs on battery power too."
                } else {
                    "Runs only while the computer is plugged in."
                }
            );
            print!("Type yes to give permission: ");
            std::io::Write::flush(&mut std::io::stdout())?;
            let mut answer = String::new();
            std::io::stdin().read_line(&mut answer)?;
            if answer.trim() != "yes" {
                println!("omg: auto delete stays off");
                return Ok(());
            }
            index.grant_auto_delete(*every, *include_risky, !*allow_battery)?;
            let spec = Spec {
                job: Job::AutoDelete,
                executable: std::env::current_exe()?,
                state_dir: state,
                hour: 0,
            };
            if let Err(error) = scheduler().and_then(|s| s.enable(&spec)) {
                index.revoke_auto_delete()?;
                return Err(
                    error.context("could not register the auto delete job; auto delete stays off")
                );
            }
            println!(
                "omg: auto delete is on. Items in OMG Trash for {every} day(s) are deleted in the background."
            );
        }
        AutoDeleteCommand::Off => {
            let index = Index::open(&state)?;
            index.revoke_auto_delete()?;
            let removed = scheduler().and_then(|s| s.disable());
            println!("omg: auto delete is off");
            if let Err(error) = removed {
                eprintln!(
                    "omg: the job could not be removed ({error:#}); it does nothing while auto delete is off"
                );
            }
        }
        AutoDeleteCommand::Run => {
            omg_core::alert::hide_console();
            let mut index = Index::open(&state)?;
            let settings = index.auto_delete()?;
            let idle = |reason: &str| {
                println!("{}", serde_json::json!({ "ran": false, "reason": reason }));
                Ok(())
            };
            if !settings.active() {
                return idle("auto delete is off");
            }
            if !index.auto_worth_scanning()? {
                return idle("nothing is due");
            }
            if settings.plugged_in_only && omg_core::alert::on_battery() == Some(true) {
                return idle("on battery power");
            }
            let saved = index.options()?;
            let options = ScanOptions {
                workers: omg_core::scanner::default_workers(),
                root: saved
                    .as_ref()
                    .map_or_else(|| home.clone(), |o| o.root.clone()),
                exclusions: saved.map(|o| o.exclusions).unwrap_or_default(),
                full: false,
                publish_partial: true,
            };
            let cancel = Arc::new(AtomicBool::new(false));
            let progress = Arc::new(std::sync::atomic::AtomicU64::new(0));
            #[cfg(target_os = "linux")]
            let report = svc::scan_with_handoff(&mut index, &options, cancel, progress)?;
            #[cfg(not(target_os = "linux"))]
            let report = omg_core::scanner::scan(&mut index, &options, cancel, progress)?;
            if !matches!(report.state.as_str(), "complete" | "partial") {
                bail!("the scan before auto delete did not finish; nothing deleted");
            }
            let outcome = index.auto_run(&home)?;
            if let Some(text) = outcome.message() {
                let _ = omg_core::alert::notify(&text);
            }
            println!("{}", serde_json::to_string_pretty(&outcome)?);
        }
    }
    Ok(())
}

fn parse_days(text: &str) -> std::result::Result<u64, String> {
    text.strip_suffix('d')
        .unwrap_or(text)
        .parse::<u64>()
        .ok()
        .filter(|d| *d <= 36_500)
        .ok_or_else(|| "give a number of days, like 30 or 30d".into())
}

fn clean(
    mut index: Index,
    categories: &[String],
    older_than: Option<u64>,
    confirm: Option<String>,
) -> Result<()> {
    let home = platform::home()?;
    let selection = index.select_for_clean(&home, categories, older_than)?;
    let Some(confirm) = confirm else {
        println!("{}", serde_json::to_string_pretty(&selection)?);
        if selection.items.is_empty() {
            eprintln!("omg: nothing matches; nothing deleted");
        } else {
            eprintln!(
                "omg: nothing deleted yet. Deletion bypasses the system Trash or Recycle Bin. To permanently delete exactly these {} item(s) ({}), run the same command with --confirm {}",
                selection.items.len(),
                omg_core::bytes(selection.bytes),
                selection.fingerprint
            );
        }
        return Ok(());
    };
    if !omg_core::PERMANENT_DELETE {
        bail!("deleting is not available in this analysis-only build");
    }
    let (plan, report) = index.clean_selection(&home, &selection, &confirm)?;
    let denied: Vec<_> = plan
        .denied
        .iter()
        .map(|(path, why)| serde_json::json!({ "path": omg_core::display_path(path), "reason": why }))
        .collect();
    let deleted: Vec<_> = report
        .deleted
        .iter()
        .map(|p| omg_core::display_path(p))
        .collect();
    let skipped: Vec<_> = report
        .skipped
        .iter()
        .map(|(path, why)| serde_json::json!({ "path": omg_core::display_path(path), "reason": why }))
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "deleted": deleted,
            "skipped": skipped,
            "refused": denied,
            "estimated_bytes": report.estimated_bytes,
            "observed_free_change": report.observed_free_change,
        }))?
    );
    eprintln!(
        "omg: deleted {} item(s), about {}; {} skipped, {} refused (see the JSON for why)",
        report.deleted.len(),
        omg_core::bytes(report.estimated_bytes),
        report.skipped.len(),
        plan.denied.len()
    );
    Ok(())
}

fn docker(index: &Index, command: Option<DockerCommand>) -> Result<()> {
    use omg_core::docker::{Engine, Kind, make_plan};
    let Some(engine) = Engine::find(&platform::home()?)? else {
        println!("{}", serde_json::json!({ "docker": "not running" }));
        eprintln!("omg: Docker isn't running on this machine; nothing to check");
        return Ok(());
    };
    let report = engine.report()?;
    let Some(DockerCommand::Clean {
        include_unused_images,
        include_stopped_containers,
        confirm,
    }) = command
    else {
        let reclaimable = report.total(&Kind::DEFAULT);
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "endpoint": report.endpoint,
                "safe_to_remove_bytes": reclaimable,
                "safe_to_remove": omg_core::bytes(reclaimable),
                "items": report.items,
                "never_touched": { "volumes": report.volumes, "volume_bytes": report.volume_bytes, "running_containers": report.running_containers },
            }))?
        );
        eprintln!("omg: nothing removed; review with `omg docker clean`");
        return Ok(());
    };
    let mut kinds = Kind::DEFAULT.to_vec();
    if include_unused_images {
        kinds.push(Kind::UnusedImage);
    }
    if include_stopped_containers {
        kinds.push(Kind::StoppedContainer);
    }
    let plan = make_plan(&report, &kinds);
    let Some(confirm) = confirm else {
        println!("{}", serde_json::to_string_pretty(&plan)?);
        if plan.items.is_empty() {
            eprintln!("omg: nothing unused to remove");
        } else {
            eprintln!(
                "omg: nothing removed yet. To remove exactly these {} item(s) ({}), run the same command with --confirm {}",
                plan.items.len(),
                omg_core::bytes(plan.bytes),
                plan.fingerprint
            );
        }
        return Ok(());
    };
    if !omg_core::PERMANENT_DELETE {
        bail!("removing is not available in this analysis-only build");
    }
    if confirm != plan.fingerprint {
        bail!(
            "Docker changed since that plan was printed, or the fingerprint is wrong; run `omg docker clean` again to review"
        );
    }
    #[cfg(feature = "permanent-delete")]
    {
        let operation = index.docker_intent(&plan)?;
        let outcome = engine.remove(&plan, &confirm)?;
        index.docker_outcome(operation, &outcome)?;
        println!("{}", serde_json::to_string_pretty(&outcome)?);
        eprintln!(
            "omg: Docker removed {} item(s), about {}; {} kept",
            outcome.removed.len(),
            omg_core::bytes(outcome.reclaimed),
            outcome.skipped.len()
        );
    }
    #[cfg(not(feature = "permanent-delete"))]
    let _ = index;
    Ok(())
}
