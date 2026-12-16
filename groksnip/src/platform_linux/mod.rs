//! Linux: X11 has the full middle-button gesture. Wayland cannot install a
//! global hook or take an unprompted screenshot, so `groksnip --snip` asks the
//! desktop portal for a region and leaves the image on the clipboard.

mod evdev;
mod portal;
mod tray;
mod x11;

use std::fs::OpenOptions;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};

use crate::cli::Args;
use crate::config::Config;
use crate::messages;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionKind {
    X11,
    Wayland,
    Unknown,
}

#[derive(Debug)]
enum CommandMsg {
    Quit,
    /// X11: the next left-button drag is a snip.
    ArmSnip,
    /// Open the desktop's region picker.
    PortalSnip,
}

#[derive(Clone)]
struct Wake {
    write: Arc<Mutex<UnixStream>>,
}

impl Wake {
    fn pair() -> Result<(Self, UnixStream)> {
        let (read, write) = UnixStream::pair().context("creating the wake pipe")?;
        read.set_nonblocking(true)?;
        Ok((
            Self {
                write: Arc::new(Mutex::new(write)),
            },
            read,
        ))
    }

    fn poke(&self) {
        if let Ok(mut stream) = self.write.lock() {
            let _ = stream.write_all(&[1]);
            let _ = stream.flush();
        }
    }
}

pub fn notify(summary: &str, body: &str) {
    let status = Command::new("notify-send")
        .args(["-a", "GrokSnip", summary, body])
        .status();
    if !matches!(status, Ok(code) if code.success()) {
        eprintln!("GrokSnip: {body}");
    }
}

pub fn run(args: &Args, cfg: Config) -> Result<()> {
    let _lock = instance_lock();
    let session = if args.x11 {
        SessionKind::X11
    } else if args.portal {
        SessionKind::Wayland
    } else {
        detect_session()
    };

    if args.verbose {
        eprintln!("groksnip: session {session:?}");
    }

    if args.portal || (args.snip && session != SessionKind::X11) {
        return portal::snip();
    }

    match session {
        SessionKind::X11 => x11::run(args, cfg),
        SessionKind::Wayland | SessionKind::Unknown => run_wayland(args, cfg),
    }
}

fn run_wayland(args: &Args, cfg: Config) -> Result<()> {
    if args.snip {
        return portal::snip();
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let _tray = tray::install(tx.clone(), None, true);
    if args.evdev || cfg.evdev {
        let started = evdev::start(tx);
        if started == 0 {
            eprintln!(
                "groksnip: no mouse could be opened under /dev/input. \
                 Add your user to the input group, then log in again. \
                 evdev can read raw pointer events; see the config file."
            );
        } else if args.verbose {
            eprintln!("groksnip: watching {started} pointer device(s) via evdev");
        }
    }
    notify("GrokSnip", messages::wayland_resident_hint());
    while let Ok(command) = rx.recv() {
        match command {
            CommandMsg::Quit => break,
            CommandMsg::ArmSnip | CommandMsg::PortalSnip => {
                if let Err(err) = portal::snip() {
                    notify("GrokSnip", &err.to_string());
                }
            }
        }
    }
    Ok(())
}

fn detect_session() -> SessionKind {
    match std::env::var("XDG_SESSION_TYPE").ok().as_deref() {
        Some("wayland") => SessionKind::Wayland,
        Some("x11") => SessionKind::X11,
        _ => {
            let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
            let x11 = std::env::var_os("DISPLAY").is_some();
            if wayland && !x11 {
                SessionKind::Wayland
            } else if x11 {
                SessionKind::X11
            } else {
                SessionKind::Unknown
            }
        }
    }
}

/// Hold an exclusive lock so a second launch does not install another hook.
fn instance_lock() -> Option<std::fs::File> {
    let path = runtime_dir().join("groksnip.lock");
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .ok()?;
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        eprintln!("GrokSnip is already running.");
        std::process::exit(0);
    }
    Some(file)
}

fn runtime_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir);
    }
    PathBuf::from("/tmp")
}
