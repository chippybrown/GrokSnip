![GrokSnip — drag a box to paste a screenshot straight into Grok](assets/banner.png)

# GrokSnip v0.1.3

GrokSnip is a small Windows tool that captures part of your screen and pastes the picture into your Grok chat. Hold a mouse button or keyboard shortcut, drag a box around anything on your screen, and let go. GrokSnip looks for Grok in **Google Chrome, Microsoft Edge and Brave**. If it doesn't find a Grok tab there, it uses the **Grok Bot desktop app**.

**GrokSnip never presses Enter or sends your message.** You can add a comment and send it yourself.

**[Download GrokSnip.exe](https://github.com/chippybrown/GrokSnip/releases/latest/download/GrokSnip.exe)** · **[Download the Windows ZIP](https://github.com/chippybrown/GrokSnip/releases/latest/download/GrokSnip-Windows.zip)**

![Illustration of selecting part of a screen and pasting it into a Grok chat](assets/snip-illustration.gif)

*Illustration: how a selected area of the screen is pasted into a Grok chat. This is a drawn example, not an actual screenshot.*

## Requirements

- 64-bit Windows 10 or Windows 11.
- Google Chrome, Microsoft Edge or Brave with a Grok chat open, or the Grok Bot desktop app open.
- An internet connection to use Grok.

The downloaded **GrokSnip.exe is ready to run**. You don't need to install AutoHotkey.

## Download and install

1. Open the [latest GrokSnip release](https://github.com/chippybrown/GrokSnip/releases/latest). Under **Assets**, click **GrokSnip.exe**.
   - If you prefer the ZIP, download **GrokSnip-Windows.zip**. In your Downloads folder, right-click it, choose **Extract All**, and then click **Extract**.
2. Create a folder named **GrokSnip-App** in your **Documents** folder.
3. Move **GrokSnip.exe** into that folder. GrokSnip saves its settings beside the program, so use a folder you can write to, such as Documents, rather than Program Files.
4. Double-click **GrokSnip.exe**.
   - If Windows shows **"Windows protected your PC"**, this can happen because the program is not digitally signed. Only continue if you downloaded it from this repository. You can compare it with the checksum published in the release, then click **More info** and **Run anyway** if you want to proceed.
5. The first time, the **GrokSnip Setup** window opens. Choose your mouse button, keyboard shortcut and pause shortcut, then click **Save**. You can keep the default choices.
6. GrokSnip is now running. Look for its icon near the clock at the bottom-right of the screen. If you don't see it, click the small **up arrow (^)** to show hidden icons. This area is called the **system tray**.

**Updating from an earlier version:** Right-click the old GrokSnip tray icon and choose **Exit** first. To keep your settings, copy the old **GrokSnip.ini** into the new folder before starting the new version. The earlier script installer saved it in **Documents\GrokSnip**. If the old version starts with Windows, replace its shortcut in the Startup folder (see below). Only run one copy of GrokSnip at a time.

## How to use GrokSnip

1. Open a Grok chat in Chrome, Edge or Brave, or open the Grok Bot desktop app.
2. Go to whatever you want to capture.
3. **Hold the right mouse button and drag** a box around that area. Alternatively, **hold Ctrl and Shift, then drag with the left mouse button**. A translucent blue box shows the selected area.
4. Release the mouse button. GrokSnip copies the image and pastes it into your Grok chat.
5. Type any comment you want, then send the message when you're ready.

| Action | What to do |
| --- | --- |
| Normal right-click | Click and release without dragging. A mouse movement of less than **8 pixels** passes through as a normal click, so the usual right-click menu still opens. |
| Cancel a snip | Press **Esc** before releasing the mouse button. |
| Pause the mouse trigger | Left-click the GrokSnip tray icon, or press **Ctrl + Alt + P**. You can also right-click the tray icon and choose **Pause Mouse Snip**. |
| Resume the mouse trigger | Left-click the tray icon again, press **Ctrl + Alt + P**, or choose **Resume Mouse Snip** from the tray menu. |
| Change settings | Right-click the tray icon and choose **Settings...**. |
| Quit | Right-click the tray icon and choose **Exit**. |

While paused, your mouse button works normally. This is useful in 3D and CAD apps that use dragging to move the view. **The keyboard shortcut still works while the mouse trigger is paused.**

The screenshot remains on your clipboard after capturing, replacing whatever was copied there before. If no Grok chat is found, a notification tells you that the image is on the clipboard; click into a chat and press **Ctrl + V** to paste it yourself.

## Change the mouse button or keyboard shortcut

### Use the settings window

1. Right-click the GrokSnip icon in the system tray.
2. Choose **Settings...**.
3. Choose your options and click **Save**. GrokSnip restarts automatically with your new settings.

- **Mouse button:** Right-click drag is the default. You can also choose **middle-click drag** (press the scroll wheel), either of the two **thumb buttons** on the side of some mice, or **Off**.
- **Keyboard shortcut:** The default is **Ctrl + Shift + left-drag**. Other choices are **Alt + left-drag**, **Win + Shift + left-drag**, **Custom...**, and **Off**.
- **Pause/Resume:** **Ctrl + Alt + P** or **Off**. You can always pause and resume by clicking the tray icon.

### Edit GrokSnip.ini

GrokSnip saves your choices in **GrokSnip.ini**, in the same folder as **GrokSnip.exe**. If you close the first setup window without saving, the settings file isn't created until you open **Settings...** and click **Save**.

1. Right-click the tray icon and choose **Exit**.
2. Right-click **GrokSnip.ini** and choose **Open with > Notepad**.
3. Change the values and save the file. The default settings are:

```ini
[Settings]
MouseTrigger=RButton
KeyboardCombo=^+LButton
PauseHotkey=^!p
```

| Setting | Values |
| --- | --- |
| `MouseTrigger` | `RButton` = right button (default); `MButton` = middle button; `XButton1` = thumb back; `XButton2` = thumb forward; leave blank to turn it off. |
| `KeyboardCombo` | `^+LButton` = Ctrl + Shift + left-drag (default); `!LButton` = Alt + left-drag; `#+LButton` = Windows key + Shift + left-drag; or another [AutoHotkey v2 hotkey](https://www.autohotkey.com/docs/v2/Hotkeys.htm). Leave blank to turn it off. |
| `PauseHotkey` | `^!p` = Ctrl + Alt + P (default); leave blank to turn it off. |

In AutoHotkey shortcuts, `^` means Ctrl, `+` means Shift, `!` means Alt and `#` means the Windows key.

4. Double-click **GrokSnip.exe** to start it again. If you edited the file without quitting, right-click the tray icon and choose **Reload**.

To see the first-run setup window again, quit GrokSnip, delete **GrokSnip.ini**, and start **GrokSnip.exe**.

## Start GrokSnip automatically with Windows

The EXE version doesn't add itself to Windows startup automatically. To start it each time you sign in:

1. Open the folder containing **GrokSnip.exe**.
2. Right-click **GrokSnip.exe** and choose **Show more options** (Windows 11) > **Send to** > **Desktop (create shortcut)**. On Windows 10, choose **Send to** directly.
3. Press **Windows key + R**, type `shell:startup`, and press **Enter**. The Startup folder opens.
4. Move the new desktop shortcut into the Startup folder. Move the **shortcut**, not the EXE itself.

To stop automatic starting, open `shell:startup` again and delete the GrokSnip shortcut.

## Uninstall

1. Right-click the GrokSnip tray icon and choose **Exit**.
2. If you added it to startup, press **Windows key + R**, type `shell:startup`, press **Enter**, and delete the GrokSnip shortcut.
3. Delete **GrokSnip.exe** and **GrokSnip.ini**, or delete the whole folder you created for GrokSnip. Deleting the settings file removes your saved preferences. Delete any other GrokSnip shortcuts you created.

The EXE version is a portable program, so it doesn't appear in Windows' list of installed apps.

## Why browser first?

GrokSnip checks for a Grok tab in Chrome, Edge and Brave before using the Grok Bot desktop app. In a browser, you can stay signed in to several Grok accounts in different browser profiles or windows and keep several Grok sessions open. The Grok Bot desktop app keeps one session and one account open at a time. Checking the browser first lets you put the snip into a Grok tab you're already using. The snip goes into the chat that is open in the selected window.

## If something doesn't work

- **The image didn't appear in the chat:** GrokSnip clicks near the bottom center of the Grok window, where the chat box usually is. Click into the chat box yourself and press **Ctrl + V**; the image is still on your clipboard unless you've copied something else.
- **Browser tabs flash when you take a snip:** If no browser window is currently showing Grok, GrokSnip flips through the tabs to find one. It looks for a tab titled "Grok" or ending in " - Grok". If a browser window doesn't have Grok, it returns to the tab that was showing before. It searches up to 40 tab changes per window.
- **A different Grok chat received the image:** If you have several Grok tabs or windows open, GrokSnip checks the currently visible tab in each browser window first, then searches background tabs. Close other Grok tabs, or paste the image manually into the chat you want.
- **Your mouse button is needed for another app:** Pause GrokSnip or choose another mouse button in **Settings...**.

## Run from source

The source is written for [AutoHotkey v2](https://www.autohotkey.com/). Download the source ZIP, extract it, install AutoHotkey v2, and double-click **GrokSnip.ahk**. Keep **groksnip-on.ico** and **groksnip-paused.ico** beside it for the tray icons.

The source also includes the earlier installation scripts:

- **Install-GrokSnip.cmd** installs AutoHotkey v2 if needed, copies the script to **Documents\GrokSnip**, adds a Startup shortcut and starts it.
- **Uninstall-GrokSnip.cmd** removes that script installation and its settings. For the standalone EXE, use the manual uninstall steps above.

Advanced settings for finding browser tabs are near the top of **GrokSnip.ahk**, under **CONFIG**.

## License

[MIT License](LICENSE) © 2026 Chip Brown

## Tags

`ahk-v2` `autohotkey` `chrome` `grok` `productivity` `screen-capture` `screenshot` `snipping-tool` `windows`

GrokSnip is an independent project and is not affiliated with xAI.
