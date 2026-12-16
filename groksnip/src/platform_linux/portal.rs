//! xdg-desktop-portal Screenshot, interactive region.
//!
//! The compositor shows its own picker. We copy whatever image it returns and
//! ask the user to paste it into Grok. Enter is never pressed.

use std::collections::HashMap;
use std::io::BufReader;
use std::path::Path;

use anyhow::{anyhow, Context, Result};
use zbus::blocking::Connection;
use zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

use crate::clipboard;
use crate::messages;

use super::notify;

#[zbus::proxy(
    interface = "org.freedesktop.portal.Screenshot",
    default_service = "org.freedesktop.portal.Desktop",
    default_path = "/org/freedesktop/portal/desktop"
)]
trait XdpScreenshot {
    fn screenshot(
        &self,
        parent_window: &str,
        options: HashMap<String, Value<'_>>,
    ) -> zbus::Result<OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.freedesktop.portal.Request",
    default_service = "org.freedesktop.portal.Desktop"
)]
trait XdpRequest {
    #[zbus(signal)]
    fn response(&self, response: u32, results: HashMap<String, OwnedValue>) -> zbus::Result<()>;
}

pub fn snip() -> Result<()> {
    let conn = Connection::session().context("connecting to the session bus")?;
    let token = format!("groksnip{}", std::process::id());
    let unique = conn
        .unique_name()
        .context("session bus did not assign a name")?
        .as_str()
        .to_string();
    let sender = unique.trim_start_matches(':').replace('.', "_");
    let request_path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
    let request = XdpRequestProxyBlocking::builder(&conn)
        .path(ObjectPath::try_from(request_path.as_str()).context("portal request path")?)?
        .build()?;
    let mut signals = request
        .receive_response()
        .context("watching the portal response")?;

    let mut options = HashMap::new();
    options.insert("interactive".to_string(), Value::from(true));
    options.insert("handle_token".to_string(), Value::from(token.as_str()));
    let screenshot = XdpScreenshotProxyBlocking::new(&conn)?;
    let returned = screenshot
        .screenshot("", options)
        .context("opening the screenshot dialog")?;
    let _ = returned;

    let signal = signals
        .next()
        .ok_or_else(|| anyhow!("the screenshot dialog closed without a result"))?;
    let args = signal.args().context("reading the portal result")?;
    if args.response == 1 {
        eprintln!("groksnip: snip cancelled");
        return Ok(());
    }
    if args.response != 0 {
        anyhow::bail!("the screenshot dialog failed (code {})", args.response);
    }
    let uri = uri_from(&args.results).context("the portal did not return an image")?;
    let path =
        file_uri_to_path(&uri).context("the portal returned an unexpected image location")?;
    let (width, height, rgba) = png_rgba(Path::new(&path))?;
    clipboard::copy_rgba(width, height, rgba)?;
    notify("GrokSnip", messages::wayland_snip_ready());
    Ok(())
}

fn uri_from(results: &HashMap<String, OwnedValue>) -> Option<String> {
    let value = results.get("uri")?;
    if let Ok(text) = value.downcast_ref::<zvariant::Str<'_>>() {
        return Some(text.as_str().to_string());
    }
    if let Ok(text) = value.downcast_ref::<String>() {
        return Some(text.clone());
    }
    None
}

fn file_uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    Some(percent_decode(rest))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(
                std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or(""),
                16,
            ) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn png_rgba(path: &Path) -> Result<(usize, usize, Vec<u8>)> {
    let file = std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let decoder = png::Decoder::new(BufReader::new(file));
    let mut reader = decoder.read_info().context("reading the screenshot")?;
    let mut buffer = vec![0u8; reader.output_buffer_size().unwrap_or(0)];
    let frame = reader
        .next_frame(&mut buffer)
        .context("decoding the screenshot")?;
    let data = &buffer[..frame.buffer_size()];
    let width = frame.width as usize;
    let height = frame.height as usize;
    let rgba = match frame.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(width * height * 4);
            for pixel in data.chunks_exact(3) {
                out.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
            out
        }
        other => anyhow::bail!("unsupported screenshot colour type {other:?}"),
    };
    Ok((width, height, rgba))
}
