# GrokSnip v0.1.2

## [Download for Windows](https://github.com/chippybrown/GrokSnip/releases/latest/download/GrokSnip-Windows.zip)

1. **Download** the zip from the link above.
2. **Unzip** it (right-click the zip, choose **Extract All**).
3. **Double-click `Install-GrokSnip.cmd`**. It installs AutoHotkey v2 if needed, sets GrokSnip to start with Windows, and starts it. The first time, the **GrokSnip Setup** window opens so you can pick your mouse button and keyboard shortcut.

**To use it:** hold your chosen mouse button (by default **right-click**) or keyboard shortcut (by default **Ctrl + Shift**) and drag a box with the left button. The screenshot is pasted into your Grok tab in Chrome, Brave or Edge. If no Grok tab is open in a browser, it goes to the Grok Bot desktop app instead. It never sends the message, so you can add your comment and send it yourself.

To remove it, double-click `Uninstall-GrokSnip.cmd`.

---

GrokSnip is a small Windows snipping tool for Grok. Hold a mouse button or keyboard shortcut, drag a box around any part of your screen, and the screenshot is pasted straight into your Grok chat box, ready for you to add a comment. It never sends the message.

## Why browser first?

GrokSnip looks through your open **Chrome, Brave and Edge** tabs for your Grok chat first. It only falls back to the Grok Bot desktop app if no Grok browser tab is open.

**Why?** In the browser, you can stay signed in to several Grok accounts at once, each in its own browser profile or window, and keep several live Grok sessions open side by side. The Grok Bot desktop app only keeps one session and one account open at a time. By going to the browser first, GrokSnip drops your snip straight into the Grok browser tab you are already working in. It never presses Enter, so you add your comment and send it yourself.

## Setup and choosing your triggers

The first time GrokSnip runs, the **GrokSnip Setup** window opens. You can open it again at any time by right-clicking the tray icon and choosing **Settings...**. In it you pick:

- **Mouse button** (hold and drag to snip): **Right-click drag** (the default, recommended for a 3-button mouse), **Middle-click drag**, **Mouse Thumb Back**, **Mouse Thumb Forward**, or **Off** (keyboard shortcut only).
- **Keyboard shortcut** (hold the keys and left-drag): **Ctrl + Shift + Left-drag** (the default), **Alt + Left-drag**, **Win + Shift + Left-drag**, **CapsLock + Left-drag**, **Custom...** (type your own AutoHotkey hotkey, such as `^!s`), or **Off**.
- **Pause/Resume hotkey:** **Ctrl + Alt + P** (the default) or **Off**.

Click **Save**, and your choices are stored in `GrokSnip.ini` next to the script (in `Documents\GrokSnip`).

## Tray icon and Pause/Resume

GrokSnip has its own **teal crop-frame tray icon** in the system tray (bottom-right, possibly under the `^` arrow).

- **Left-click the tray icon**, or press **Ctrl + Alt + P**, to pause the mouse trigger. The icon turns **gray with pause bars** while paused. Left-click or press the hotkey again to resume.
- While paused, your mouse button goes back to working exactly as it did before, so you can orbit and pan in 3D and CAD apps. Your **keyboard shortcut still works** while paused, so you can still snip a zoomed-in CAD part.
- You can also pause or resume from the tray menu (**Pause Mouse Snip** / **Resume Mouse Snip**).

## What it does

1. Hold your mouse button and drag, or hold your keyboard shortcut and left-drag, to draw a translucent blue box over any app or the desktop.
2. When you release the mouse, that screen region is copied to the clipboard.
3. GrokSnip looks for a browser tab titled "Grok" or ending in " - Grok" in **Chrome, Brave or Microsoft Edge**. It first checks the tab currently showing in each browser window.
4. If the Grok tab is open but not the tab showing, GrokSnip brings each browser window forward and flips through its tabs with Ctrl+Tab until it finds the Grok tab. If a window does not have it, GrokSnip flips that window back to the tab it was showing.
5. If no Grok tab is found in any browser, it falls back to the Grok Bot desktop app (`Grok Bot.exe`).
6. It clicks into the chat box near the bottom centre of that window and pastes with **Ctrl+V**.
7. It never presses Enter, so you can type your comments and send when you are ready.

- **Esc** while dragging cancels the snip.
- A quick click without dragging (less than about 8 px of movement) still works normally, so a right-click menu still opens, and middle-click actions such as opening links in a new tab keep working.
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

1. Download `GrokSnip.ahk`, `groksnip-on.ico` and `groksnip-paused.ico` from the [latest release](../../releases) into the same folder.
2. Double-click `GrokSnip.ahk` to run it. The Setup window and the tray icon appear.

To start it automatically when you log in to Windows:

1. Press **Win+R**, type `shell:startup` and press Enter. The Startup folder opens.
2. Right-click `GrokSnip.ahk` and choose **Copy**.
3. In the Startup folder, right-click and choose **Paste shortcut**.

## Uninstall

Double-click `Uninstall-GrokSnip.cmd`. It stops GrokSnip, removes the Startup shortcut and deletes the `Documents\GrokSnip` folder, including your saved settings. AutoHotkey stays installed.

## Usage

- **Snip (mouse):** hold your chosen mouse button, drag a box, and release the button to capture. The default is **right-click drag**.
- **Snip (keyboard):** hold your keyboard shortcut, drag a box with the left mouse button, and release. The default is **Ctrl + Shift + Left-drag**.
- **Normal clicks:** a quick click without dragging (less than about 8 px of movement) still works as a normal click, so the right-click menu and other normal button actions keep working. Once you drag, the normal button action is suppressed.
- **Pause/Resume:** left-click the tray icon or press **Ctrl + Alt + P**.
- **Change triggers:** right-click the tray icon and choose **Settings...**.
- **Cancel:** press **Esc** before releasing the mouse button.
- **Caps Lock on/off:** if you use **CapsLock + Left-drag**, **Shift+Caps Lock** still toggles Caps Lock.
- **Reload or exit:** right-click the tray icon and choose **Reload** or **Exit**.

## Configuration

Triggers are set in the Setup / Settings window and saved in `GrokSnip.ini`. You do not need to edit the script.

These settings are at the top of `GrokSnip.ahk`, under `CONFIG`, for how GrokSnip finds your Grok tab:

| Setting | Default | Meaning |
| --- | --- | --- |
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
- Some 3D and CAD apps use right-drag themselves (for example for marking menus, gestures or orbit). In those apps, pause the mouse trigger with a left-click on the tray icon, or choose a different mouse button in Settings.
- Windows only.

## License

[MIT](LICENSE) © 2026 Chip Brown
