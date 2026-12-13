use anyhow::{Context, Result, bail};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const PACKAGE: &str = "oh-my-gigabytes";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
const INSTALL_TIMEOUT: Duration = Duration::from_secs(600);
const OUTPUT_LIMIT: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Not started through the npm launcher, or checks turned off.
    Off,
    Checking,
    Current,
    Available,
    Installing,
    Installed,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub state: State,
    pub latest: Option<String>,
    /// Whether Update can run npm itself; otherwise `command` is shown.
    pub automatic: bool,
    pub command: String,
}

impl Snapshot {
    pub fn note(&self) -> Option<String> {
        let latest = self.latest.as_deref().unwrap_or("?");
        Some(match &self.state {
            State::Available if self.automatic => {
                format!("Version {latest} is available (you have {CURRENT}).")
            }
            State::Available => format!(
                "Version {latest} is available (you have {CURRENT}). Quit omg and run: {}",
                self.command
            ),
            State::Installing => format!("Updating to {latest}…"),
            State::Installed => {
                format!("Updated to {latest}. Quit and start omg again to use it.")
            }
            State::Failed(why) => format!("Update failed: {why}"),
            _ => return None,
        })
    }
}

#[derive(Clone)]
pub struct Updater {
    inner: Arc<Mutex<Snapshot>>,
    npm: PathBuf,
    root: Option<PathBuf>,
}

impl Updater {
    /// Checks npm for a newer release in the background when omg was started by the npm launcher
    /// (it sets `OMG_NPM_ROOT`), unless `OMG_NO_UPDATE_CHECK` is set.
    pub fn start() -> Self {
        let root = std::env::var_os("OMG_NPM_ROOT")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute());
        let enabled = root.is_some() && std::env::var_os("OMG_NO_UPDATE_CHECK").is_none();
        let updater = Self::new(PathBuf::from(npm_program()), root, enabled);
        if enabled {
            let worker = updater.clone();
            std::thread::spawn(move || worker.check());
        }
        updater
    }

    #[cfg(test)]
    pub fn fixed(snapshot: Snapshot) -> Self {
        let updater = Self::new(PathBuf::from("npm"), None, false);
        *updater.lock() = snapshot;
        updater
    }

    fn new(npm: PathBuf, root: Option<PathBuf>, enabled: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Snapshot {
                state: if enabled { State::Checking } else { State::Off },
                latest: None,
                automatic: false,
                command: format!("npm install -g {PACKAGE}@latest"),
            })),
            npm,
            root,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.lock().clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Snapshot> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn check(&self) {
        let result = latest(&self.npm).map(|latest| {
            let automatic = cfg!(unix)
                && self
                    .root
                    .as_deref()
                    .is_some_and(|root| global_install(&self.npm, root));
            (latest, automatic)
        });
        let mut s = self.lock();
        match result {
            Ok((latest, automatic)) => {
                s.state = if newer(&latest, CURRENT) {
                    State::Available
                } else {
                    State::Current
                };
                s.command = format!("npm install -g {PACKAGE}@{latest}");
                s.latest = Some(latest);
                s.automatic = automatic;
            }
            // A failed check (offline, no npm) is not worth a message.
            Err(_) => s.state = State::Off,
        }
    }

    /// Runs `npm install -g oh-my-gigabytes@<latest>` in the background. Returns false when there
    /// is nothing to install or omg cannot run it itself.
    pub fn install(&self) -> bool {
        let (version, root) = {
            let mut s = self.lock();
            if !matches!(s.state, State::Available | State::Failed(_)) || !s.automatic {
                return false;
            }
            let (Some(version), Some(root)) = (s.latest.clone(), self.root.clone()) else {
                return false;
            };
            s.state = State::Installing;
            (version, root)
        };
        let worker = self.clone();
        std::thread::spawn(move || {
            let result = install(&worker.npm, &root, &version);
            worker.lock().state = match result {
                Ok(()) => State::Installed,
                Err(e) => State::Failed(format!("{e:#}")),
            };
        });
        true
    }
}

fn npm_program() -> &'static str {
    if cfg!(windows) { "npm.cmd" } else { "npm" }
}

/// Runs npm with a deadline and returns its standard output. Output is bounded.
fn run(npm: &Path, args: &[&str], timeout: Duration) -> Result<String> {
    let mut child = Command::new(npm)
        .args(args)
        .env("NO_UPDATE_NOTIFIER", "1")
        .env("npm_config_update_notifier", "false")
        .env("npm_config_fund", "false")
        .env("npm_config_audit", "false")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("could not start {}", npm.display()))?;
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            if let Some(pipe) = pipe {
                let _ = pipe.take(OUTPUT_LIMIT as u64).read_to_end(&mut text);
            }
            String::from_utf8_lossy(&text).into_owned()
        })
    };
    let out = drain(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let err = drain(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            bail!("npm did not finish in {} s", timeout.as_secs());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let (out, err) = (
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    );
    if !status.success() {
        let line = err
            .lines()
            .map(str::trim)
            .find(|l| l.contains("EACCES") || l.contains("EPERM"))
            .or_else(|| err.lines().map(str::trim).rfind(|l| !l.is_empty()))
            .unwrap_or("npm failed");
        bail!("{}", line.chars().take(200).collect::<String>());
    }
    Ok(out)
}

fn latest(npm: &Path) -> Result<String> {
    let out = run(
        npm,
        &["view", &format!("{PACKAGE}@latest"), "version"],
        CHECK_TIMEOUT,
    )?;
    let version = out.trim();
    if parse(version).is_none() {
        bail!("npm returned an unexpected version");
    }
    Ok(version.to_owned())
}

/// Whether `root` is the package folder inside npm's global `node_modules`.
fn global_install(npm: &Path, root: &Path) -> bool {
    let Ok(out) = run(npm, &["root", "-g"], CHECK_TIMEOUT) else {
        return false;
    };
    let global = PathBuf::from(out.trim());
    match (global.canonicalize(), root.canonicalize()) {
        (Ok(global), Ok(root)) => root == global.join(PACKAGE),
        _ => false,
    }
}

fn install(npm: &Path, root: &Path, version: &str) -> Result<()> {
    if parse(version).is_none() {
        bail!("unexpected version");
    }
    run(
        npm,
        &["install", "-g", &format!("{PACKAGE}@{version}")],
        INSTALL_TIMEOUT,
    )
    .map_err(|e| {
        if e.to_string().contains("EACCES") || e.to_string().contains("EPERM") {
            anyhow::anyhow!("npm cannot write to its global folder. Run it yourself: npm install -g {PACKAGE}@{version}")
        } else {
            e
        }
    })?;
    let installed = std::fs::read_to_string(root.join("package.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|v| v["version"].as_str().map(str::to_owned));
    if installed.as_deref() != Some(version) {
        bail!("npm finished, but version {version} is not installed");
    }
    Ok(())
}

/// A release version `MAJOR.MINOR.PATCH`; pre-releases are never offered.
fn parse(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.split('.');
    let mut next = || {
        parts
            .next()
            .filter(|p| !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|p| p.parse().ok())
    };
    let v = (next()?, next()?, next()?);
    parts.next().is_none().then_some(v)
}

fn newer(latest: &str, current: &str) -> bool {
    let (core, pre) = match current.split_once(['-', '+']) {
        Some((core, rest)) => (
            core,
            current.as_bytes()[core.len()] == b'-' && !rest.is_empty(),
        ),
        None => (current, false),
    };
    match (parse(latest), parse(core)) {
        (Some(l), Some(c)) => l > c || (l == c && pre),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_release_counts_as_newer() {
        assert!(newer("0.3.1", "0.3.0"));
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0.0", "0.3.0"));
        assert!(!newer("0.3.0", "0.3.0"));
        assert!(!newer("0.2.9", "0.3.0"));
        assert!(newer("0.3.0", "0.3.0-beta.2"));
        for bad in [
            "0.4.0-beta.1",
            "0.4",
            "v0.4.0",
            "0.4.0.1",
            "",
            "0.4.x",
            "1.2.3\n4",
        ] {
            assert!(!newer(bad, "0.3.0"), "{bad:?}");
        }
    }

    #[test]
    fn without_the_npm_launcher_nothing_is_checked_or_installed() {
        let updater = Updater::new(PathBuf::from("npm"), None, false);
        assert_eq!(updater.snapshot().state, State::Off);
        assert_eq!(updater.snapshot().note(), None);
        assert!(!updater.install());
    }

    #[cfg(unix)]
    fn fake_npm(dir: &Path, global: &Path, latest: &str, fails: bool) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let npm = dir.join("npm");
        let install = if fails {
            "echo 'npm error code EACCES' >&2; exit 243".to_owned()
        } else {
            format!(
                "printf '{{\"version\":\"{latest}\"}}' > '{}/{PACKAGE}/package.json'",
                global.display()
            )
        };
        std::fs::write(
            &npm,
            format!(
                "#!/bin/sh\necho \"$*\" >> '{log}'\ncase \"$1\" in\n view) echo {latest};;\n root) echo '{global}';;\n install) {install};;\nesac\n",
                log = dir.join("calls").display(),
                global = global.display(),
            ),
        )
        .unwrap();
        std::fs::set_permissions(&npm, std::fs::Permissions::from_mode(0o755)).unwrap();
        npm
    }

    #[cfg(unix)]
    fn wait(updater: &Updater, busy: State) -> Snapshot {
        let started = Instant::now();
        loop {
            let s = updater.snapshot();
            if s.state != busy || started.elapsed() > Duration::from_secs(20) {
                return s;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_global_install_finds_and_installs_the_newer_release() {
        let dir = tempfile::tempdir().unwrap();
        let global = dir.path().join("lib/node_modules");
        let root = global.join(PACKAGE);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("package.json"), "{\"version\":\"0.0.1\"}").unwrap();
        let npm = fake_npm(dir.path(), &global, "99.0.0", false);
        let updater = Updater::new(npm, Some(root.clone()), true);
        updater.check();
        let s = updater.snapshot();
        assert_eq!(
            (s.state.clone(), s.latest.as_deref()),
            (State::Available, Some("99.0.0"))
        );
        assert!(s.automatic);
        assert!(s.note().unwrap().contains("99.0.0 is available"));
        assert!(updater.install());
        let s = wait(&updater, State::Installing);
        assert_eq!(s.state, State::Installed, "{:?}", s.note());
        let calls = std::fs::read_to_string(dir.path().join("calls")).unwrap();
        assert!(
            calls.contains(&format!("install -g {PACKAGE}@99.0.0")),
            "{calls}"
        );
        assert!(!updater.install(), "nothing left to install");
    }

    #[cfg(unix)]
    #[test]
    fn an_install_npm_cannot_write_says_what_to_run() {
        let dir = tempfile::tempdir().unwrap();
        let global = dir.path().join("lib/node_modules");
        let root = global.join(PACKAGE);
        std::fs::create_dir_all(&root).unwrap();
        let npm = fake_npm(dir.path(), &global, "99.0.0", true);
        let updater = Updater::new(npm, Some(root), true);
        updater.check();
        assert!(updater.install());
        let s = wait(&updater, State::Installing);
        let State::Failed(why) = s.state else {
            panic!("{s:?}")
        };
        assert!(
            why.contains("npm install -g oh-my-gigabytes@99.0.0"),
            "{why}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_copy_outside_the_global_folder_only_shows_the_command() {
        let dir = tempfile::tempdir().unwrap();
        let global = dir.path().join("lib/node_modules");
        std::fs::create_dir_all(&global).unwrap();
        let elsewhere = dir.path().join("npx-cache").join(PACKAGE);
        std::fs::create_dir_all(&elsewhere).unwrap();
        let npm = fake_npm(dir.path(), &global, "99.0.0", false);
        let updater = Updater::new(npm, Some(elsewhere), true);
        updater.check();
        let s = updater.snapshot();
        assert_eq!(s.state, State::Available);
        assert!(!s.automatic);
        assert!(
            s.note()
                .unwrap()
                .contains("Quit omg and run: npm install -g oh-my-gigabytes@99.0.0")
        );
        assert!(!updater.install());
    }

    #[cfg(unix)]
    #[test]
    fn the_same_release_is_current() {
        let dir = tempfile::tempdir().unwrap();
        let global = dir.path().join("lib/node_modules");
        std::fs::create_dir_all(global.join(PACKAGE)).unwrap();
        let npm = fake_npm(dir.path(), &global, CURRENT, false);
        let updater = Updater::new(npm, Some(global.join(PACKAGE)), true);
        updater.check();
        assert_eq!(updater.snapshot().state, State::Current);
        assert_eq!(updater.snapshot().note(), None);
    }
}
