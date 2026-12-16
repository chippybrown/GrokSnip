//! Windows feature parity with GrokSnip.ahk: a low-level mouse hook, a
//! transparent selection box, a clipboard DIB, then Chrome / Brave / Edge
//! tab search and a paste into the chat. Enter is never pressed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, BOOL, COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, ClientToScreen, CreateCompatibleDC, CreateDIBSection, CreateSolidBrush, DeleteDC,
    DeleteObject, GetDC, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
    HBITMAP, HGDIOBJ, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    AttachThreadInput, CreateMutexW, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, SendInput, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD,
    INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
    MOD_WIN, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, VIRTUAL_KEY,
    VK_CAPITAL, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_SHIFT, VK_TAB,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, BringWindowToTop, CallNextHookEx, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GetClassNameW, GetClientRect,
    GetCursorPos, GetForegroundWindow, GetMessageW, GetWindowTextW, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, KillTimer, LoadIconW, PostMessageW, PostQuitMessage, RegisterClassW,
    SetCursorPos, SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos,
    SetWindowsHookExW, ShowWindow, TrackPopupMenu, TranslateMessage, UnhookWindowsHookEx,
    CS_HREDRAW, CS_VREDRAW, HICON, HMENU, HWND_MESSAGE, HWND_TOPMOST, IDI_APPLICATION,
    KBDLLHOOKSTRUCT, LWA_ALPHA, MF_STRING, MSG, MSLLHOOKSTRUCT, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_RESTORE, SW_SHOW, SW_SHOWNA, TPM_RIGHTBUTTON, WH_KEYBOARD_LL, WH_MOUSE_LL, WINDOW_EX_STYLE,
    WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_MOUSEMOVE, WM_NULL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WM_USER, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::cli::Args;
use crate::clipboard;
use crate::config::{Config, Hotkey, Modifier};
use crate::geom::{chat_click_point, DragFinish, DragSession, MouseButton, Point};
use crate::imageutil::bgra_to_rgba;
use crate::messages;
use crate::search::{find_grok_tab, BrowserHost, SearchConfig};

const WM_TRAY: u32 = WM_USER + 1;
const WM_FINISH: u32 = WM_USER + 2;
const LLMHF_INJECTED: u32 = 0x0000_0001;
const LLKHF_UP: u32 = 0x0080;
const ID_SNIP: usize = 1;
const ID_EXIT: usize = 2;

static PASS: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<State>> = Mutex::new(None);

struct State {
    cfg: Config,
    verbose: bool,
    snip_once: bool,
    hwnd: HWND,
    mouse_button: Option<MouseButton>,
    modifier_drag: Option<(Modifier, MouseButton)>,
    drag: Option<DragSession>,
    overlay: Option<HWND>,
    armed: bool,
    caps_down: bool,
    pending: Option<DragFinish>,
    quit_after: bool,
}

// HWND is a pointer newtype. The hook and the message loop share one thread;
// the mutex only exists so the hook can see the state.
unsafe impl Send for State {}

pub fn run(args: &Args, cfg: Config) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let _mutex = single_instance()?;
    let module = unsafe { GetModuleHandleW(None)? };
    let instance = HINSTANCE(module.0);
    register_classes(instance)?;
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("GrokSnipMsg"),
            w!("GrokSnip"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            instance,
            None,
        )?
    };
    {
        let mut slot = STATE.lock().expect("state");
        *slot = Some(State {
            mouse_button: cfg.mouse_button(),
            modifier_drag: match cfg.modifier_drag() {
                Some(Hotkey::ModifierDrag { modifier, button }) => Some((modifier, button)),
                _ => None,
            },
            cfg,
            verbose: args.verbose,
            snip_once: args.snip,
            hwnd,
            drag: None,
            overlay: None,
            armed: args.snip,
            caps_down: false,
            pending: None,
            quit_after: false,
        });
    }
    add_tray(hwnd)?;
    let mouse_hook = unsafe {
        SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), instance, 0)
            .context("installing the mouse hook")?
    };
    let key_hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), instance, 0).ok() };
    register_configured_hotkey(hwnd);
    if args.snip {
        balloon(hwnd, "Drag a box with the left button. Esc cancels.");
    }
    let mut msg = MSG::default();
    loop {
        let status = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if status.0 <= 0 {
            break;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    unsafe {
        let _ = UnhookWindowsHookEx(mouse_hook);
        if let Some(hook) = key_hook {
            let _ = UnhookWindowsHookEx(hook);
        }
        remove_tray(hwnd);
    }
    Ok(())
}

fn single_instance() -> Result<HANDLE> {
    let handle = unsafe { CreateMutexW(None, true, w!("Local\\GrokSnip"))? };
    if unsafe { windows::Win32::Foundation::GetLastError() }
        == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
    {
        eprintln!("GrokSnip is already running.");
        std::process::exit(0);
    }
    Ok(handle)
}

fn register_classes(instance: HINSTANCE) -> Result<()> {
    unsafe {
        let brush = CreateSolidBrush(COLORREF(0x00FF_9933));
        let mut overlay = WNDCLASSW::default();
        overlay.hInstance = instance;
        overlay.lpszClassName = w!("GrokSnipOverlay");
        overlay.lpfnWndProc = Some(overlay_proc);
        overlay.hbrBackground = brush;
        overlay.style = CS_HREDRAW | CS_VREDRAW;
        if RegisterClassW(&overlay) == 0 {
            anyhow::bail!("could not register the selection window");
        }
        let mut message = WNDCLASSW::default();
        message.hInstance = instance;
        message.lpszClassName = w!("GrokSnipMsg");
        message.lpfnWndProc = Some(wnd_proc);
        if RegisterClassW(&message) == 0 {
            anyhow::bail!("could not register the message window");
        }
    }
    Ok(())
}

fn register_configured_hotkey(hwnd: HWND) {
    let Some(state) = STATE.lock().ok() else {
        return;
    };
    let Some(state) = state.as_ref() else {
        return;
    };
    let Some(Hotkey::Chord { modifiers, key }) = state.cfg.chord() else {
        return;
    };
    let mut mods = MOD_NOREPEAT;
    for modifier in modifiers {
        mods |= match modifier {
            Modifier::Ctrl => MOD_CONTROL,
            Modifier::Alt => MOD_ALT,
            Modifier::Shift => MOD_SHIFT,
            Modifier::Super => MOD_WIN,
            Modifier::CapsLock => HOT_KEY_MODIFIERS(0),
        };
    }
    let Some(vk) = virtual_key(&key) else {
        return;
    };
    unsafe {
        let _ = RegisterHotKey(hwnd, 1, mods, u32::from(vk));
    }
}

fn virtual_key(key: &str) -> Option<u16> {
    let mut chars = key.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if ch.is_ascii_alphanumeric() {
        Some(u16::from(ch.to_ascii_uppercase() as u8))
    } else {
        None
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_FINISH => {
            finish_gesture(hwnd);
            LRESULT(0)
        }
        WM_TIMER => {
            poll_escape();
            LRESULT(0)
        }
        WM_HOTKEY => {
            if let Ok(mut slot) = STATE.lock() {
                if let Some(state) = slot.as_mut() {
                    state.armed = true;
                }
            }
            balloon(hwnd, "Drag a box with the left button. Esc cancels.");
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xffff {
                ID_SNIP => {
                    if let Ok(mut slot) = STATE.lock() {
                        if let Some(state) = slot.as_mut() {
                            state.armed = true;
                        }
                    }
                    balloon(hwnd, "Drag a box with the left button. Esc cancels.");
                }
                ID_EXIT => unsafe { PostQuitMessage(0) },
                _ => {}
            }
            LRESULT(0)
        }
        WM_TRAY => {
            let event = lparam.0 as u32;
            if event == WM_RBUTTONUP || event == tray_context_menu() {
                show_menu(hwnd);
            } else if event == WM_LBUTTONUP {
                if let Ok(mut slot) = STATE.lock() {
                    if let Some(state) = slot.as_mut() {
                        state.armed = true;
                    }
                }
                balloon(hwnd, "Drag a box with the left button. Esc cancels.");
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn tray_context_menu() -> u32 {
    0x007B
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let _ = AppendMenuW(menu, MF_STRING, ID_SNIP, w!("Snip"));
        let _ = AppendMenuW(menu, MF_STRING, ID_EXIT, w!("Exit"));
        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, point.x, point.y, 0, hwnd, None);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    }
}

fn poll_escape() {
    if !escape_down() {
        return;
    }
    let hwnd = {
        let Ok(mut slot) = STATE.lock() else {
            return;
        };
        let Some(state) = slot.as_mut() else {
            return;
        };
        if let Some(drag) = state.drag.as_mut() {
            drag.cancel();
            destroy_overlay(state);
            return;
        }
        if state.snip_once {
            state.hwnd
        } else {
            return;
        }
    };
    unsafe { PostQuitMessage(0) };
    let _ = hwnd;
}

fn finish_gesture(hwnd: HWND) {
    let pending = {
        let Ok(mut slot) = STATE.lock() else {
            return;
        };
        let Some(state) = slot.as_mut() else {
            return;
        };
        let pending = state.pending.take();
        let once = state.snip_once;
        if matches!(pending, Some(DragFinish::Cancelled | DragFinish::TooSmall)) && once {
            state.quit_after = true;
        }
        pending
    };
    match pending {
        Some(DragFinish::PassThroughClick) => {
            let button = STATE
                .lock()
                .ok()
                .and_then(|slot| slot.as_ref().and_then(|state| state.mouse_button));
            if let Some(button) = button {
                replay_click(button);
            }
        }
        Some(DragFinish::Snip(rect)) => {
            deliver(rect);
            let quit = STATE
                .lock()
                .ok()
                .and_then(|slot| slot.as_ref().map(|state| state.snip_once))
                .unwrap_or(false);
            if quit {
                unsafe { PostQuitMessage(0) };
            }
        }
        Some(DragFinish::Cancelled) | Some(DragFinish::TooSmall) => {
            let quit = STATE
                .lock()
                .ok()
                .and_then(|slot| slot.as_ref().map(|state| state.quit_after))
                .unwrap_or(false);
            if quit {
                unsafe { PostQuitMessage(0) };
            }
        }
        None => {}
    }
    let _ = hwnd;
}

fn deliver(rect: crate::geom::Rect) {
    thread::sleep(Duration::from_millis(80));
    let cfg = STATE
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().map(|state| state.cfg.clone()));
    let Some(cfg) = cfg else {
        return;
    };
    let Ok(rgba) = capture(rect) else {
        balloon_from_state(messages::capture_failed());
        return;
    };
    if clipboard::copy_rgba(rect.width as usize, rect.height as usize, rgba).is_err() {
        balloon_from_state(messages::capture_failed());
        return;
    }
    let mut host = WinHost {
        max_wait_ms: cfg.tab_search_wait_ms,
    };
    let found = find_grok_tab(
        &mut host,
        &SearchConfig {
            max_tabs: cfg.tab_search_max as usize,
        },
    );
    let window = found.or_else(find_grok_bot);
    let Some(window) = window else {
        balloon_from_state(messages::grok_not_found());
        return;
    };
    if !activate_window(window) {
        balloon_from_state(messages::activate_failed());
        return;
    }
    thread::sleep(Duration::from_millis(300));
    if let Some(point) = client_click(window, cfg.chat_click_margin_px) {
        click_and_paste(point);
    } else {
        let _ = send_ctrl_v();
    }
}

fn balloon_from_state(text: &str) {
    if let Ok(slot) = STATE.lock() {
        if let Some(state) = slot.as_ref() {
            balloon(state.hwnd, text);
        }
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 || PASS.load(Ordering::SeqCst) {
        return CallNextHookEx(None, code, wparam, lparam);
    }
    let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
    if info.flags & LLMHF_INJECTED != 0 {
        return CallNextHookEx(None, code, wparam, lparam);
    }
    let message = wparam.0 as u32;
    let point = Point {
        x: info.pt.x,
        y: info.pt.y,
    };
    let mut post_finish = false;
    let mut hwnd = None;
    {
        let Ok(mut slot) = STATE.lock() else {
            return CallNextHookEx(None, code, wparam, lparam);
        };
        let Some(state) = slot.as_mut() else {
            return CallNextHookEx(None, code, wparam, lparam);
        };
        hwnd = Some(state.hwnd);
        let button = match message {
            WM_LBUTTONDOWN | WM_LBUTTONUP => Some(MouseButton::Left),
            WM_MBUTTONDOWN | WM_MBUTTONUP => Some(MouseButton::Middle),
            WM_RBUTTONDOWN | WM_RBUTTONUP => Some(MouseButton::Right),
            _ => None,
        };
        let is_down = matches!(message, WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_RBUTTONDOWN);
        let is_up = matches!(message, WM_LBUTTONUP | WM_MBUTTONUP | WM_RBUTTONUP);
        if message == WM_MOUSEMOVE {
            if let Some(drag) = state.drag.as_mut() {
                if escape_down() {
                    drag.cancel();
                    destroy_overlay(state);
                } else if !drag.cancelled {
                    let was = drag.shows_overlay();
                    drag.pointer_moved(point, state.cfg.drag_threshold_px);
                    if drag.shows_overlay() {
                        let rect = drag.rect();
                        if was {
                            move_overlay(state, rect);
                        } else {
                            show_overlay(state, rect);
                        }
                    }
                }
            }
            return CallNextHookEx(None, code, wparam, lparam);
        }
        let Some(button) = button else {
            return CallNextHookEx(None, code, wparam, lparam);
        };
        if is_down {
            let from_mouse = state.mouse_button == Some(button);
            let from_modifier = modifier_down(state, button);
            let from_arm = state.armed && button == MouseButton::Left;
            if !from_mouse && !from_modifier && !from_arm {
                return CallNextHookEx(None, code, wparam, lparam);
            }
            let mouse_mode = from_mouse && !from_modifier && !from_arm;
            let drag = DragSession::begin(point, mouse_mode, button);
            if drag.shows_overlay() {
                let rect = drag.rect();
                show_overlay(state, rect);
            }
            state.drag = Some(drag);
            state.armed = false;
            let _ = SetTimer(state.hwnd, 1, 15, None);
            return LRESULT(1);
        }
        if is_up {
            let Some(drag) = state.drag.take() else {
                return CallNextHookEx(None, code, wparam, lparam);
            };
            if drag.button != button {
                state.drag = Some(drag);
                return CallNextHookEx(None, code, wparam, lparam);
            }
            let _ = KillTimer(state.hwnd, 1);
            destroy_overlay(state);
            let finish = drag.finish(state.cfg.min_snip_px);
            // Remember which button to replay. mouse_button may differ from the
            // button that was held when a modifier drag is cancelled; replay
            // uses the session button, stored by overwriting a copy below.
            state.pending = Some(finish);
            if matches!(finish, DragFinish::PassThroughClick) {
                state.mouse_button = Some(button);
            }
            post_finish = true;
        }
    }
    if post_finish {
        if let Some(hwnd) = hwnd {
            let _ = PostMessageW(hwnd, WM_FINISH, WPARAM(0), LPARAM(0));
        }
        return LRESULT(1);
    }
    CallNextHookEx(None, code, wparam, lparam)
}

fn modifier_down(state: &State, button: MouseButton) -> bool {
    let Some((modifier, trigger)) = &state.modifier_drag else {
        return false;
    };
    if *trigger != button {
        return false;
    }
    match modifier {
        Modifier::CapsLock => state.caps_down,
        Modifier::Shift => key_async_down(VK_SHIFT),
        Modifier::Ctrl => key_async_down(VK_CONTROL),
        Modifier::Alt => key_async_down(VK_MENU),
        Modifier::Super => key_async_down(VK_LWIN),
    }
}

fn key_async_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(i32::from(key.0)) as u16 & 0x8000 != 0 }
}

fn escape_down() -> bool {
    key_async_down(VK_ESCAPE)
}

unsafe extern "system" fn key_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 || PASS.load(Ordering::SeqCst) {
        return CallNextHookEx(None, code, wparam, lparam);
    }
    let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
    if info.flags.0 & LLKHF_UP != 0 && info.vkCode == u32::from(VK_CAPITAL.0) {
        if let Ok(mut slot) = STATE.lock() {
            if let Some(state) = slot.as_mut() {
                if wants_caps_modifier(state) {
                    state.caps_down = false;
                    return LRESULT(1);
                }
            }
        }
        return CallNextHookEx(None, code, wparam, lparam);
    }
    if info.vkCode == u32::from(VK_CAPITAL.0) && info.flags.0 & LLKHF_UP == 0 {
        let shift = key_async_down(VK_SHIFT);
        if let Ok(mut slot) = STATE.lock() {
            if let Some(state) = slot.as_mut() {
                if wants_caps_modifier(state) {
                    if shift {
                        // Let Shift+Caps Lock toggle the lock, as the script does.
                        return CallNextHookEx(None, code, wparam, lparam);
                    }
                    state.caps_down = true;
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn wants_caps_modifier(state: &State) -> bool {
    matches!(state.modifier_drag, Some((Modifier::CapsLock, _)))
}

fn show_overlay(state: &mut State, rect: crate::geom::Rect) {
    if state.overlay.is_some() {
        move_overlay(state, rect);
        return;
    }
    unsafe {
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("GrokSnipOverlay"),
            w!(""),
            WS_POPUP,
            rect.x,
            rect.y,
            rect.width.max(1),
            rect.height.max(1),
            None,
            None,
            GetModuleHandleW(None).unwrap_or_default(),
            None,
        ) else {
            return;
        };
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 90, LWA_ALPHA);
        let _ = ShowWindow(hwnd, SW_SHOWNA);
        state.overlay = Some(hwnd);
    }
}

fn move_overlay(state: &State, rect: crate::geom::Rect) {
    let Some(hwnd) = state.overlay else {
        return;
    };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            rect.x,
            rect.y,
            rect.width.max(1),
            rect.height.max(1),
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

fn destroy_overlay(state: &mut State) {
    if let Some(hwnd) = state.overlay.take() {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

fn replay_click(button: MouseButton) {
    PASS.store(true, Ordering::SeqCst);
    let _ = send_button(button, true);
    let _ = send_button(button, false);
    PASS.store(false, Ordering::SeqCst);
}

fn click_and_paste(point: Point) {
    let mut saved = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut saved);
        let _ = SetCursorPos(point.x, point.y);
    }
    thread::sleep(Duration::from_millis(30));
    PASS.store(true, Ordering::SeqCst);
    let _ = send_button(MouseButton::Left, true);
    let _ = send_button(MouseButton::Left, false);
    PASS.store(false, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(150));
    unsafe {
        let _ = SetCursorPos(saved.x, saved.y);
    }
    let _ = send_ctrl_v();
}

fn send_button(button: MouseButton, down: bool) -> Result<()> {
    let flags = match (button, down) {
        (MouseButton::Left, true) => MOUSEEVENTF_LEFTDOWN,
        (MouseButton::Left, false) => MOUSEEVENTF_LEFTUP,
        (MouseButton::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
        (MouseButton::Middle, false) => MOUSEEVENTF_MIDDLEUP,
        (MouseButton::Right, true) => MOUSEEVENTF_RIGHTDOWN,
        (MouseButton::Right, false) => MOUSEEVENTF_RIGHTUP,
    };
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
    Ok(())
}

fn send_key(vk: VIRTUAL_KEY, up: bool) -> Result<()> {
    let mut flags = KEYEVENTF_KEYUP;
    if !up {
        flags = windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0);
    }
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
    Ok(())
}

fn send_ctrl_tab() -> bool {
    send_key(VK_CONTROL, false).is_ok()
        && send_key(VK_TAB, false).is_ok()
        && send_key(VK_TAB, true).is_ok()
        && send_key(VK_CONTROL, true).is_ok()
}

fn send_ctrl_v() -> Result<()> {
    let vk_v = VIRTUAL_KEY(b'V' as u16);
    send_key(VK_CONTROL, false)?;
    send_key(vk_v, false)?;
    send_key(vk_v, true)?;
    send_key(VK_CONTROL, true)?;
    Ok(())
}

fn capture(rect: crate::geom::Rect) -> Result<Vec<u8>> {
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            anyhow::bail!("no screen dc");
        }
        let memory = CreateCompatibleDC(screen);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = rect.width;
        info.bmiHeader.biHeight = -rect.height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = 0;
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let previous = SelectObject(memory, bitmap);
        let _ = BitBlt(
            memory,
            0,
            0,
            rect.width,
            rect.height,
            screen,
            rect.x,
            rect.y,
            SRCCOPY,
        );
        let len = (rect.width as usize)
            .saturating_mul(rect.height as usize)
            .saturating_mul(4);
        let bytes = if bits.is_null() || len == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(bits as *const u8, len).to_vec()
        };
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        if bytes.is_empty() {
            anyhow::bail!("empty capture");
        }
        Ok(bgra_to_rgba(&bytes))
    }
}

struct WinHost {
    max_wait_ms: u64,
}

impl BrowserHost for WinHost {
    type Id = HWND;

    fn browser_windows(&self) -> Vec<HWND> {
        enum_top_windows()
            .into_iter()
            .filter(|hwnd| is_browser(*hwnd))
            .collect()
    }

    fn raw_title(&self, id: HWND) -> String {
        window_title(id)
    }

    fn can_search_tabs(&self, id: HWND) -> bool {
        let visible = unsafe { IsWindowVisible(id).as_bool() };
        visible && !window_title(id).is_empty()
    }

    fn is_minimized(&self, id: HWND) -> bool {
        unsafe { IsIconic(id).as_bool() }
    }

    fn restore(&mut self, id: HWND) {
        unsafe {
            let _ = ShowWindow(id, SW_RESTORE);
        }
    }

    fn activate(&mut self, id: HWND) -> bool {
        activate_window(id)
    }

    fn send_ctrl_tab(&mut self, id: HWND) -> bool {
        if unsafe { GetForegroundWindow() } != id && !activate_window(id) {
            return false;
        }
        if !send_ctrl_tab() {
            return false;
        }
        thread::sleep(Duration::from_millis(self.max_wait_ms));
        true
    }
}

fn enum_top_windows() -> Vec<HWND> {
    let mut windows = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(enum_proc),
            LPARAM(&mut windows as *mut Vec<HWND> as isize),
        );
    }
    windows
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let windows = &mut *(lparam.0 as *mut Vec<HWND>);
    windows.push(hwnd);
    BOOL(1)
}

fn is_browser(hwnd: HWND) -> bool {
    class_name(hwnd) == "Chrome_WidgetWin_1" && is_browser_exe(&exe_name(hwnd))
}

fn is_browser_exe(name: &str) -> bool {
    matches!(name, "chrome.exe" | "brave.exe" | "msedge.exe")
}

fn find_grok_bot() -> Option<HWND> {
    enum_top_windows()
        .into_iter()
        .find(|hwnd| exe_name(*hwnd) == "grok bot.exe")
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n as usize])
}

fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn exe_name(hwnd: HWND) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return String::new();
        }
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        if ok.is_err() {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    }
}

fn activate_window(hwnd: HWND) -> bool {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let foreground = GetForegroundWindow();
        let current = GetCurrentThreadId();
        let foreground_thread = GetWindowThreadProcessId(foreground, None);
        let target_thread = GetWindowThreadProcessId(hwnd, None);
        if foreground_thread != 0 {
            let _ = AttachThreadInput(current, foreground_thread, true);
        }
        if target_thread != 0 && target_thread != current {
            let _ = AttachThreadInput(current, target_thread, true);
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = BringWindowToTop(hwnd);
        if foreground_thread != 0 {
            let _ = AttachThreadInput(current, foreground_thread, false);
        }
        if target_thread != 0 && target_thread != current {
            let _ = AttachThreadInput(current, target_thread, false);
        }
    }
    for _ in 0..40 {
        if unsafe { GetForegroundWindow() } == hwnd {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let foreground = unsafe { GetForegroundWindow() };
    foreground == hwnd
}

fn client_click(hwnd: HWND, margin: i32) -> Option<Point> {
    unsafe {
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect).ok()?;
        let mut origin = POINT { x: 0, y: 0 };
        if ClientToScreen(hwnd, &mut origin).0 == 0 {
            return None;
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        Some(chat_click_point(origin.x, origin.y, width, height, margin))
    }
}

fn add_tray(hwnd: HWND) -> Result<()> {
    unsafe {
        let mut data = notify_data(hwnd);
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = LoadIconW(None, IDI_APPLICATION)?;
        write_wide(messages::tooltip(), &mut data.szTip);
        Shell_NotifyIconW(NIM_ADD, &data)
            .ok()
            .context("adding the tray icon")?;
    }
    Ok(())
}

fn balloon(hwnd: HWND, text: &str) {
    unsafe {
        let mut data = notify_data(hwnd);
        data.uFlags = NIF_INFO;
        write_wide("GrokSnip", &mut data.szInfoTitle);
        write_wide(text, &mut data.szInfo);
        data.dwInfoFlags = NIIF_INFO;
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

fn remove_tray(hwnd: HWND) {
    unsafe {
        let data = notify_data(hwnd);
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

fn notify_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data
}

fn write_wide(text: &str, out: &mut [u16]) {
    if out.is_empty() {
        return;
    }
    let mut n = 0;
    for unit in text.encode_utf16() {
        if n + 1 >= out.len() {
            break;
        }
        out[n] = unit;
        n += 1;
    }
    out[n] = 0;
}

// Keep a few imports live for the compiler while the hook types settle.
#[allow(dead_code)]
fn _used(icon: HICON, menu: HMENU, bitmap: HBITMAP, object: HGDIOBJ, pcwstr: PCWSTR) {
    let _ = (icon, menu, bitmap, object, pcwstr);
}
