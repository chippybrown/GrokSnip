//! Put an RGBA image on the system clipboard.
//!
//! Windows receives a DIB (what Chrome pastes), macOS a PNG pasteboard entry,
//! and Linux either a clipboard image or, on Wayland, the data-control protocol
//! that `wl-copy` also speaks. Callers never send Enter.

use std::borrow::Cow;

use anyhow::{Context, Result};
use arboard::{Clipboard, ImageData};

pub fn copy_rgba(width: usize, height: usize, rgba: Vec<u8>) -> Result<()> {
    if width == 0 || height == 0 || rgba.len() < width.saturating_mul(height).saturating_mul(4) {
        anyhow::bail!("screenshot was empty");
    }
    let mut clipboard = Clipboard::new().context("opening the clipboard")?;
    clipboard
        .set_image(ImageData {
            width,
            height,
            bytes: Cow::Owned(rgba),
        })
        .context("copying the image to the clipboard")?;
    Ok(())
}
