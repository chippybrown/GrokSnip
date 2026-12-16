# Changelog

All notable changes to This_is (GrokSnip) are documented here.

## [v0.1.2] - 2026-12-16

### Added
- A native Rust GrokSnip in `groksnip/`, alongside the AutoHotkey script. It stays in the tray or menu bar, snips on a middle-button drag (a short click still clicks normally), cancels on Esc, and pastes into the Grok chat without pressing Enter.
- Windows: low-level mouse hook, selection overlay, clipboard image, Chrome / Brave / Edge tab search, then the Grok Bot app.
- macOS: event tap, selection overlay, and direct selection of the Grok tab. Accessibility and Screen Recording are required.
- Linux: the same gesture on X11. On Wayland, `groksnip --snip` uses the desktop screenshot portal and asks you to paste. An optional evdev middle-button watch is off unless you turn it on.
- Release builds for Windows x64, macOS, and Linux x86_64. The existing `GrokSnip-Windows.zip` AutoHotkey archive is still attached under that name.

### Unchanged
- `GrokSnip.ahk`, `Install-GrokSnip.cmd`, `Uninstall-GrokSnip.cmd`, and the **Download for Windows** link to `GrokSnip-Windows.zip`.

## [v0.1.1] - 2026-12-15

### Changed
- Finds the Grok tab even when it is not the tab currently showing: if no browser window is showing the Grok tab, GrokSnip brings each browser window forward and flips through its tabs with Ctrl+Tab until it finds the Grok tab. Windows that do not have it are flipped back to the tab they were showing.
- Searches Google Chrome, Brave and Microsoft Edge (previously Chrome only), including Edge titles that add "and N more pages" or a profile name.
- The no-keystroke check of each window's showing tab runs across all browsers first (topmost window first); the tab-flipping search only runs if that finds nothing.

### Unchanged
- If no Grok tab is found in any browser, GrokSnip still falls back to the Grok Bot desktop app, and if that is not open either, the image stays on the clipboard with a tray notification.
- Triggers, quick middle-click passthrough, Esc cancel, the click position, and paste-only (never Enter).

### Added
- `Install-GrokSnip.cmd` and `Uninstall-GrokSnip.cmd`, and a `GrokSnip-Windows.zip` download with the script, installer, uninstaller, README and license.

## [v0.1.0] - 2026-12-15

### Added
- First public release.
- Hold Caps Lock and left-drag to draw a translucent box; on release the screen region is copied to the clipboard.
- Pastes the screenshot into Grok in Chrome (active tab titled "Grok" or ending in " - Grok"), falling back to the Grok Bot desktop app.
- Clicks into the chat box near the bottom centre and pastes with Ctrl+V; never sends.
- Esc cancels a snip in progress; Shift+Caps Lock still toggles Caps Lock.
- Tray icon menu with Reload and Exit.
