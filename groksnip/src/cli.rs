//! Command line. `--help` and `--version` do not touch the display.

use std::path::PathBuf;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone)]
pub struct Args {
    pub snip: bool,
    pub portal: bool,
    pub x11: bool,
    pub evdev: bool,
    pub verbose: bool,
    pub config: Option<PathBuf>,
}

impl Args {
    pub fn parse() -> Result<Self, String> {
        let mut args = Self {
            snip: false,
            portal: false,
            x11: false,
            evdev: false,
            verbose: false,
            config: None,
        };
        let mut it = std::env::args().skip(1);
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--help" | "-h" => {
                    print_help();
                    std::process::exit(0);
                }
                "--version" | "-V" => {
                    println!("groksnip {VERSION}");
                    std::process::exit(0);
                }
                "--snip" => args.snip = true,
                "--portal" => args.portal = true,
                "--x11" => args.x11 = true,
                "--evdev" => args.evdev = true,
                "--verbose" | "-v" => args.verbose = true,
                "--config" => {
                    let path = it
                        .next()
                        .ok_or_else(|| "--config needs a path".to_string())?;
                    args.config = Some(PathBuf::from(path));
                }
                other if other.starts_with("--config=") => {
                    args.config = Some(PathBuf::from(&other["--config=".len()..]));
                }
                other => return Err(format!("unknown argument: {other}")),
            }
        }
        Ok(args)
    }
}

fn print_help() {
    println!(
        "\
groksnip {VERSION}
Snip a screen region into the Grok chat. The message is never sent.

With no arguments, GrokSnip stays in the tray (Windows, macOS) or menu bar.
Hold the middle mouse button and drag a box. A short middle click still
clicks normally. Esc cancels. Caps Lock + left-drag also snips.

  groksnip --snip
      Take one snip and exit. On Wayland this opens the system region
      picker, copies the image, and asks you to paste it into Grok.
      Bind that command to a keyboard shortcut.

  --portal     Force the system region picker (Wayland screenshot portal).
  --x11        Force the X11 mouse hook, even in a Wayland session.
  --evdev      Also watch the middle button via /dev/input. See the config
               file for the privacy tradeoff. Linux only.
  --config P   Use this config file instead of the default.
  --verbose    Print what the snip is doing.
  --version    Print the version.
  --help       Show this help.

The image stays on the clipboard if Grok cannot be found."
    );
}
