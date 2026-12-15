#Requires AutoHotkey v2.0
#SingleInstance Force
; ===== GrokSnip: hold hotkey + left-drag to snip a screen region into Grok Bot =====
; --- CONFIG (one line each) ---
Hotkey_Combo := "CapsLock & LButton"   ; hold CapsLock + left-drag. Esc while dragging cancels. Shift+CapsLock = normal caps toggle.
Mouse_Trigger := "MButton"             ; hold the middle mouse button + drag to snip. A click without dragging (< 8 px) works as a normal middle click.
ChromeGrokTitle := "i)(^| - )Grok$"   ; Chrome window whose ACTIVE tab title is "Grok" or ends in " - Grok"
GrokWinMatch := "ahk_exe Grok Bot.exe"   ; fallback: Grok Bot desktop app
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
    SetTitleMatchMode "RegEx"
    hwnd := 0
    for h in WinGetList("ahk_exe chrome.exe ahk_class Chrome_WidgetWin_1") {
        tt := Trim(RegExReplace(WinGetTitle(h), " - Google Chrome( .*)?$"))
        if RegExMatch(tt, ChromeGrokTitle) {
            hwnd := h
            break
        }
    }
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
