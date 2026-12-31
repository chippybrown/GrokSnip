#Requires AutoHotkey v2.0
#SingleInstance Force
;@Ahk2Exe-SetMainIcon assets\GrokSnip.ico
;@Ahk2Exe-SetName GrokSnip
;@Ahk2Exe-SetDescription Snip part of the screen into Grok
;@Ahk2Exe-SetVersion 0.1.3
;@Ahk2Exe-SetFileVersion 0.1.3.0
;@Ahk2Exe-SetProductVersion 0.1.3
; ===== GrokSnip v0.1.3: hold a mouse button (or keyboard shortcut) + drag to snip a screen region into your Grok tab (Chrome, Brave or Edge) =====
; Triggers are chosen in the Settings window (tray menu > Settings...) and saved in GrokSnip.ini beside this script.
; Left-click the tray icon to pause/resume the mouse trigger. Esc while dragging cancels.
; --- CONFIG (one line each) ---
ChromeGrokTitle := "i)(^| - )Grok$"   ; browser tab whose title is "Grok" or ends in " - Grok" (Chrome, Brave, Microsoft Edge).
                                      ; If it is not the active tab, GrokSnip flips through each browser window's tabs to find it.
BrowserExes := ["chrome.exe", "brave.exe", "msedge.exe"]   ; browsers to search (all use window class Chrome_WidgetWin_1)
TabSearchMax := 40                     ; most tabs to flip through per browser window while looking for the Grok tab
TabSearchWait := 120                   ; ms to wait after each Ctrl+Tab for the window title to update
GrokWinMatch := "ahk_exe Grok Bot.exe"   ; fallback: Grok Bot desktop app (only if no Grok tab is found in any browser)
; --------------------------------
IniPath := A_ScriptDir "\GrokSnip.ini"
IconOn := A_ScriptDir "\groksnip-on.ico"
IconPaused := A_ScriptDir "\groksnip-paused.ico"
FirstRun := !FileExist(IniPath)
MouseTrigger := IniRead(IniPath, "Settings", "MouseTrigger", "RButton")
KeyboardCombo := IniRead(IniPath, "Settings", "KeyboardCombo", "^+LButton")
PauseHotkey := IniRead(IniPath, "Settings", "PauseHotkey", "^!p")
IsPaused := false
Busy := false
LastTrayToggle := 0
SettingsGui := 0

CoordMode "Mouse", "Screen"
DllCall("SetThreadDpiAwarenessContext", "ptr", -4, "ptr")   ; per-monitor DPI aware: real pixels

; --- tray icon and menu ---
SetTrayIcon(false)
A_TrayMenu.Delete()
A_TrayMenu.Add("Pause Mouse Snip", (*) => TogglePause())
A_TrayMenu.Add("Settings...", (*) => ShowSettings(false))
A_TrayMenu.Add()
A_TrayMenu.Add("Reload", (*) => Reload())
A_TrayMenu.Add("Exit", (*) => ExitApp())
; no default tray menu item, so a double-click cannot also fire Pause via the menu
OnMessage(0x404, TrayIconClick)   ; tray icon mouse messages (WM_LBUTTONUP = 0x202 toggles pause)

; --- hotkeys from settings ---
RegisterHotkeys()
UpdateTray()
if FirstRun
    ShowSettings(true)
Persistent

RegisterHotkeys() {
    global MouseTrigger, KeyboardCombo, PauseHotkey
    if (MouseTrigger != "") {
        try {
            Hotkey "$" MouseTrigger, MouseTriggerDown          ; swallow the press so the normal button action is not triggered while dragging
            Hotkey "$" MouseTrigger " Up", (*) => ""           ; swallow the release too
        } catch as e {
            TrayTip "Could not use mouse trigger '" MouseTrigger "': " e.Message, "GrokSnip"
            MouseTrigger := ""
        }
    }
    if (KeyboardCombo != "") {
        try
            Hotkey KeyboardCombo, StartSnip
        catch as e {
            TrayTip "Could not use keyboard shortcut '" KeyboardCombo "': " e.Message, "GrokSnip"
            KeyboardCombo := ""
        }
        if InStr(KeyboardCombo, "CapsLock")
            Hotkey "+CapsLock", (*) => SetCapsLockState(!GetKeyState("CapsLock", "T"))   ; Shift+CapsLock still toggles caps
    }
    if (PauseHotkey != "") {
        try
            Hotkey PauseHotkey, (*) => TogglePause()
        catch as e
            PauseHotkey := ""
    }
}

MouseTriggerDown(*) {
    global MouseTrigger
    StartSnipEx(MouseTrigger, true)
}

StartSnip(*) {
    global KeyboardCombo
    ; the button held during the drag: the combo's own mouse button if it ends in one, otherwise the left button
    btn := "LButton"
    if RegExMatch(KeyboardCombo, "i)(LButton|RButton|MButton|XButton1|XButton2)$", &m)
        btn := m[1]
    StartSnipEx(btn, false, TriggerKeyName(KeyboardCombo))
}

; The key/button at the end of a hotkey string, e.g. "^+LButton" -> "LButton", "CapsLock & LButton" -> "LButton", "^!s" -> "s".
TriggerKeyName(hk) {
    hk := Trim(hk)
    if RegExMatch(hk, "&\s*([^&\s]+)\s*$", &m)
        return m[1]
    hk := RegExReplace(hk, "^[~$*]*")
    hk := RegExReplace(hk, "^(?:[\^!+#]|<[>^!+#]?|[>^!+#]>)+")
    return hk
}

StartSnipEx(heldBtn, mouseMode, triggerKey := "") {
    global Busy
    if Busy
        return
    Busy := true
    try
        DoSnip(heldBtn, mouseMode, triggerKey)
    finally
        Busy := false
}

DoSnip(heldBtn, mouseMode, triggerKey) {
    MouseGetPos &x0, &y0
    g := 0
    dragged := !mouseMode          ; mouse mode: wait until the pointer moves >= 8 px before drawing
    cancelled := false
    L := x0, T := y0, W := 1, H := 1
    if !mouseMode && !GetKeyState(heldBtn, "P") {
        ; keyboard shortcut that is not itself a mouse button (e.g. custom ^!s): wait for a left-drag while it is held
        dragged := false
        loop {
            if GetKeyState("Escape", "P") || (triggerKey != "" && !GetKeyState(triggerKey, "P")) {
                return
            }
            if GetKeyState(heldBtn, "P")
                break
            Sleep 15
        }
    }
    if dragged
        g := MakeOverlay(x0, y0)
    while GetKeyState(heldBtn, "P") {
        if GetKeyState("Escape", "P") {
            cancelled := true
            break
        }
        MouseGetPos &x1, &y1
        if !dragged && Max(Abs(x1 - x0), Abs(y1 - y0)) >= 8 {
            dragged := true
            g := MakeOverlay(x0, y0)
        }
        if !dragged {
            Sleep 15
            continue
        }
        L := Min(x0, x1), T := Min(y0, y1)
        W := Max(1, Abs(x1 - x0)), H := Max(1, Abs(y1 - y0))
        WinMove L, T, W, H, g.Hwnd
        Sleep 15
    }
    if g
        g.Destroy()
    if cancelled {
        KeyWait heldBtn
        return
    }
    if !dragged {
        if mouseMode
            SendNormalClick(heldBtn)   ; plain click: pass the mouse button through as normal
        return
    }
    if (W < 5 || H < 5)
        return
    Sleep 80   ; let the overlay disappear before capturing
    if !CaptureToClipboard(L, T, W, H) {
        TrayTip "Could not copy the screenshot to the clipboard.", "GrokSnip"
        return
    }
    hwnd := FindGrokTab()
    if !hwnd
        hwnd := WinExist(GrokWinMatch)
    if !hwnd {
        TrayTip "No Grok tab in Chrome, Brave, or Edge and no Grok Bot window found. Image is on the clipboard - paste it yourself.", "GrokSnip"
        return
    }
    if WinGetMinMax(hwnd) = -1
        WinRestore hwnd
    WinActivate hwnd
    if !WinWaitActive(hwnd, , 2) {
        TrayTip "Couldn't bring Grok to the front. Image is on the clipboard.", "GrokSnip"
        return
    }
    Sleep 300
    ; click the chat input near the bottom-center of the window client area
    WinGetClientPos &cx, &cy, &cw, &ch, hwnd
    MouseGetPos &mx, &my
    Click cx + cw // 2, cy + ch - Min(60, ch // 8)
    MouseMove mx, my, 0
    Sleep 150
    Send "^v"   ; paste only, never Enter
}

; ---------- pause / resume ----------
TogglePause() {
    global IsPaused, MouseTrigger, Busy
    if Busy
        return
    IsPaused := !IsPaused
    if (MouseTrigger != "") {
        ; paused: turn the mouse hotkeys off completely so the button is 100% native (e.g. CAD orbit)
        try Hotkey "$" MouseTrigger, IsPaused ? "Off" : "On"
        try Hotkey "$" MouseTrigger " Up", IsPaused ? "Off" : "On"
    }
    UpdateTray()
}

TrayIconClick(wParam, lParam, msg, hwnd) {
    global LastTrayToggle
    if (lParam = 0x202) {   ; WM_LBUTTONUP
        if (A_TickCount - LastTrayToggle > 400) {   ; ignore the second click of a double-click
            LastTrayToggle := A_TickCount
            TogglePause()
        }
        return 0
    }
}

MouseName(btn) {
    switch btn {
        case "RButton": return "Right-click drag"
        case "MButton": return "Middle-click drag"
        case "XButton1": return "Thumb Back drag"
        case "XButton2": return "Thumb Forward drag"
    }
    return btn " drag"
}

SetTrayIcon(paused) {
    global IconOn, IconPaused
    f := paused ? IconPaused : IconOn
    if !FileExist(f)
        f := IconOn
    if FileExist(f) {
        try TraySetIcon(f)
    } else if A_IsCompiled {
        try TraySetIcon(A_ScriptFullPath)   ; standalone EXE includes its own icon
    }
}

UpdateTray() {
    global IsPaused, MouseTrigger, KeyboardCombo
    SetTrayIcon(IsPaused)
    if IsPaused
        tip := "GrokSnip - PAUSED (mouse trigger off) | Left-click to resume"
    else if (MouseTrigger != "")
        tip := "GrokSnip - Active (" MouseName(MouseTrigger) ") | Left-click to pause"
    else
        tip := "GrokSnip - Active (" (KeyboardCombo != "" ? KeyboardCombo : "no trigger set") ") | Left-click to pause"
    A_IconTip := tip
    try {
        A_TrayMenu.Rename("1&", IsPaused ? "Resume Mouse Snip" : "Pause Mouse Snip")
        if IsPaused
            A_TrayMenu.Check("Resume Mouse Snip")
        else
            A_TrayMenu.Uncheck("Pause Mouse Snip")
    }
}

; ---------- settings window ----------
ShowSettings(firstRun := false) {
    global SettingsGui, MouseTrigger, KeyboardCombo, PauseHotkey
    if IsObject(SettingsGui) {
        try {
            SettingsGui.Show()
            return
        }
    }
    g := Gui(, firstRun ? "GrokSnip Setup" : "GrokSnip Settings")
    g.SetFont("s10", "Segoe UI")
    g.MarginX := 16, g.MarginY := 14

    if firstRun {
        g.SetFont("s12 bold")
        g.Add("Text", "w420", "Welcome to GrokSnip! Choose how you want to snip.")
        g.SetFont("s10 norm")
    }
    g.SetFont("bold")
    g.Add("Text", "w420", "Mouse button (hold && drag to snip):")
    g.SetFont("norm")
    mouseVals := ["RButton", "MButton", "XButton1", "XButton2", ""]
    mouseLabels := ["Right-click drag (recommended for 3-button mouse)", "Middle-click drag (scroll wheel button)"
        , "Mouse Thumb Back (5-button mouse)", "Mouse Thumb Forward (5-button mouse)", "Off (keyboard shortcut only)"]
    sel := 1
    for i, v in mouseVals
        if (v = MouseTrigger)
            sel := i
    ddlMouse := g.Add("DropDownList", "w420 Choose" sel, mouseLabels)
    g.SetFont("s9 c555555")
    g.Add("Text", "w420", "A quick click without dragging still works normally (e.g., right-click menu).")
    g.SetFont("s10 cDefault")

    g.SetFont("bold")
    g.Add("Text", "w420 y+14", "Keyboard shortcut (hold keys + left-drag):")
    g.SetFont("norm")
    keyVals := ["^+LButton", "!LButton", "#+LButton", "CapsLock & LButton"]
    keyLabels := ["Ctrl + Shift + Left-drag", "Alt + Left-drag", "Win + Shift + Left-drag", "CapsLock + Left-drag", "Custom...", "Off"]
    sel := 5, custom := ""
    if (KeyboardCombo = "")
        sel := 6
    else {
        for i, v in keyVals
            if (StrLower(StrReplace(v, " ")) = StrLower(StrReplace(KeyboardCombo, " ")))
                sel := i
        if (sel = 5)
            custom := KeyboardCombo
    }
    ddlKey := g.Add("DropDownList", "w420 Choose" sel, keyLabels)

    g.SetFont("bold")
    g.Add("Text", "w420 y+14", "Pause/Resume hotkey:")
    g.SetFont("norm")
    ddlPause := g.Add("DropDownList", "w420 Choose" (PauseHotkey = "" ? 2 : 1), ["Ctrl + Alt + P", "Off"])

    g.SetFont("s9 c555555")
    g.Add("Text", "w420 y+14", "Tip: left-click the GrokSnip tray icon to pause or resume the mouse trigger. The keyboard shortcut still works while paused.")
    g.SetFont("s10 cDefault")

    btnSave := g.Add("Button", "w100 y+16 Default", "Save")
    btnCancel := g.Add("Button", "w100 x+12 yp", "Cancel")
    ; custom box sits under the buttons and only takes space when "Custom..." is picked
    edtCustom := g.Add("Edit", "w420 xm y+14", custom)
    g.SetFont("s9 c555555")
    hintCustom := g.Add("Text", "w420", "Custom AutoHotkey hotkey, e.g. ^+s or ^!LButton  (^ = Ctrl, ! = Alt, + = Shift, # = Win)")
    g.SetFont("s10 cDefault")
    btnSave.OnEvent("Click", (*) => SaveSettings(g, mouseVals[ddlMouse.Value], ddlKey.Value, keyVals, edtCustom.Value, ddlPause.Value))
    btnCancel.OnEvent("Click", (*) => CloseSettings(g))
    g.OnEvent("Close", (*) => CloseSettings(g))
    g.OnEvent("Escape", (*) => CloseSettings(g))
    showCustom := (*) => (edtCustom.Visible := hintCustom.Visible := (ddlKey.Value = 5), g.Show("AutoSize"))
    ddlKey.OnEvent("Change", showCustom)
    showCustom()
    SettingsGui := g
    g.Show()
}

CloseSettings(g) {
    global SettingsGui
    SettingsGui := 0
    g.Destroy()
    UpdateTray()
}

SaveSettings(g, mouse, keyChoice, keyVals, customText, pauseChoice) {
    global IniPath, SettingsGui
    if (keyChoice = 6)
        key := ""
    else if (keyChoice = 5) {
        key := Trim(customText)
        if (key = "") {
            MsgBox "Please type a custom keyboard shortcut, or pick another option.", "GrokSnip Settings", "Icon!"
            return
        }
        try
            Hotkey key, (*) => "", "Off"
        catch as e {
            MsgBox "That custom shortcut isn't a valid AutoHotkey hotkey:" Chr(10) key Chr(10) Chr(10) e.Message, "GrokSnip Settings", "Icon!"
            return
        }
    } else
        key := keyVals[keyChoice]
    pause := (pauseChoice = 2) ? "" : "^!p"
    if (mouse = "" && key = "") {
        if (MsgBox("Both the mouse button and the keyboard shortcut are Off, so nothing will start a snip." Chr(10) Chr(10) "Save anyway?", "GrokSnip Settings", "YesNo Icon!") = "No")
            return
    }
    try {
        IniWrite mouse, IniPath, "Settings", "MouseTrigger"
        IniWrite key, IniPath, "Settings", "KeyboardCombo"
        IniWrite pause, IniPath, "Settings", "PauseHotkey"
    } catch as e {
        MsgBox "Could not save settings to " IniPath Chr(10) e.Message, "GrokSnip Settings", "Icon!"
        return
    }
    SettingsGui := 0
    g.Destroy()
    Reload()   ; clean restart: no stale hotkeys left over
}
; Find the browser window showing (or able to show) the Grok tab (Chrome, Brave or Edge).
; Pass 1 (no keystrokes): any browser window whose ACTIVE tab is the Grok tab, topmost first.
; Pass 2: activate each visible browser window and flip through its tabs with Ctrl+Tab until the
; Grok tab shows, the window is back on its starting tab, or TabSearchMax tabs have been tried.
; If not found in a window, flip back to that window's starting tab (unless the cap was hit).
; Returns 0 if no Grok tab is found (caller then falls back to the Grok Bot desktop app).
FindGrokTab() {
    global TabSearchMax
    SetTitleMatchMode "RegEx"
    wins := BrowserWindows()
    for h in wins {
        if IsGrokTitle(h)
            return h
    }
    for h in wins {
        if !WinExist(h) || !DllCall("IsWindowVisible", "ptr", h) || WinGetTitle(h) = ""
            continue
        if WinGetMinMax(h) = -1
            WinRestore h
        WinActivate h
        if !WinWaitActive(h, , 2)
            continue
        startTitle := WinGetTitle(h)
        found := false, backHome := false, steps := 0
        Loop TabSearchMax {
            steps := A_Index
            if !SendTabStep(h)
                break
            if IsGrokTitle(h) {
                found := true
                break
            }
            if (WinGetTitle(h) = startTitle) {
                backHome := true
                break
            }
        }
        if found
            return h
        capped := (steps >= TabSearchMax && !backHome)
        if !backHome && !capped {
            ; stopped early (e.g. window lost focus): try to get back to the starting tab
            Loop TabSearchMax {
                if (WinGetTitle(h) = startTitle || !SendTabStep(h))
                    break
            }
        }
    }
    return 0
}

; Visible top-level browser windows (Chrome, Brave, Edge), topmost first (z-order).
BrowserWindows() {
    global BrowserExes
    wins := []
    for h in WinGetList() {
        try {
            if (WinGetClass(h) != "Chrome_WidgetWin_1")
                continue
            exe := StrLower(WinGetProcessName(h))
        } catch
            continue
        for b in BrowserExes {
            if (exe = b) {
                wins.Push(h)
                break
            }
        }
    }
    return wins
}

; Window title without the browser suffix (and Edge's " and N more pages" / profile segment).
CleanTitle(h) {
    t := WinGetTitle(h)
    isEdge := RegExMatch(t, " - Microsoft\x{200B}? Edge( .*)?$")
    t := RegExReplace(t, " - (Google Chrome|Brave|Microsoft\x{200B}? Edge)( .*)?$")
    t := RegExReplace(t, " and \d+ more pages?")
    t := Trim(t)
    if isEdge && !RegExMatch(t, ChromeGrokTitle)
        t := Trim(RegExReplace(t, " - [^-]+$"))   ; drop Edge profile name, e.g. " - Personal"
    return t
}

IsGrokTitle(h) {
    global ChromeGrokTitle
    return RegExMatch(CleanTitle(h), ChromeGrokTitle) ? true : false
}

; Send Ctrl+Tab to the given browser window, then wait for the title to update.
SendTabStep(h) {
    global TabSearchWait
    if !WinActive(h) {
        WinActivate h
        if !WinWaitActive(h, , 1)
            return false
    }
    Send "^{Tab}"
    Sleep TabSearchWait
    return true
}

MakeOverlay(x, y) {
    g := Gui("+AlwaysOnTop -Caption +ToolWindow +E0x20 -DPIScale")
    g.BackColor := "3399FF"
    g.Show("x" x " y" y " w1 h1 NA")
    WinSetTransparent 90, g.Hwnd
    return g
}

SendNormalClick(btn) {
    Hotkey "$" btn, "Off"
    Hotkey "$" btn " Up", "Off"
    Send "{" btn " down}{" btn " up}"
    Hotkey "$" btn, "On"
    Hotkey "$" btn " Up", "On"
}

CaptureToClipboard(L, T, W, H) {
    stride := ((W * 3 + 3) & ~3)
    size := stride * H
    hdcScreen := DllCall("GetDC", "ptr", 0, "ptr")
    hdcMem := DllCall("CreateCompatibleDC", "ptr", hdcScreen, "ptr")
    bi := Buffer(40, 0)
    NumPut("uint", 40, "int", W, "int", H, "ushort", 1, "ushort", 24, "uint", 0, "uint", size, bi)
    bits := 0
    hbm := DllCall("CreateDIBSection", "ptr", hdcScreen, "ptr", bi, "uint", 0, "ptr*", &bits, "ptr", 0, "uint", 0, "ptr")
    ok := false
    if hbm {
        old := DllCall("SelectObject", "ptr", hdcMem, "ptr", hbm, "ptr")
        DllCall("BitBlt", "ptr", hdcMem, "int", 0, "int", 0, "int", W, "int", H, "ptr", hdcScreen, "int", L, "int", T, "uint", 0x40CC0020)
        DllCall("SelectObject", "ptr", hdcMem, "ptr", old)
        hMem := DllCall("GlobalAlloc", "uint", 0x42, "uptr", 40 + size, "ptr")
        if hMem {
            p := DllCall("GlobalLock", "ptr", hMem, "ptr")
            DllCall("RtlMoveMemory", "ptr", p, "ptr", bi, "uptr", 40)
            DllCall("RtlMoveMemory", "ptr", p + 40, "ptr", bits, "uptr", size)
            DllCall("GlobalUnlock", "ptr", hMem)
            opened := false
            Loop 10 {
                if DllCall("OpenClipboard", "ptr", A_ScriptHwnd) {
                    opened := true
                    break
                }
                Sleep 50
            }
            if opened {
                DllCall("EmptyClipboard")
                if DllCall("SetClipboardData", "uint", 8, "ptr", hMem, "ptr")
                    ok := true
                DllCall("CloseClipboard")
            }
            if !ok
                DllCall("GlobalFree", "ptr", hMem)
        }
        DllCall("DeleteObject", "ptr", hbm)
    }
    DllCall("DeleteDC", "ptr", hdcMem)
    DllCall("ReleaseDC", "ptr", 0, "ptr", hdcScreen)
    return ok
}
