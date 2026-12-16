//! GrokSnip: hold the middle mouse button (or Caps Lock) and drag a box.
//! The screenshot is pasted into the Grok chat. Enter is never pressed.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod cli;
mod clipboard;
mod config;
mod geom;
mod imageutil;
mod messages;
mod search;
mod title;

use anyhow::Result;
use cli::Args;

fn main() -> Result<()> {
    // A tray app has no console of its own. When it is started from a
    // terminal, attach to that terminal so --help and errors are visible.
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
    let args = Args::parse().unwrap_or_else(|err| {
        eprintln!("groksnip: {err}");
        eprintln!("Try groksnip --help");
        std::process::exit(2);
    });
    if args.verbose {
        eprintln!("groksnip {}", cli::VERSION);
    }
    let cfg = config::Config::load(args.config.as_deref())?;
    let _ = config::Config::write_template_if_missing();

    #[cfg(windows)]
    {
        return platform_windows::run(&args, cfg);
    }
    #[cfg(target_os = "macos")]
    {
        return platform_macos::run(&args, cfg);
    }
    #[cfg(target_os = "linux")]
    {
        return platform_linux::run(&args, cfg);
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = (args, cfg);
        anyhow::bail!("this operating system is not supported");
    }
}

#[cfg(target_os = "linux")]
mod platform_linux;
#[cfg(target_os = "macos")]
mod platform_macos;
#[cfg(windows)]
mod platform_windows;
