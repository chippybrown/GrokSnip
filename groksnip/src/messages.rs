//! Notification text. The image stays on the clipboard in every failure case.
//! Nothing here presses Enter or sends the chat message.

pub const APP_NAME: &str = "GrokSnip";

pub fn capture_failed() -> &'static str {
    "Could not copy the screenshot to the clipboard."
}

pub fn grok_not_found() -> &'static str {
    "No Grok tab in Chrome, Brave or Edge and no Grok Bot window found. Image is on the clipboard - paste it yourself."
}

pub fn activate_failed() -> &'static str {
    "Couldn't bring Grok to the front. Image is on the clipboard."
}

pub fn wayland_snip_ready() -> &'static str {
    "Image is on the clipboard. Paste it into Grok."
}

pub fn wayland_resident_hint() -> &'static str {
    "Wayland does not allow a global mouse hook. Bind a keyboard shortcut to: groksnip --snip"
}

pub fn permission_needed() -> &'static str {
    "GrokSnip needs Accessibility (to see the mouse) and Screen Recording (to take the screenshot). Enable both for GrokSnip in System Settings, Privacy & Security, then quit and reopen GrokSnip."
}

pub fn tooltip() -> &'static str {
    "GrokSnip (hold the middle mouse button and drag)"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_messages_keep_the_image_on_the_clipboard() {
        assert!(grok_not_found().contains("clipboard"));
        assert!(activate_failed().contains("clipboard"));
        assert!(capture_failed().to_lowercase().contains("clipboard"));
        assert!(!grok_not_found().to_lowercase().contains("enter"));
    }
}
