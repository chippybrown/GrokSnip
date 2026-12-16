# This_is (GrokSnip) v0.1.2

## [Download for Windows](https://github.com/chippybrown/This_is/releases/latest/download/GrokSnip-Windows.zip)

1. **Download** the zip from the link above.
2. **Unzip** it (right-click the zip, choose **Extract All**).
3. **Double-click `Install-GrokSnip.cmd`**. It installs AutoHotkey v2 if needed, sets GrokSnip to start with Windows, and starts it.

**To use it:** hold the **middle mouse button** (or **Caps Lock**) and drag a box. The screenshot is pasted into your Grok tab in Chrome, Brave or Edge. If no Grok tab is open in a browser, it goes to the Grok Bot desktop app instead. It never sends the message, so you can add your comment and send it yourself.

To remove it, double-click `Uninstall-GrokSnip.cmd`.

## Rust build (preview)

A native Rust build of GrokSnip is in `groksnip/`. It is meant to do the same snip on Windows, macOS and Linux. The AutoHotkey download above is unchanged and is still the one-click Windows install. These Rust archives are published next to it, under different names, starting with v0.1.2.

- [Windows x64](https://github.com/chippybrown/This_is/releases/latest/download/GrokSnip-Windows-x64.zip)
- [macOS (Apple silicon and Intel)](https://github.com/chippybrown/This_is/releases/latest/download/GrokSnip-macOS.zip)
- [Linux x86_64](https://github.com/chippybrown/This_is/releases/latest/download/GrokSnip-Linux-x86_64.tar.gz)

Hold the **middle mouse button** and drag. A short middle click (under 8 pixels) stays a normal click. **Esc** cancels. **Caps Lock** held with the left button also snips. The picture is pasted into the Grok tab. The message is never sent. Settings live in a `config.toml` file that GrokSnip writes the first time it runs (middle button, Caps Lock drag, drag distance, and an optional keyboard shortcut such as `ctrl+shift+s`).

### Windows

1. Download `GrokSnip-Windows-x64.zip` and unzip it.
2. Double-click `GrokSnip.exe`. A tray icon appears.
3. Hold the middle mouse button and drag a box.

This build does not use AutoHotkey. To start it when you sign in, press **Win+R**, run `shell:startup`, and put a shortcut to `GrokSnip.exe` in that folder.

### macOS

The download is not signed with an Apple Developer ID.

1. Download `GrokSnip-macOS.zip` and unzip it.
2. The first time you open `GrokSnip`, macOS says it is from an unidentified developer. Control-click the file, choose **Open**, then choose **Open** again. You can also go to **System Settings → Privacy & Security** and choose **Open Anyway**.
3. GrokSnip needs two permissions, both under **System Settings → Privacy & Security**:
   - **Accessibility**, so it can see the mouse.
   - **Screen Recording**, so it can take the screenshot.
4. Quit GrokSnip and open it again after you turn those on. A menu-bar icon appears.

If a permission is missing, GrokSnip tells you and opens the relevant Privacy settings.

### Linux

**X11.** Run `groksnip`. Middle-drag snips. A quick middle click is passed through, so pasting the primary selection with the middle button still works when you are not dragging.

**Wayland.** A normal app cannot watch the mouse, take a screenshot on its own, or focus another window. Bind a keyboard shortcut to:

```
groksnip --snip
```

That opens the system's region picker, copies the image, and notifies you to paste it into Grok.

**Optional middle button on Wayland.** If your user is in the `input` group, set `evdev = true` in the config file (or pass `--evdev`). GrokSnip then watches the middle button on mouse devices under `/dev/input`. A drag still opens the system region picker, because Wayland does not let an app read the screen by itself, and the click is not swallowed, so a middle-drag can also paste the primary selection. The `input` group can read input devices. GrokSnip only opens devices that look like mice, and it only acts on the middle button and pointer movement, but membership of that group is broader than this app. Leave `evdev` off unless you want that.

---

GrokSnip is a small Windows snipping tool for Grok. Hold one key or the middle mouse button, drag a box around any part of your screen, and the screenshot is pasted straight into your Grok chat box, ready for you to add a comment. It never sends the message.

## What it does

1. Hold **Caps Lock** and **left-drag**, or hold the **middle mouse button** and drag, to draw a translucent blue box over any app or the desktop.
2. When you release the mouse, that screen region is copied to the clipboard.
3. GrokSnip looks for a browser tab titled "Grok" or ending in " - Grok" in **Chrome, Brave or Microsoft Edge**. It first checks the tab currently showing in each browser window.
4. If the Grok tab is open but not the tab showing, GrokSnip brings each browser window forward and flips through its tabs with Ctrl+Tab until it finds the Grok tab. If a window does not have it, GrokSnip flips that window back to the tab it was showing.
5. If no Grok tab is found in any browser, it falls back to the Grok Bot desktop app (`Grok Bot.exe`).
6. It clicks into the chat box near the bottom centre of that window and pastes with **Ctrl+V**.
7. It never presses Enter, so you can type your comments and send when you are ready.

- **Esc** while dragging cancels the snip.
- **Shift+Caps Lock** still toggles Caps Lock as normal.
- If no Grok tab is found in any browser and the Grok Bot app is not open, the image stays on the clipboard and a tray notification tells you to paste it yourself.

## Requirements

- Windows
- AutoHotkey v2, for example:

  ```
  winget install AutoHotkey.AutoHotkey
  ```

- Google Chrome, Brave or Microsoft Edge with Grok open, or the Grok Bot desktop app

The installer can install AutoHotkey v2 for you.

## Install

Easy way: use the 3 steps at the top of this page.

Manual way:

1. Download `GrokSnip.ahk` from the [latest release](../../releases).
2. Double-click `GrokSnip.ahk` to run it. A tray icon appears.

To start it automatically when you log in to Windows:

1. Press **Win+R**, type `shell:startup` and press Enter. The Startup folder opens.
2. Right-click `GrokSnip.ahk` and choose **Copy**.
3. In the Startup folder, right-click and choose **Paste shortcut**.

## Uninstall

Double-click `Uninstall-GrokSnip.cmd`. It stops GrokSnip, removes the Startup shortcut and deletes the `Documents\GrokSnip` folder. AutoHotkey stays installed.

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
| `ChromeGrokTitle` | `"i)(^\| - )Grok$"` | Regular expression matched against a browser tab title (case-insensitive). The default matches "Grok" or titles ending in " - Grok". |
| `BrowserExes` | `["chrome.exe", "brave.exe", "msedge.exe"]` | The browsers that are searched for the Grok tab. |
| `TabSearchMax` | `40` | The most tabs flipped through in one browser window while looking for the Grok tab. |
| `TabSearchWait` | `120` | Milliseconds to wait after each Ctrl+Tab for the tab title to update. |

`GrokWinMatch` (default `"ahk_exe Grok Bot.exe"`) sets the fallback desktop app window, used only when no Grok tab is found in any browser.

After editing, reload the script from the tray icon.

## Known limits

- Browsers only show the title of the **active** tab in each window, so if the Grok tab is in the background GrokSnip flips through the tabs to find it. With many tabs open, you may briefly see the tabs change.
- If two tabs in the same window have exactly the same title, the tab search can stop early.
- The click assumes the chat input box is near the **bottom centre** of the Grok window. If the picture does not land in the chat box, click into it and press Ctrl+V; the image is still on the clipboard.
- Pasting targets a Grok tab in Chrome, Brave or Edge first, then the Grok Bot desktop app.
- The AutoHotkey script is Windows only. The Rust preview also has macOS and Linux builds; see **Rust build (preview)** above.

## License

[MIT](LICENSE) © 2026 Chip Brown
