#Requires AutoHotkey v2.0
#SingleInstance Force
; ===== GrokSnip: hold hotkey + left-drag to snip a screen region into your Grok tab (Chrome, Brave or Edge) =====
; --- CONFIG (one line each) ---
Hotkey_Combo := "CapsLock & LButton"   ; hold CapsLock + left-drag. Esc while dragging cancels. Shift+CapsLock = normal caps toggle.
Mouse_Trigger := "MButton"             ; hold the middle mouse button + drag to snip. A click without dragging (< 8 px) works as a normal middle click.
ChromeGrokTitle := "i)(^| - )Grok$"   ; browser tab whose title is "Grok" or ends in " - Grok" (Chrome, Brave, Microsoft Edge).
                                      ; If it is not the active tab, GrokSnip flips through each browser window's tabs to find it.
BrowserExes := ["chrome.exe", "brave.exe", "msedge.exe"]   ; browsers to search (all use window class Chrome_WidgetWin_1)
TabSearchMax := 40                     ; most tabs to flip through per browser window while looking for the Grok tab
TabSearchWait := 120                   ; ms to wait after each Ctrl+Tab for the window title to update
GrokWinMatch := "ahk_exe Grok Bot.exe"   ; fallback: Grok Bot desktop app (only if no Grok tab is found in any browser)
; --------------------------------
CoordMode "Mouse", "Screen"
DllCall("SetThreadDpiAwarenessContext", "ptr", -4, "ptr")   ; per-monitor DPI aware: real pixels
A_IconTip := "GrokSnip (hold CapsLock or the middle mouse button and drag)"
A_TrayMenu.Delete()
A_TrayMenu.Add("Reload", (*) => Reload())
A_TrayMenu.Add("Exit", (*) => ExitApp())
Hotkey Hotkey_Combo, StartSnip
+CapsLock::SetCapsLockState(!GetKeyState("CapsLock", "T"))   ; Shift+CapsLock still toggles caps
if (Mouse_Trigger != "") {
    Hotkey "$" Mouse_Trigger, MouseTriggerDown          ; swallow the press so the normal button action is not triggered while dragging
    Hotkey "$" Mouse_Trigger " Up", (*) => ""           ; swallow the release too
}

MouseTriggerDown(*) {
    StartSnipEx(Mouse_Trigger, true)
}

StartSnip(*) {
    StartSnipEx("LButton", false)
}

StartSnipEx(heldBtn, mouseMode) {
    MouseGetPos &x0, &y0
    g := 0
    dragged := !mouseMode          ; mouse mode: wait until the pointer moves >= 8 px before drawing
    if dragged
        g := MakeOverlay(x0, y0)
    cancelled := false
    L := x0, T := y0, W := 1, H := 1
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
        TrayTip "No Grok tab in Chrome and no Grok Bot window found. Image is on the clipboard - paste it yourself.", "GrokSnip"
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
