# Changelog

All notable changes to GrokSnip are documented here.

## v0.1.3 - 2026-12-31

### Added
- Ready-to-run Windows executable with an embedded GrokSnip icon. AutoHotkey is not required to run it.
- README graphics and a step-by-step guide for the standalone executable.

## v0.1.2 - 2026-12-17

### Added
- First-run **GrokSnip Setup** window, and **Settings...** in the tray menu at any time, for choosing how you snip. Settings are saved in `GrokSnip.ini` next to the script.
  - Mouse trigger: **Right-click drag** (new default, good for 3-button mice), Middle-click drag, Thumb Back, Thumb Forward, or Off.
  - Keyboard shortcut: **Ctrl + Shift + Left-drag** (new default), Alt + Left-drag, Win + Shift + Left-drag, CapsLock + Left-drag, Custom..., or Off.
  - Pause hotkey: **Ctrl + Alt + P** (default) or Off.
- Custom tray icons (`groksnip-on.ico`, a teal crop frame, and `groksnip-paused.ico`, gray with pause bars) with one-click Pause/Resume on left-click. While paused, the mouse button works normally again (for orbiting in 3D/CAD apps) and the keyboard shortcut keeps working. The tray menu also has Pause/Resume Mouse Snip.
- `CHANGELOG.md` is now included in `GrokSnip-Windows.zip`.

### Changed
- The default triggers changed from middle-click drag and CapsLock + Left-drag to right-click drag and Ctrl + Shift + Left-drag, because middle-drag is used to orbit in 3D and CAD apps. Existing users see the Setup window once after upgrading and can keep the old triggers if they like.
- A quick click (under about 8 px of movement) on the chosen mouse button is passed through as a normal click, so the right-click menu still opens.
- Repository renamed from `chippybrown/This_is` to `chippybrown/GrokSnip`, and the README updated with a "Why browser first?" section explaining the browser-first behaviour.
- Installer (`Install-GrokSnip.cmd`) now also copies the tray icon files.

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
