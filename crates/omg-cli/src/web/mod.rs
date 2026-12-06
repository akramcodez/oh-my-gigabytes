//! `omg web`: the interface in a browser. The server listens on 127.0.0.1 only. The page gets a
//! session token once, in exchange for a one-time code in the link that `omg web` prints and
//! opens; every API call must carry that token, and Host and Origin must name this server, so
//! other sites (including DNS rebinding) cannot drive it. Deleting goes through the same plan,
//! confirmation and `cleanup.rs` path as the terminal interface.
mod api;
mod http;

use anyhow::{Context, Result};
use omg_core::Index;
use std::{
    net::{Ipv4Addr, TcpListener},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

const MAX_CONNECTIONS: usize = 32;

pub fn run(index: Index, port: u16, open: bool) -> Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .with_context(|| format!("cannot listen on 127.0.0.1:{port}"))?;
    let port = listener.local_addr()?.port();
    let code = random_hex()?;
    let server = Arc::new(api::Server::new(index, port, code.clone(), random_hex()?)?);
    let url = format!("http://127.0.0.1:{port}/#{code}");
    println!("omg web: {url}");
    println!("The link works once. Press Ctrl-C to stop.");
    if open {
        open_browser(&url);
    }
    let stop = Arc::new(AtomicBool::new(false));
    let signal = stop.clone();
    ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed))?;
    listener.set_nonblocking(true)?;
    let active = Arc::new(AtomicUsize::new(0));
    while !stop.load(Ordering::Relaxed) && !server.stopped() {
        match listener.accept() {
            Ok((stream, peer)) => {
                if !peer.ip().is_loopback() || active.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
                    continue;
                }
                active.fetch_add(1, Ordering::Relaxed);
                let (server, active) = (server.clone(), active.clone());
                std::thread::spawn(move || {
                    let _ = http::serve(stream, |request| server.handle(request));
                    active.fetch_sub(1, Ordering::Relaxed);
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
    }
    server.shutdown();
    println!("omg web stopped.");
    Ok(())
}

fn random_hex() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no random source: {e}"))?;
    Ok(hex(&bytes))
}

pub(crate) fn hex(raw: &[u8]) -> String {
    raw.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn unhex(text: &str) -> Result<Vec<u8>> {
    anyhow::ensure!(
        text.len().is_multiple_of(2) && text.len() <= 16 * 1024,
        "bad path"
    );
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).map_err(|_| anyhow::anyhow!("bad path")))
        .collect()
}

/// Opens the link in the default browser with fixed programs and no shell. Failing is fine: the
/// link is printed too.
fn open_browser(url: &str) {
    use std::process::{Command, Stdio};
    let mut command = if cfg!(target_os = "macos") {
        let mut c = Command::new("/usr/bin/open");
        c.arg(url);
        c
    } else if cfg!(windows) {
        let mut c = Command::new("rundll32.exe");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    let _ = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
