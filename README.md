# This_is (GrokSnip) v0.1.0

GrokSnip is a small Windows snipping tool for Grok. Hold one key or the middle mouse button, drag a box around any part of your screen, and the screenshot is pasted straight into your Grok chat box, ready for you to add a comment. It never sends the message.

## What it does

1. Hold **Caps Lock** and **left-drag**, or hold the **middle mouse button** and drag, to draw a translucent blue box over any app or the desktop.
2. When you release the mouse, that screen region is copied to the clipboard.
3. The tool brings forward the Chrome window whose **active tab** is Grok (the tab title is "Grok" or ends in " - Grok").
4. If no such Chrome window is found, it falls back to the Grok Bot desktop app (`Grok Bot.exe`).
5. It clicks into the chat box near the bottom centre of that window and pastes with **Ctrl+V**.
6. It never presses Enter, so you can type your comments and send when you are ready.

- **Esc** while dragging cancels the snip.
- **Shift+Caps Lock** still toggles Caps Lock as normal.
- If neither Grok in Chrome nor the Grok Bot app is open, the image stays on the clipboard and a tray notification tells you to paste it yourself.

## Requirements

- Windows
- AutoHotkey v2, for example:

  ```
  winget install AutoHotkey.AutoHotkey
  ```

- Google Chrome with Grok open, or the Grok Bot desktop app

## Install

1. Download `GrokSnip.ahk` from the [latest release](../../releases).
2. Double-click `GrokSnip.ahk` to run it. A tray icon appears.

To start it automatically when you log in to Windows:

1. Press **Win+R**, type `shell:startup` and press Enter. The Startup folder opens.
2. Right-click `GrokSnip.ahk` and choose **Copy**.
3. In the Startup folder, right-click and choose **Paste shortcut**.

## Usage

- **Snip (keyboard):** hold **Caps Lock**, drag a box with the left mouse button, release.
- **Snip (mouse):** hold the **middle mouse button** (the scroll-wheel button), drag a box, and release the button to capture. The screenshot is pasted the same way.
- **Normal middle click:** a quick middle click without dragging (less than about 8 px of movement) still works as a normal middle click, so opening links in a new tab, closing tabs and autoscroll keep working. While the button is held and dragged, the normal middle-click action is suppressed.
- **Cancel:** press **Esc** before releasing the mouse button.
- **Caps Lock on/off:** **Shift+Caps Lock**.
- **Reload or exit:** right-click the tray icon and choose **Reload** or **Exit**.

## Configuration

These settings are at the top of `GrokSnip.ahk`, under `CONFIG`:

| Setting | Default | Meaning |
| --- | --- | --- |
| `Hotkey_Combo` | `"CapsLock & LButton"` | The key combination that starts a snip (hold Caps Lock and left-drag). |
| `Mouse_Trigger` | `"MButton"` | The mouse button that starts a snip when held and dragged (`MButton` is the middle button). Set it to `""` to turn this trigger off. |
| `ChromeGrokTitle` | `"i)(^\| - )Grok$"` | Regular expression matched against the Chrome window's active tab title (case-insensitive). The default matches "Grok" or titles ending in " - Grok". |

`GrokWinMatch` (default `"ahk_exe Grok Bot.exe"`) sets the fallback desktop app window.

After editing, reload the script from the tray icon.

## Known limits

- Chrome only shows the title of the **active** tab in each window, so the Grok tab must be the tab currently showing in its Chrome window.
- The click assumes the chat input box is near the **bottom centre** of the Grok window. If the picture does not land in the chat box, click into it and press Ctrl+V; the image is still on the clipboard.
- Pasting targets Grok in Chrome first, then the Grok Bot desktop app. Other browsers are not targeted.
- Windows only.

## License

[MIT](LICENSE) © 2026 Chip Brown
