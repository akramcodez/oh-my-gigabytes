use super::http::{Request, Response};
use super::{hex, unhex};
use crate::tui::{render::brief, theme, worker};
use anyhow::{Result, anyhow, bail};
use omg_core::{
    Index, ScanOptions, ScanReport, catalog::Finding, cleanup::DeletePlan, cleanup::auto::Standing,
    platform, rollup::Child,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

const PAGE: &str = include_str!("assets/index.html");
const SCRIPT: &str = include_str!("assets/app.js");
const STYLE: &str = include_str!("assets/app.css");
const ICON: &str = include_str!("assets/icon.svg");

const ICON_DARK: &str = "@media (prefers-color-scheme:dark){";

/// The icon with the theme chosen in Options instead of the system's.
fn icon(dark: bool) -> String {
    let (head, tail) = ICON.split_once(ICON_DARK).expect("icon has a dark block");
    let (rules, rest) = tail.split_once("}}").expect("icon dark block closes");
    if dark {
        format!("{head}{rules}}}{rest}")
    } else {
        format!("{head}{rest}")
    }
}

type ScanResult = Result<(ScanReport, Option<usize>)>;

struct ScanJob {
    progress: Arc<AtomicU64>,
    total: u64,
    started: Instant,
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<ScanResult>,
}

type Staged = Option<omg_core::cleanup::Marked>;

pub struct Server {
    port: u16,
    home: PathBuf,
    state: PathBuf,
    token: String,
    code: Mutex<Option<String>>,
    index: Mutex<Index>,
    /// Delete plans this server issued, by fingerprint, with any path to take back out of OMG
    /// Trash if the user cancels. The page only ever sends a fingerprint back.
    plans: Mutex<HashMap<String, (DeletePlan, Staged)>>,
    docker: Mutex<Option<omg_core::docker::Plan>>,
    scan: Mutex<Option<ScanJob>>,
    notices: Mutex<Vec<String>>,
    stop: AtomicBool,
    updater: crate::update::Updater,
}

fn update_json(s: &crate::update::Snapshot) -> Value {
    use crate::update::State;
    let state = match s.state {
        State::Off => "off",
        State::Checking => "checking",
        State::Current => "current",
        State::Available => "available",
        State::Installing => "installing",
        State::Installed => "installed",
        State::Failed(_) => "failed",
    };
    json!({
        "state": state,
        "current": crate::update::CURRENT,
        "latest": s.latest,
        "automatic": s.automatic,
        "command": s.command,
        "note": s.note(),
    })
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

impl Server {
    pub fn new(index: Index, port: u16, code: String, token: String) -> Result<Self> {
        let home = platform::home().unwrap_or_default();
        let mut notices = Vec::new();
        if let Ok(Some(text)) = index.auto_take_message() {
            notices.push(text);
        }
        if let Some(warning) = worker::missing_job_warning(&index, &home) {
            notices.push(warning);
        }
        let state = index.state.clone();
        let prune = state.clone();
        std::thread::spawn(move || {
            if let Ok(index) = Index::open(&prune) {
                let _ = index.prune_stale(Duration::from_secs(120));
            }
        });
        Ok(Self {
            port,
            home,
            state,
            token,
            code: Mutex::new(Some(code)),
            index: Mutex::new(index),
            plans: Mutex::default(),
            docker: Mutex::default(),
            scan: Mutex::default(),
            notices: Mutex::new(notices),
            stop: AtomicBool::new(false),
            updater: crate::update::Updater::start(),
        })
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Stops a running scan and waits for any request that holds the index, such as a delete.
    pub fn shutdown(&self) {
        if let Some(job) = lock(&self.scan).take() {
            job.cancel.store(true, Ordering::Relaxed);
            let _ = job.handle.join();
        }
        let mut index = lock(&self.index);
        for (fingerprint, (_, undo)) in lock(&self.plans).drain() {
            index.discard_plan(&fingerprint);
            if let Err(error) = worker::undo_staging(&index, undo) {
                eprintln!("Could not undo an unfinished OMG Trash review: {error}");
            }
        }
    }

    fn host_ok(&self, host: Option<&str>) -> bool {
        let port = self.port;
        host.is_some_and(|h| h == format!("127.0.0.1:{port}") || h == format!("localhost:{port}"))
    }

    fn origin_ok(&self, origin: &str) -> bool {
        let port = self.port;
        origin == format!("http://127.0.0.1:{port}") || origin == format!("http://localhost:{port}")
    }

    pub fn handle(&self, request: &Request) -> Response {
        if !self.host_ok(request.header("host")) {
            return Response::error(421, "wrong host");
        }
        if request
            .header("origin")
            .is_some_and(|origin| !self.origin_ok(origin))
        {
            return Response::error(403, "wrong origin");
        }
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/") => Response::new(200, "text/html; charset=utf-8", PAGE),
            ("GET", "/app.js") => Response::new(200, "text/javascript; charset=utf-8", SCRIPT),
            ("GET", "/app.css") => Response::new(200, "text/css; charset=utf-8", STYLE),
            ("GET", "/icon.svg") => Response::new(200, "image/svg+xml", ICON),
            ("GET", "/icon-light.svg") => Response::new(200, "image/svg+xml", icon(false)),
            ("GET", "/icon-dark.svg") => Response::new(200, "image/svg+xml", icon(true)),
            (_, path) if path.starts_with("/api/") => self.api(request),
            _ => Response::error(404, "not found"),
        }
    }

    fn api(&self, request: &Request) -> Response {
        if request
            .header("sec-fetch-site")
            .is_some_and(|site| site != "same-origin")
        {
            return Response::error(403, "cross-site request");
        }
        match request.method.as_str() {
            "GET" => {}
            "POST" => {
                if request.header("origin").is_none() {
                    return Response::error(403, "origin required");
                }
                if !request
                    .header("content-type")
                    .is_some_and(|t| t.starts_with("application/json"))
                {
                    return Response::error(415, "JSON required");
                }
            }
            _ => return Response::error(405, "method not allowed"),
        }
        let body: Value = if request.body.is_empty() {
            Value::Null
        } else {
            match serde_json::from_slice(&request.body) {
                Ok(value) => value,
                Err(_) => return Response::error(400, "bad JSON"),
            }
        };
        if request.path == "/api/session" && request.method == "POST" {
            return self.session(&body);
        }
        let authorized = request
            .header("authorization")
            .and_then(|h| h.strip_prefix("Bearer "))
            .is_some_and(|t| same(t, &self.token));
        if !authorized {
            return Response::error(401, "not signed in");
        }
        match self.route(request, &body) {
            Ok(value) => Response::json(200, &value),
            Err(error) => Response::error(400, &format!("{error:#}")),
        }
    }

    /// Exchanges the one-time code from the link for the session token. The code works once, so a
    /// copy of the link seen later is useless.
    fn session(&self, body: &Value) -> Response {
        let mut code = lock(&self.code);
        let given = body["code"].as_str().unwrap_or_default();
        match code.as_deref() {
            Some(expected) if same(given, expected) => {
                *code = None;
                Response::json(200, &json!({ "token": self.token }))
            }
            _ => Response::error(403, "This link was used. Run omg web again for a new one."),
        }
    }

    fn route(&self, request: &Request, body: &Value) -> Result<Value> {
        let ids = |key: &str| -> Result<Vec<i64>> {
            body[key]
                .as_array()
                .ok_or_else(|| anyhow!("{key} missing"))?
                .iter()
                .map(|v| v.as_i64().ok_or_else(|| anyhow!("bad id")))
                .collect()
        };
        let path = || -> Result<Vec<u8>> { unhex(body["p"].as_str().unwrap_or_default()) };
        let bytes = || body["bytes"].as_u64().unwrap_or(0);
        let message = |text: &str| Ok(json!({ "message": text }));
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/api/summary") => self.summary(),
            ("GET", "/api/dir") => self.dir(&unhex(request.param("p").unwrap_or_default())?),
            ("GET", "/api/scan") => self.scan_status(),
            ("POST", "/api/scan") => self.start_scan(body["full"].as_bool().unwrap_or(false)),
            ("POST", "/api/scan/cancel") => {
                if let Some(job) = lock(&self.scan).as_ref() {
                    job.cancel.store(true, Ordering::Relaxed);
                }
                message("Stopping the scan.")
            }
            ("POST", "/api/trash/add") => {
                let gate = lock(&self.index).mark(&path()?, bytes(), &self.home)?;
                let note = match gate {
                    omg_core::cleanup::Gate::Warn(_) => " (inside a Git repo)",
                    _ => "",
                };
                message(&format!(
                    "Saved in OMG Trash for review{note}. No files moved."
                ))
            }
            ("POST", "/api/trash/remove") => {
                let index = lock(&self.index);
                for id in ids("ids")? {
                    index.unmark(id)?;
                }
                message("Removed from OMG Trash.")
            }
            ("POST", "/api/trash/hold") => {
                let keep = body["keep"].as_bool().unwrap_or(true);
                let id = body["id"].as_i64().ok_or_else(|| anyhow!("id missing"))?;
                lock(&self.index).hold(id, keep)?;
                message(if keep {
                    "Kept from auto delete."
                } else {
                    "Back in auto delete."
                })
            }
            ("POST", "/api/delete/prepare") => {
                let mut index = lock(&self.index);
                let (plan, undo) = if body["p"].is_string() {
                    worker::stage_delete(&mut index, &self.home, &path()?, bytes())?
                } else {
                    (index.prepare_delete(&ids("ids")?, &self.home)?, None)
                };
                drop(index);
                Ok(self.issue(plan, undo))
            }
            ("POST", "/api/delete/keeping" | "/api/delete/alone") => {
                let fingerprint = body["fingerprint"].as_str().unwrap_or_default();
                let (plan, undo) = lock(&self.plans)
                    .remove(fingerprint)
                    .ok_or_else(|| anyhow!("this review expired; open it again"))?;
                let mut index = lock(&self.index);
                index.discard_plan(fingerprint);
                let next = if request.path == "/api/delete/alone" {
                    match alone_id(&plan) {
                        Some(id) => index.prepare_delete_alone(id, &self.home),
                        None => Err(anyhow!(
                            "select one folder to delete it with the protected files inside"
                        )),
                    }
                } else {
                    index.prepare_delete_keeping_protected(&plan.requested, &self.home)
                };
                let next = match next {
                    Ok(next) => next,
                    Err(error) => {
                        worker::undo_staging(&index, undo)?;
                        return Err(error);
                    }
                };
                drop(index);
                Ok(self.issue(next, undo))
            }
            ("POST", "/api/delete/confirm") => {
                if !crate::tui::delete_available() {
                    bail!(if omg_core::PERMANENT_DELETE {
                        "Delete isn't supported here."
                    } else {
                        "Delete isn't in this build."
                    });
                }
                let fingerprint = body["fingerprint"].as_str().unwrap_or_default();
                let (plan, undo) = lock(&self.plans)
                    .remove(fingerprint)
                    .ok_or_else(|| anyhow!("this review expired; open it again"))?;
                let mut index = lock(&self.index);
                match index.delete_permanently(&plan, fingerprint, &self.home) {
                    Ok(report) => Ok(json!({ "message": deleted_message(&report) })),
                    Err(error) => {
                        worker::undo_staging(&index, undo)?;
                        Err(error)
                    }
                }
            }
            ("POST", "/api/delete/cancel") => {
                let fingerprint = body["fingerprint"].as_str().unwrap_or_default();
                let entry = lock(&self.plans).remove(fingerprint);
                let mut index = lock(&self.index);
                index.discard_plan(fingerprint);
                if let Some((_, undo)) = entry {
                    worker::undo_staging(&index, undo)?;
                }
                message("Cancelled. Nothing was deleted.")
            }
            ("POST", "/api/deleted/forget") => {
                let list = body["ids"].is_array().then(|| ids("ids")).transpose()?;
                lock(&self.index).forget_deleted(list.as_deref())?;
                message(if list.is_none() {
                    "Log cleared."
                } else {
                    "Line removed."
                })
            }
            ("POST", "/api/settings") => {
                if let Some(layout) = body.get("web_layout") {
                    if body.as_object().is_none_or(|fields| fields.len() != 1) {
                        bail!("change the layout separately");
                    }
                    lock(&self.index).set_web_layout(layout.as_str().unwrap_or_default())?;
                    return Ok(json!({}));
                }
                let on = body["auto_trash"]
                    .as_bool()
                    .ok_or_else(|| anyhow!("auto_trash missing"))?;
                lock(&self.index).set_auto_trash(on)?;
                message(if on {
                    "Scans add findings to OMG Trash."
                } else {
                    "Scans add nothing to OMG Trash."
                })
            }
            ("POST", "/api/auto/on") => {
                let days = period(body["days"].as_u64())?;
                let text = worker::grant_auto_delete(
                    &mut lock(&self.index),
                    &self.home,
                    days,
                    body["risky"].as_bool().unwrap_or(false),
                    body["plugged_in_only"].as_bool().unwrap_or(true),
                )?;
                message(&text)
            }
            ("POST", "/api/auto/off") => message(&worker::auto_delete_off(
                &mut lock(&self.index),
                &self.home,
            )?),
            ("POST", "/api/auto/tune") => {
                let days = body["days"].is_u64().then(|| period(body["days"].as_u64()));
                lock(&self.index).tune_auto_delete(
                    days.transpose()?,
                    body["plugged_in_only"].as_bool(),
                    body["narrow"].as_bool().unwrap_or(false),
                )?;
                message("Auto delete settings saved.")
            }
            ("POST", "/api/docker/plan") => self.docker_plan(),
            ("POST", "/api/docker/remove") => self.docker_remove(body),
            ("GET", "/api/update") => Ok(update_json(&self.updater.snapshot())),
            ("POST", "/api/update") => {
                if !self.updater.install() {
                    bail!("Nothing to update.");
                }
                Ok(update_json(&self.updater.snapshot()))
            }
            ("POST", "/api/stop") => {
                self.stop.store(true, Ordering::Relaxed);
                message("omg web stopped. You can close this tab.")
            }
            _ => Err(anyhow!("unknown request")),
        }
    }

    fn issue(&self, plan: DeletePlan, undo: Staged) -> Value {
        let root = self.root();
        let view = plan_json(&plan, undo.is_some(), |p| self.absolute(root.as_deref(), p));
        lock(&self.plans).insert(plan.fingerprint.clone(), (plan, undo));
        view
    }

    fn root(&self) -> Option<PathBuf> {
        let index = lock(&self.index);
        let status = index.status().ok()?;
        status.root.as_deref().and_then(|r| platform::path(r).ok())
    }

    /// An absolute path for people, with the home folder shortened to `~`.
    fn shown(&self, path: &str) -> String {
        match self.home.to_str() {
            Some(home) if !home.is_empty() && path == home => "~".into(),
            Some(home)
                if !home.is_empty()
                    && path
                        .strip_prefix(home)
                        .is_some_and(|r| r.starts_with(std::path::is_separator)) =>
            {
                format!("~{}", &path[home.len()..])
            }
            _ => path.into(),
        }
    }

    fn absolute(&self, root: Option<&Path>, relative: &[u8]) -> String {
        let rel = theme::clean(relative);
        let full = match root {
            Some(root) => root.join(&rel).display().to_string(),
            None => rel,
        };
        self.shown(&full)
    }

    fn summary(&self) -> Result<Value> {
        let index = lock(&self.index);
        let s = worker::summary(&index)?;
        let layout = index.web_layout()?;
        let marks = worker::row_marks(&index, &self.home, &s.top);
        drop(index);
        let root = s.root.clone();
        let root = root.as_deref();
        let at = |rel: &[u8]| self.absolute(root, rel);
        let now = omg_core::now();
        let report = s.status.last_report.as_ref();
        let findings: Vec<Value> = s
            .findings
            .iter()
            .map(|f| finding_json(f, at(&f.entry.path)))
            .collect();
        let marked: Vec<Value> = s
            .marked
            .iter()
            .map(|m| {
                let standing = s.auto.standings.get(&m.id);
                json!({
                    "id": m.id,
                    "p": hex(&m.path),
                    "path": at(&m.path),
                    "kind": m.kind,
                    "bytes": m.allocated,
                    "size": omg_core::bytes(m.allocated),
                    "added": m.added,
                    "warning": m.warning,
                    "source": m.source,
                    "hold": m.hold,
                    "standing": standing.map(|st| standing_label(st, now)),
                })
            })
            .collect();
        let settings = s.auto.settings.clone();
        let auto_on = settings.as_ref().is_some_and(|a| a.active());
        Ok(json!({
            "root": root.map(|r| self.shown(&r.display().to_string())),
            "scanned": s.status.last_successful,
            "scan_state": report.map(|r| r.state.clone()),
            "entries": s.status.entries,
            "unreadable": report.map(|r| r.errors),
            "volume": s.volume.map(|(capacity, used)| json!({
                "capacity": capacity,
                "used": used,
                "label": format!("{} of {} used", omg_core::bytes(used), omg_core::bytes(capacity)),
                "free": omg_core::bytes(capacity.saturating_sub(used)),
            })),
            "indexed": omg_core::bytes(s.status.unique_allocated),
            "indexed_bytes": s.status.unique_allocated,
            "rollups": s.rollups,
            "trend": s.trend_delta.map(signed),
            "freed": omg_core::bytes(s.freed),
            "auto_trash": s.auto_trash,
            "web_layout": layout,
            "delete_available": crate::tui::delete_available(),
            "top": s.top.iter().zip(&marks).map(|(c, m)| child_json(c, m, at(&c.path))).collect::<Vec<_>>(),
            "grew": s.grew.iter().map(|g| json!({
                "path": at(&g.path),
                "size": omg_core::bytes(g.allocated),
                "change": signed(g.change),
                "new": g.new,
            })).collect::<Vec<_>>(),
            "findings": findings,
            "marked": marked,
            "marked_size": omg_core::bytes(s.marked.iter().map(|m| m.allocated).sum()),
            "deleted": s.deleted.iter().map(|d| json!({
                "id": d.id,
                "at": d.at,
                "source": d.source,
                "path": if d.source == "docker" {
                    format!("Docker {}", theme::clean(&d.path))
                } else {
                    self.shown(&theme::clean(&d.path))
                },
                "size": omg_core::bytes(d.bytes),
            })).collect::<Vec<_>>(),
            "deleted_days": omg_core::index::DELETED_LOG_DAYS,
            "auto": {
                "on": auto_on,
                "days": settings.as_ref().map(|a| a.period_days),
                "period": settings.as_ref().map(|a| crate::tui::period_name(a.period_days)),
                "risky": settings.as_ref().is_some_and(|a| a.include_risky),
                "plugged_in_only": settings.as_ref().is_none_or(|a| a.plugged_in_only),
                "last_run": settings.as_ref().and_then(|a| a.last_run),
                "next": crate::tui::auto_next_line(&s.auto, now),
                "waiting": s.auto.waiting,
                "held": s.auto.held,
            },
            "notices": std::mem::take(&mut *lock(&self.notices)),
        }))
    }

    fn dir(&self, path: &[u8]) -> Result<Value> {
        let index = lock(&self.index);
        if !path.is_empty() && index.entry(path)?.is_none_or(|e| e.kind != "directory") {
            bail!("That folder is not in the index.");
        }
        let children = index.children(path, 500, 0)?;
        let total = index.subtree(path)?;
        let marks = worker::row_marks(&index, &self.home, &children);
        drop(index);
        let root = self.root();
        let mut crumbs = vec![
            json!({ "name": root.as_deref().map(|r| self.shown(&r.display().to_string())).unwrap_or_else(|| "root".into()), "p": "" }),
        ];
        let mut at = 0;
        while let Some(next) = path[at..].iter().skip(1).position(|b| *b == b'/') {
            let end = at + 1 + next;
            crumbs.push(json!({ "name": basename(&path[at..end]), "p": hex(&path[..end]) }));
            at = end;
        }
        if !path.is_empty() {
            crumbs.push(json!({ "name": basename(&path[at..]), "p": hex(path) }));
        }
        Ok(json!({
            "p": hex(path),
            "path": self.absolute(root.as_deref(), path),
            "crumbs": crumbs,
            "total": total.map(|t| json!({
                "bytes": t.allocated,
                "size": omg_core::bytes(t.allocated),
                "files": t.files,
                "dirs": t.dirs,
                "incomplete": t.incomplete,
            })),
            "children": children.iter().zip(&marks).map(|(c, m)| {
                child_json(c, m, self.absolute(root.as_deref(), &c.path))
            }).collect::<Vec<_>>(),
        }))
    }

    fn scan_status(&self) -> Result<Value> {
        let mut job = lock(&self.scan);
        if job.as_ref().is_some_and(|j| j.handle.is_finished()) {
            let finished = job.take().expect("checked above");
            let mut result = json!({
                "running": false, "done": true, "state": "failed",
                "seconds": finished.started.elapsed().as_secs(),
            });
            let text = match finished.handle.join() {
                Ok(Ok((r, suggested))) => {
                    result["state"] = json!(r.state);
                    result["progress"] = json!(r.entries);
                    format!(
                        "Scan {}: {} entries, {} unreadable folders.{}",
                        r.state,
                        theme::count(r.entries),
                        r.errors,
                        suggested
                            .map(|n| format!(" {n} in OMG Trash."))
                            .unwrap_or_default(),
                    )
                }
                Ok(Err(error)) => format!("Scan failed: {error:#}"),
                Err(_) => "Scan failed.".into(),
            };
            result["message"] = text.into();
            return Ok(result);
        }
        if let Some(j) = job.as_ref() {
            let raw = j.progress.load(Ordering::Relaxed);
            return Ok(json!({
                "running": true,
                "progress": raw & !omg_core::scanner::FINISHING,
                "finishing": raw & omg_core::scanner::FINISHING != 0,
                "total": j.total,
                "seconds": j.started.elapsed().as_secs(),
            }));
        }
        drop(job);
        if let Some(other) = lock(&self.index).running_scan()? {
            return Ok(json!({
                "running": false,
                "other": true,
                "progress": other.progress,
                "total": other.estimated_total,
            }));
        }
        Ok(json!({ "running": false }))
    }

    fn start_scan(&self, full: bool) -> Result<Value> {
        let mut job = lock(&self.scan);
        if job.is_some() {
            bail!("A scan is already running.");
        }
        let (mut options, total) = {
            let index = lock(&self.index);
            if index.running_scan()?.is_some() {
                bail!("Another scan is running.");
            }
            let options = index.options()?.unwrap_or(ScanOptions {
                root: platform::home()?,
                workers: 2,
                exclusions: vec![],
                full: true,
                publish_partial: false,
            });
            let total = omg_core::scanner::estimate_entries(&index, &options.root).unwrap_or(0);
            (options, total)
        };
        options.workers = omg_core::scanner::default_workers();
        options.full = full || options.full;
        options.publish_partial = true;
        let progress = Arc::new(AtomicU64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (state, flag, counter) = (self.state.clone(), cancel.clone(), progress.clone());
        let handle = std::thread::spawn(move || -> ScanResult {
            let mut index = Index::open(&state)?;
            let waited = Instant::now();
            let report = loop {
                match omg_core::scanner::scan(&mut index, &options, flag.clone(), counter.clone()) {
                    Err(error)
                        if error.downcast_ref::<omg_core::index::Busy>().is_some()
                            && waited.elapsed() < omg_core::index::LOCK_WAIT =>
                    {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    result => break result?,
                }
            };
            let published = matches!(report.state.as_str(), "complete" | "partial");
            let suggested = if published && index.auto_trash()? {
                Some(index.suggest(&platform::home()?)?)
            } else {
                None
            };
            Ok((report, suggested))
        });
        *job = Some(ScanJob {
            progress,
            total,
            started: Instant::now(),
            cancel,
            handle,
        });
        Ok(json!({ "message": "Scanning." }))
    }

    fn docker_plan(&self) -> Result<Value> {
        let Some(engine) = omg_core::docker::Engine::find(&self.home)? else {
            return Ok(json!({ "message": "Docker isn't running." }));
        };
        let report = engine.report()?;
        let plan = omg_core::docker::make_plan(&report, &omg_core::docker::Kind::DEFAULT);
        let kept = crate::tui::docker_kept(&report);
        if plan.items.is_empty() {
            return Ok(json!({ "message": format!("Docker: nothing to remove. {kept}") }));
        }
        let view = json!({
            "fingerprint": plan.fingerprint,
            "count": plan.items.len(),
            "size": omg_core::bytes(plan.bytes),
            "items": plan.items.iter().map(|i| json!({
                "kind": i.kind.label(),
                "name": theme::clean(i.name.as_bytes()),
                "size": omg_core::bytes(i.bytes),
            })).collect::<Vec<_>>(),
            "kept": kept,
            "slow": cfg!(any(target_os = "macos", windows)),
        });
        *lock(&self.docker) = Some(plan);
        Ok(json!({ "docker": view }))
    }

    #[cfg(feature = "permanent-delete")]
    fn docker_remove(&self, body: &Value) -> Result<Value> {
        let fingerprint = body["fingerprint"].as_str().unwrap_or_default();
        let plan = lock(&self.docker)
            .take()
            .filter(|p| same(&p.fingerprint, fingerprint))
            .ok_or_else(|| anyhow!("this review expired; open it again"))?;
        let Some(engine) = omg_core::docker::Engine::find(&self.home)? else {
            bail!("Docker stopped; nothing was removed");
        };
        if engine.endpoint() != plan.endpoint {
            bail!("a different Docker is running now; nothing was removed");
        }
        let index = lock(&self.index);
        let operation = index.docker_intent(&plan)?;
        let outcome = engine.remove(&plan, &plan.fingerprint)?;
        index.docker_outcome(operation, &outcome)?;
        Ok(json!({ "message": format!(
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
        )}))
    }

    #[cfg(not(feature = "permanent-delete"))]
    fn docker_remove(&self, _: &Value) -> Result<Value> {
        bail!("removing is not available in this build")
    }
}

fn period(days: Option<u64>) -> Result<u32> {
    match days {
        Some(d @ (1 | 7 | 30 | 180)) => Ok(d as u32),
        _ => bail!("period must be 1, 7, 30 or 180 days"),
    }
}

fn signed(change: i64) -> String {
    format!(
        "{}{}",
        if change >= 0 { "+" } else { "−" },
        omg_core::bytes(change.unsigned_abs())
    )
}

fn standing_label(standing: &Standing, now: i64) -> String {
    match standing {
        Standing::Due => "auto delete: next run".into(),
        Standing::Waiting(at) => format!(
            "auto delete in {} day(s)",
            ((at - now).max(0) + 86_399) / 86_400
        ),
        Standing::Held => "kept from auto delete".into(),
        Standing::NeedsPermission => "left for you".into(),
        Standing::ByHand => "delete by hand".into(),
        Standing::Changed(_) => "changed, waits again".into(),
        Standing::Unknown(_) => "not fully scanned, waits".into(),
    }
}

fn basename(path: &[u8]) -> String {
    theme::clean(path.rsplit(|&b| b == b'/').next().unwrap_or(path))
}

fn child_json(child: &Child, mark: &worker::RowMark, path: String) -> Value {
    let (state, why) = match mark {
        worker::RowMark::Deletable => ("deletable", None),
        worker::RowMark::Regenerable => ("regenerable", None),
        worker::RowMark::Warn(why) => ("warn", Some(why.clone())),
        worker::RowMark::Locked(why) => ("locked", Some(why.clone())),
    };
    json!({
        "path": path,
        "p": hex(&child.path),
        "name": basename(&child.path),
        "dir": child.kind == "directory",
        "bytes": child.allocated,
        "size": child.allocated_label(),
        "files": child.files,
        "dirs": child.dirs,
        "newest": child.newest,
        "excluded": child.excluded,
        "incomplete": child.incomplete,
        "mark": state,
        "why": why,
    })
}

fn finding_json(f: &Finding, path: String) -> Value {
    json!({
        "id": f.id,
        "p": hex(&f.entry.path),
        "path": path,
        "name": f.rule.name,
        "dir": f.entry.kind == "directory",
        "category": f.rule.category,
        "tier": f.effective_tier,
        "bytes": f.estimate,
        "size": omg_core::bytes(f.estimate),
        "reason": brief(&f.reason),
        "detail": f.reason,
        "side_effects": f.rule.side_effects,
        "regeneration": f.rule.regeneration,
        "warnings": f.rule.warnings,
        "changed": f.subtree.as_ref().map(|t| t.newest).filter(|n| *n > 0).unwrap_or(f.entry.modified_ns / 1_000_000_000),
    })
}

fn alone_id(plan: &DeletePlan) -> Option<i64> {
    match plan.alone.as_slice() {
        [id] if plan.items.is_empty() && plan.requested == [*id] => Some(*id),
        _ => None,
    }
}

fn plan_json(plan: &DeletePlan, staged: bool, at: impl Fn(&[u8]) -> String) -> Value {
    let (kept, skipped): (Vec<_>, Vec<_>) = plan
        .denied
        .iter()
        .partition(|(_, reason)| reason.starts_with("kept:"));
    json!({
        "fingerprint": plan.fingerprint,
        "count": plan.items.len(),
        "size": omg_core::bytes(plan.estimated),
        "whole_refused": plan.items.is_empty() && !plan.keepable.is_empty(),
        "items": plan.items.iter().map(|i| json!({
            "path": at(&i.path),
            "size": omg_core::bytes(i.allocated),
            "warning": i.warning,
        })).collect::<Vec<_>>(),
        "skipped": skipped.iter().map(|(p, why)| json!({ "path": at(p), "why": why })).collect::<Vec<_>>(),
        "kept": kept.len(),
        "kept_example": kept.first().map(|(p, _)| at(p)),
        "keepable": !plan.keepable.is_empty(),
        "alone": alone_id(plan).is_some(),
        "individual": if plan.requested.len() > 1 { plan.alone.as_slice() } else { &[] },
        "with_protected": plan.with_protected,
        "protected": plan.protected.iter().map(|p| at(p)).collect::<Vec<_>>(),
        "protected_count": plan.protected.len(),
        "undo": u8::from(staged),
    })
}

fn deleted_message(report: &omg_core::cleanup::DeleteReport) -> String {
    let observed = report
        .observed_free_change
        .map(|d| format!(" · free space {}", signed(d)))
        .unwrap_or_default();
    let (kept, skipped): (Vec<_>, Vec<_>) = report
        .skipped
        .iter()
        .partition(|(_, reason)| reason.starts_with("kept:"));
    format!(
        "Deleted {} item(s), ≈ {}{observed}{}{}{}{}",
        report.deleted.len(),
        omg_core::bytes(report.estimated_bytes),
        crate::tui::space_note(report.estimated_bytes, report.observed_free_change),
        if report.needs_reconcile {
            " · rescan to refresh totals"
        } else {
            ""
        },
        if kept.is_empty() {
            String::new()
        } else {
            format!(" · kept {} protected item(s) in place", kept.len())
        },
        crate::tui::skipped_note(&skipped),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: &str = "http://127.0.0.1:4100";

    fn private_index() -> (Index, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        let state = std::fs::canonicalize(dir.path()).unwrap().join("state");
        #[cfg(windows)]
        let state = dir.path().join("state");
        std::fs::create_dir(&state).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        #[cfg(windows)]
        omg_core::platform::windows_state::protect(&state).unwrap();
        (Index::open(&state).unwrap(), dir)
    }

    fn test_server(index: Index) -> Server {
        Server::new(index, 4100, "c".repeat(64), "t".repeat(64)).unwrap()
    }

    fn server() -> (Server, tempfile::TempDir) {
        let (index, dir) = private_index();
        (test_server(index), dir)
    }

    #[test]
    fn the_icon_follows_the_chosen_theme() {
        let (light, dark) = (icon(false), icon(true));
        assert!(!light.contains("@media") && !dark.contains("@media"));
        assert!(!light.contains("#0b0b0e"));
        assert!(
            dark.contains("<style>.bg{fill:#f4f2ec}")
                && dark.contains(".bg{fill:#0b0b0e}")
                && dark.contains("#e6e5ee}</style>")
        );
    }

    fn get(server: &Server, path: &str, headers: &[(&str, &str)]) -> Response {
        server.handle(&Request::new("GET", path, headers, b""))
    }

    fn post(server: &Server, path: &str, extra: &[(&str, &str)], body: &str) -> Response {
        let mut headers = vec![
            ("Host", "127.0.0.1:4100"),
            ("Origin", ORIGIN),
            ("Content-Type", "application/json"),
            ("Sec-Fetch-Site", "same-origin"),
        ];
        headers.extend_from_slice(extra);
        server.handle(&Request::new("POST", path, &headers, body.as_bytes()))
    }

    fn body(response: &Response) -> Value {
        serde_json::from_slice(&response.body).unwrap()
    }

    #[test]
    fn serves_the_page_only_to_its_own_host() {
        let (server, _dir) = server();
        assert_eq!(get(&server, "/", &[("Host", "127.0.0.1:4100")]).status, 200);
        assert_eq!(
            get(&server, "/app.js", &[("Host", "localhost:4100")]).status,
            200
        );
        assert_eq!(get(&server, "/", &[("Host", "evil.test:4100")]).status, 421);
        assert_eq!(get(&server, "/", &[("Host", "127.0.0.1:9999")]).status, 421);
        assert_eq!(get(&server, "/", &[]).status, 421);
        let other = [("Host", "127.0.0.1:4100"), ("Origin", "http://evil.test")];
        assert_eq!(get(&server, "/", &other).status, 403);
    }

    #[test]
    fn the_link_code_works_once_and_the_api_needs_the_token() {
        let (server, _dir) = server();
        let bearer = format!("Bearer {}", "t".repeat(64));
        let auth = [("Authorization", bearer.as_str())];
        let host = [("Host", "127.0.0.1:4100")];
        assert_eq!(get(&server, "/api/summary", &host).status, 401);
        let wrong = format!("{{\"code\":\"{}\"}}", "d".repeat(64));
        assert_eq!(post(&server, "/api/session", &[], &wrong).status, 403);
        let code = format!("{{\"code\":\"{}\"}}", "c".repeat(64));
        let first = post(&server, "/api/session", &[], &code);
        assert_eq!(first.status, 200);
        assert_eq!(body(&first)["token"], "t".repeat(64));
        assert_eq!(post(&server, "/api/session", &[], &code).status, 403);
        let with_token = [host[0], auth[0]];
        let summary = get(&server, "/api/summary", &with_token);
        assert_eq!(summary.status, 200, "{:?}", body(&summary));
        assert!(body(&summary)["findings"].is_array());
        let bad = [host[0], ("Authorization", "Bearer nope")];
        assert_eq!(get(&server, "/api/summary", &bad).status, 401);
    }

    #[test]
    fn posts_must_come_from_this_page() {
        let (server, _dir) = server();
        let bearer = format!("Bearer {}", "t".repeat(64));
        let auth = ("Authorization", bearer.as_str());
        let ok = post(&server, "/api/settings", &[auth], "{\"auto_trash\":false}");
        assert_eq!(ok.status, 200);
        assert!(!server.summary().unwrap()["auto_trash"].as_bool().unwrap());
        let plain = [
            ("Host", "127.0.0.1:4100"),
            ("Origin", ORIGIN),
            ("Content-Type", "text/plain"),
            auth,
        ];
        let text = Request::new("POST", "/api/settings", &plain, b"{\"auto_trash\":true}");
        assert_eq!(server.handle(&text).status, 415);
        let no_origin = [
            ("Host", "127.0.0.1:4100"),
            ("Content-Type", "application/json"),
            auth,
        ];
        let bare = Request::new(
            "POST",
            "/api/settings",
            &no_origin,
            b"{\"auto_trash\":true}",
        );
        assert_eq!(server.handle(&bare).status, 403);
        let cross_site = [
            ("Host", "127.0.0.1:4100"),
            ("Origin", ORIGIN),
            ("Content-Type", "application/json"),
            ("Sec-Fetch-Site", "cross-site"),
            auth,
        ];
        let cross = Request::new(
            "POST",
            "/api/settings",
            &cross_site,
            b"{\"auto_trash\":true}",
        );
        assert_eq!(server.handle(&cross).status, 403);
        assert!(!server.summary().unwrap()["auto_trash"].as_bool().unwrap());
    }

    #[test]
    fn scan_status_distinguishes_completion_from_partial_and_cancelled_scans() {
        let (server, _dir) = server();
        for state in ["complete", "partial", "cancelled"] {
            let report = ScanReport {
                state: state.into(),
                entries: 123,
                ..ScanReport::default()
            };
            *lock(&server.scan) = Some(ScanJob {
                progress: Arc::default(),
                total: 0,
                started: Instant::now(),
                cancel: Arc::default(),
                handle: std::thread::spawn(move || Ok((report, None))),
            });
            let status = loop {
                let status = server.scan_status().unwrap();
                if status["running"] == false {
                    break status;
                }
                std::thread::sleep(Duration::from_millis(1));
            };
            assert_eq!(status["state"], state);
            assert_eq!(status["progress"], 123);
            assert!(status["seconds"].is_u64());
        }
    }

    #[test]
    fn browse_layout_persists_without_changing_cleanup_settings() {
        let (server, _dir) = server();
        let bearer = format!("Bearer {}", "t".repeat(64));
        let auth = ("Authorization", bearer.as_str());
        let settings = |body| post(&server, "/api/settings", &[auth], body).status;
        let before = server.summary().unwrap();
        assert_eq!(before["web_layout"], "ruler");
        assert_eq!(settings(r#"{"web_layout":"map"}"#), 200);
        assert_eq!(server.summary().unwrap()["web_layout"], "map");
        assert_eq!(settings(r#"{"web_layout":"columns"}"#), 200);
        assert_eq!(settings(r#"{"web_layout":"unknown"}"#), 400);
        assert_eq!(settings(r#"{"web_layout":"map","auto_trash":false}"#), 400);
        let reopened = Index::open(&server.state).unwrap();
        assert_eq!(reopened.web_layout().unwrap(), "columns");
        assert_eq!(
            server.summary().unwrap()["auto_trash"],
            before["auto_trash"]
        );
    }

    fn scanned_project() -> (Index, tempfile::TempDir) {
        let (mut index, dir) = private_index();
        let home = index.state.parent().unwrap().join("home");
        std::fs::create_dir_all(dir.path().join("home/project/empty")).unwrap();
        // Build output stays eligible for review even when TEMP is inside a Git checkout.
        std::fs::create_dir_all(dir.path().join("home/project/target")).unwrap();
        std::fs::create_dir_all(dir.path().join("home/project/skip")).unwrap();
        let options = ScanOptions {
            exclusions: vec![home.join("project").join("skip")],
            root: home,
            workers: 1,
            full: true,
            publish_partial: false,
        };
        omg_core::scanner::scan(&mut index, &options, Arc::default(), Arc::default()).unwrap();
        (index, dir)
    }

    #[test]
    fn housekeeping_is_not_another_scan() {
        let (index, _dir) = scanned_project();
        index.set_auto_trash(false).unwrap();
        assert_eq!(
            index.options().unwrap().unwrap().root,
            index.state.parent().unwrap().join("home")
        );
        let owner = omg_core::index::lock(&index.state, "scan.lock").unwrap();
        let server = test_server(index);
        assert_eq!(server.scan_status().unwrap(), json!({ "running": false }));
        server.start_scan(true).unwrap();
        drop(owner);
        let job = lock(&server.scan).take().unwrap();
        let (report, _) = job.handle.join().unwrap().unwrap();
        assert_eq!(report.state, "complete");
    }

    #[test]
    fn browse_distinguishes_excluded_folders_from_empty_ones() {
        let (index, _dir) = scanned_project();
        let mut server = test_server(index);
        server.home = server.state.parent().unwrap().join("home");
        let top = server.summary().unwrap()["top"].clone();
        assert_eq!(top, server.dir(b"").unwrap()["children"]);
        assert!(top[0]["mark"].as_str().is_some_and(|m| !m.is_empty()));
        let folder = server.dir(b"project").unwrap();
        assert_eq!(folder["total"]["incomplete"], false);
        let rows = folder["children"].as_array().unwrap();
        let empty = rows.iter().find(|r| r["name"] == "empty").unwrap();
        assert_eq!(empty["p"], hex(b"project/empty"));
        assert_eq!(
            empty["path"],
            Path::new("~")
                .join("project")
                .join("empty")
                .display()
                .to_string()
        );
        assert_eq!(empty["excluded"], false);
        assert_eq!(empty["incomplete"], false);
        let skipped = rows.iter().find(|r| r["name"] == "skip").unwrap();
        assert_eq!(skipped["excluded"], true);
        assert_eq!(skipped["size"], "not scanned");
    }

    #[test]
    fn review_lists_every_protected_path_in_the_plan() {
        let plan = DeletePlan {
            fingerprint: "test".into(),
            items: vec![],
            denied: vec![],
            estimated: 0,
            created: 0,
            keepable: vec![],
            requested: vec![1],
            alone: vec![],
            with_protected: true,
            protected: (0..60)
                .map(|i| format!("release/{i}.pem").into_bytes())
                .collect(),
        };
        let shown = plan_json(&plan, false, theme::clean);
        assert_eq!(shown["protected_count"], 60);
        assert_eq!(shown["protected"].as_array().unwrap().len(), 60);
        assert_eq!(shown["protected"][59], theme::clean(b"release/59.pem"));

        let mut candidate = DeletePlan {
            alone: vec![1],
            with_protected: false,
            ..plan
        };
        assert_eq!(alone_id(&candidate), Some(1));
        candidate.requested.push(2);
        assert_eq!(alone_id(&candidate), None);
        let mixed = plan_json(&candidate, false, theme::clean);
        assert_eq!(mixed["individual"], json!([1]));
        assert_eq!(mixed["alone"], false);
    }

    #[cfg(feature = "permanent-delete")]
    #[test]
    fn cancelling_a_direct_review_preserves_previously_saved_items() {
        let (index, _dir) = scanned_project();
        let mut server = test_server(index);
        server.home = server.state.parent().unwrap().join("home");
        let bearer = format!("Bearer {}", "t".repeat(64));
        let auth = ("Authorization", bearer.as_str());
        let review = || {
            let payload = json!({"p": hex(b"project/target"), "bytes": 123});
            let plan = body(&post(
                &server,
                "/api/delete/prepare",
                &[auth],
                &payload.to_string(),
            ));
            assert_eq!(plan["count"], 1, "{plan}");
            let cancel = json!({"fingerprint": plan["fingerprint"]});
            assert_eq!(
                post(&server, "/api/delete/cancel", &[auth], &cancel.to_string()).status,
                200
            );
        };
        review();
        assert!(lock(&server.index).marked().unwrap().is_empty());
        lock(&server.index)
            .mark(b"project/target", 456, &server.home)
            .unwrap();
        review();
        let saved = lock(&server.index).marked().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].allocated, 456);
        let mut replaced = saved[0].clone();
        replaced.identity.push('x');
        lock(&server.index).undo_staging(&replaced).unwrap();
        assert_eq!(lock(&server.index).marked().unwrap().len(), 1);
        assert!(server.home.join("project/target").exists());
        let payload = json!({"p": hex(b"project/target")});
        lock(&server.index).unmark(saved[0].id).unwrap();
        let prepare = || {
            body(&post(
                &server,
                "/api/delete/prepare",
                &[auth],
                &payload.to_string(),
            ))
        };
        let plan = prepare();
        let fingerprint = plan["fingerprint"].as_str().unwrap();
        // Simulate the core expiring a plan while the browser still has the dialog open.
        lock(&server.index).discard_plan(fingerprint);
        let confirmation = json!({"fingerprint": fingerprint});
        assert_eq!(
            post(
                &server,
                "/api/delete/confirm",
                &[auth],
                &confirmation.to_string()
            )
            .status,
            400
        );
        assert!(lock(&server.index).marked().unwrap().is_empty());
        assert!(server.home.join("project/target").exists());
        assert_eq!(prepare()["undo"], 1);
        server.shutdown();
        assert!(lock(&server.index).marked().unwrap().is_empty());
    }

    #[test]
    fn delete_reviews_live_on_the_server() {
        let (server, _dir) = server();
        let bearer = format!("Bearer {}", "t".repeat(64));
        let auth = ("Authorization", bearer.as_str());
        let forged = post(
            &server,
            "/api/delete/confirm",
            &[auth],
            "{\"fingerprint\":\"abc\"}",
        );
        if crate::tui::delete_available() {
            assert_eq!(forged.status, 400);
            assert!(body(&forged)["error"].as_str().unwrap().contains("expired"));
        }
        let alone = post(
            &server,
            "/api/delete/alone",
            &[auth],
            "{\"fingerprint\":\"abc\"}",
        );
        if crate::tui::delete_available() {
            assert_eq!(
                alone.status, 400,
                "a forged plan never reaches a delete on its own"
            );
        }
        let cancelled = post(
            &server,
            "/api/delete/cancel",
            &[auth],
            "{\"fingerprint\":\"abc\"}",
        );
        assert_eq!(
            body(&cancelled)["message"],
            "Cancelled. Nothing was deleted."
        );
        assert_eq!(
            post(&server, "/api/auto/on", &[auth], "{\"days\":3}").status,
            400
        );
        let update = get(&server, "/api/update", &[("Host", "127.0.0.1:4100"), auth]);
        assert_eq!(update.status, 200);
        assert_eq!(body(&update)["current"], crate::update::CURRENT);
        assert_eq!(post(&server, "/api/update", &[auth], "{}").status, 400);
        assert_eq!(post(&server, "/api/update", &[], "{}").status, 401);
    }
}
