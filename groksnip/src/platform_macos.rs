//! macOS: a global event tap, a transparent selection window, and direct tab
//! selection through JavaScript for Automation. Needs Accessibility and
//! Screen Recording. Command-V pastes. Enter is never pressed.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use core_foundation::data::CFData;
use core_graphics::display::CGDisplay;
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CGMouseButton, CallbackResult, EventField,
};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::{CGPoint, CGRect, CGSize};
use core_graphics::image::CGImage;
use core_graphics::window::{kCGWindowImageDefault, kCGWindowListOptionOnScreenOnly};
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSColor,
    NSFloatingWindowLevel, NSMenu, NSMenuItem, NSScreen, NSStatusBar, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{ns_string, MainThreadMarker, NSObject, NSObjectProtocol, NSRect};

use crate::cli::Args;
use crate::clipboard;
use crate::config::{Config, Hotkey, Modifier};
use crate::geom::{chat_click_point, DragFinish, DragSession, MouseButton, Point, Rect};
use crate::imageutil::bgra_to_rgba;
use crate::messages;

const MARK: i64 = 0x6772_6b73;
const VK_V: u16 = 0x09;
const VK_CAPS: u16 = 0x39;

static STATE: Mutex<Option<MacState>> = Mutex::new(None);

struct MacState {
    cfg: Config,
    verbose: bool,
    snip_once: bool,
    mouse_button: Option<MouseButton>,
    modifier_drag: Option<(Modifier, MouseButton)>,
    drag: Option<DragSession>,
    armed: bool,
    caps_down: bool,
}

#[derive(Default)]
struct MenuIvars;

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = MenuIvars]
    struct MenuTarget;

    unsafe impl NSObjectProtocol for MenuTarget {}

    impl MenuTarget {
        #[unsafe(method(snip:))]
        fn snip(&self, _sender: Option<&AnyObject>) {
            if let Ok(mut slot) = STATE.lock() {
                if let Some(state) = slot.as_mut() {
                    state.armed = true;
                }
            }
            notify("Drag a box with the left button. Esc cancels.");
        }
    }
);

impl MenuTarget {
    fn new(mtm: MainThreadMarker) -> objc2::rc::Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(MenuIvars);
        unsafe { msg_send![super(this), init] }
    }
}

pub fn run(args: &Args, cfg: Config) -> Result<()> {
    let mtm = MainThreadMarker::new().context("GrokSnip must start on the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    guide_permissions();

    {
        let mut slot = STATE.lock().expect("state");
        *slot = Some(MacState {
            mouse_button: cfg.mouse_button(),
            modifier_drag: match cfg.modifier_drag() {
                Some(Hotkey::ModifierDrag { modifier, button }) => Some((modifier, button)),
                _ => None,
            },
            cfg,
            verbose: args.verbose,
            snip_once: args.snip,
            drag: None,
            armed: args.snip,
            caps_down: false,
        });
    }

    let target = MenuTarget::new(mtm);
    let status = install_status_item(mtm, &target);
    if args.snip {
        notify("Drag a box with the left button. Esc cancels.");
    }

    let installed = CGEventTap::with_enabled(
        CGEventTapLocation::HID,
        CGEventTapPlacement::HeadInsertEventTap,
        CGEventTapOptions::Default,
        vec![
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::LeftMouseDragged,
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
            CGEventType::RightMouseDragged,
            CGEventType::OtherMouseDown,
            CGEventType::OtherMouseUp,
            CGEventType::OtherMouseDragged,
            CGEventType::MouseMoved,
            CGEventType::FlagsChanged,
            CGEventType::KeyDown,
        ],
        |_proxy, kind, event| on_event(kind, event),
        || {
            app.run();
        },
    );
    if installed.is_err() {
        notify(messages::permission_needed());
        open_privacy_settings();
        // Stay alive so the menu-bar item can explain the next step.
        app.run();
    }
    drop(status);
    drop(target);
    Ok(())
}

fn on_event(kind: CGEventType, event: &CGEvent) -> CallbackResult {
    if event.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA) == MARK {
        return CallbackResult::Keep;
    }
    if matches!(
        kind,
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
    ) {
        return CallbackResult::Keep;
    }
    let point = event.location();
    let at = Point {
        x: point.x as i32,
        y: point.y as i32,
    };
    match kind {
        CGEventType::FlagsChanged => {
            if event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE)
                == i64::from(VK_CAPS)
            {
                if let Ok(mut slot) = STATE.lock() {
                    if let Some(state) = slot.as_mut() {
                        state.caps_down = caps_key_down();
                    }
                }
            }
            CallbackResult::Keep
        }
        CGEventType::KeyDown => {
            if event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) == 0x35 {
                cancel_drag();
            }
            CallbackResult::Keep
        }
        CGEventType::MouseMoved
        | CGEventType::LeftMouseDragged
        | CGEventType::RightMouseDragged
        | CGEventType::OtherMouseDragged => {
            move_drag(at);
            if dragging() {
                CallbackResult::Drop
            } else {
                CallbackResult::Keep
            }
        }
        CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown => {
            let button = button_of(kind, event);
            if begin_drag(at, button) {
                CallbackResult::Drop
            } else {
                CallbackResult::Keep
            }
        }
        CGEventType::LeftMouseUp | CGEventType::RightMouseUp | CGEventType::OtherMouseUp => {
            let button = button_of(kind, event);
            if end_drag(button) {
                CallbackResult::Drop
            } else {
                CallbackResult::Keep
            }
        }
        _ => CallbackResult::Keep,
    }
}

fn button_of(kind: CGEventType, event: &CGEvent) -> MouseButton {
    match kind {
        CGEventType::LeftMouseDown | CGEventType::LeftMouseUp | CGEventType::LeftMouseDragged => {
            MouseButton::Left
        }
        CGEventType::RightMouseDown
        | CGEventType::RightMouseUp
        | CGEventType::RightMouseDragged => MouseButton::Right,
        _ => {
            let number = event.get_integer_value_field(EventField::MOUSE_EVENT_BUTTON_NUMBER);
            if number == 2 {
                MouseButton::Middle
            } else {
                MouseButton::Middle
            }
        }
    }
}

fn begin_drag(origin: Point, button: MouseButton) -> bool {
    let mut show = None;
    let claimed = {
        let Ok(mut slot) = STATE.lock() else {
            return false;
        };
        let Some(state) = slot.as_mut() else {
            return false;
        };
        let from_mouse = state.mouse_button == Some(button);
        let from_modifier = modifier_down(state, button);
        let from_arm = state.armed && button == MouseButton::Left;
        if !from_mouse && !from_modifier && !from_arm {
            return false;
        }
        let mouse_mode = from_mouse && !from_modifier && !from_arm;
        let drag = DragSession::begin(origin, mouse_mode, button);
        if drag.shows_overlay() {
            show = Some(drag.rect());
        }
        state.drag = Some(drag);
        state.armed = false;
        true
    };
    if let Some(rect) = show {
        place_overlay(rect);
    }
    claimed
}

fn move_drag(point: Point) {
    let update = {
        let Ok(mut slot) = STATE.lock() else {
            return;
        };
        let Some(state) = slot.as_mut() else {
            return;
        };
        let Some(drag) = state.drag.as_mut() else {
            return;
        };
        if drag.cancelled {
            return;
        }
        if caps_escape_down() {
            drag.cancel();
            hide_overlay();
            return;
        }
        let was = drag.shows_overlay();
        drag.pointer_moved(point, state.cfg.drag_threshold_px);
        if drag.shows_overlay() {
            Some((was, drag.rect()))
        } else {
            None
        }
    };
    if let Some((_, rect)) = update {
        place_overlay(rect);
    }
}

fn end_drag(button: MouseButton) -> bool {
    let outcome = {
        let Ok(mut slot) = STATE.lock() else {
            return false;
        };
        let Some(state) = slot.as_mut() else {
            return false;
        };
        let Some(drag) = state.drag.take() else {
            return false;
        };
        if drag.button != button {
            state.drag = Some(drag);
            return true;
        }
        let once = state.snip_once;
        let min = state.cfg.min_snip_px;
        let margin = state.cfg.chat_click_margin_px;
        let finish = drag.finish(min);
        Some((finish, once, margin, button))
    };
    hide_overlay();
    let Some((finish, once, margin, button)) = outcome else {
        return false;
    };
    match finish {
        DragFinish::PassThroughClick => replay_click(button),
        DragFinish::Cancelled | DragFinish::TooSmall => {
            if once {
                terminate();
            }
        }
        DragFinish::Snip(rect) => {
            deliver(rect, margin);
            if once {
                terminate();
            }
        }
    }
    true
}

fn dragging() -> bool {
    STATE
        .lock()
        .ok()
        .and_then(|slot| {
            slot.as_ref()
                .and_then(|state| state.drag.as_ref().map(|drag| drag.shows_overlay()))
        })
        .unwrap_or(false)
}

fn cancel_drag() {
    if let Ok(mut slot) = STATE.lock() {
        if let Some(state) = slot.as_mut() {
            if let Some(drag) = state.drag.as_mut() {
                drag.cancel();
            }
            if state.snip_once && state.drag.is_none() {
                drop(slot);
                terminate();
                return;
            }
        }
    }
    hide_overlay();
}

fn modifier_down(state: &MacState, button: MouseButton) -> bool {
    let Some((modifier, trigger)) = &state.modifier_drag else {
        return false;
    };
    if *trigger != button {
        return false;
    }
    match modifier {
        Modifier::CapsLock => state.caps_down || caps_key_down(),
        Modifier::Shift => false,
        Modifier::Ctrl | Modifier::Alt | Modifier::Super => false,
    }
}

fn caps_key_down() -> bool {
    unsafe { CGEventSourceKeyState(CGEventSourceStateID::HIDSystemState as i32, VK_CAPS) }
}

fn caps_escape_down() -> bool {
    unsafe { CGEventSourceKeyState(CGEventSourceStateID::HIDSystemState as i32, 0x35) }
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceKeyState(state_id: i32, keycode: u16) -> bool;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

fn deliver(rect: Rect, margin: i32) {
    thread::sleep(Duration::from_millis(80));
    let Some(rgba) = capture(rect) else {
        notify(messages::capture_failed());
        return;
    };
    let (width, height) = (rect.width as usize, rect.height as usize);
    if clipboard::copy_rgba(width, height, rgba).is_err() {
        notify(messages::capture_failed());
        return;
    }
    let Some(bounds) = find_grok() else {
        notify(messages::grok_not_found());
        return;
    };
    thread::sleep(Duration::from_millis(300));
    let point = chat_click_point(bounds.0, bounds.1, bounds.2, bounds.3, margin);
    click_and_paste(point);
}

fn capture(rect: Rect) -> Option<Vec<u8>> {
    if !unsafe { CGPreflightScreenCaptureAccess() } {
        unsafe {
            CGRequestScreenCaptureAccess();
        }
        notify(messages::permission_needed());
        return None;
    }
    let bounds = CGRect::new(
        &CGPoint::new(rect.x as f64, rect.y as f64),
        &CGSize::new(rect.width as f64, rect.height as f64),
    );
    let image = CGDisplay::screenshot(
        bounds,
        kCGWindowListOptionOnScreenOnly,
        0,
        kCGWindowImageDefault,
    )?;
    Some(image_rgba(&image))
}

fn image_rgba(image: &CGImage) -> Vec<u8> {
    let width = image.width();
    let height = image.height();
    let stride = image.bytes_per_row();
    let data: CFData = image.data();
    let bytes = data.bytes();
    let mut packed = Vec::with_capacity(width.saturating_mul(height).saturating_mul(4));
    for y in 0..height {
        let start = y.saturating_mul(stride);
        let end = start.saturating_add(width.saturating_mul(4));
        if end > bytes.len() {
            break;
        }
        packed.extend_from_slice(&bgra_to_rgba(&bytes[start..end]));
    }
    packed
}

fn find_grok() -> Option<(i32, i32, i32, i32)> {
    let mut child = Command::new("osascript")
        .args(["-l", "JavaScript"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child
        .stdin
        .as_mut()?
        .write_all(FIND_GROK_JS.as_bytes())
        .ok()?;
    drop(child.stdin.take());
    let mut output = String::new();
    child.stdout.as_mut()?.read_to_string(&mut output).ok()?;
    let _ = child.wait();
    parse_bounds(output.trim())
}

fn parse_bounds(text: &str) -> Option<(i32, i32, i32, i32)> {
    let mut parts = text.split(',');
    let left: i32 = parts.next()?.trim().parse().ok()?;
    let top: i32 = parts.next()?.trim().parse().ok()?;
    let right: i32 = parts.next()?.trim().parse().ok()?;
    let bottom: i32 = parts.next()?.trim().parse().ok()?;
    let width = (right - left).max(1);
    let height = (bottom - top).max(1);
    Some((left, top, width, height))
}

fn click_and_paste(point: Point) {
    let Ok(source) = CGEventSource::new(CGEventSourceStateID::HIDSystemState) else {
        return;
    };
    let saved = CGEvent::new(source.clone())
        .ok()
        .map(|event| event.location());
    let at = CGPoint::new(point.x as f64, point.y as f64);
    post_mouse(&source, CGEventType::LeftMouseDown, at, CGMouseButton::Left);
    post_mouse(&source, CGEventType::LeftMouseUp, at, CGMouseButton::Left);
    thread::sleep(Duration::from_millis(150));
    if let Some(saved) = saved {
        let _ = CGDisplay::warp_mouse_cursor_position(saved);
    }
    post_key(&source, VK_V, true, true);
    post_key(&source, VK_V, false, true);
}

fn replay_click(button: MouseButton) {
    let Ok(source) = CGEventSource::new(CGEventSourceStateID::HIDSystemState) else {
        return;
    };
    let (down, up, which) = match button {
        MouseButton::Left => (
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGMouseButton::Left,
        ),
        MouseButton::Right => (
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
            CGMouseButton::Right,
        ),
        MouseButton::Middle => (
            CGEventType::OtherMouseDown,
            CGEventType::OtherMouseUp,
            CGMouseButton::Center,
        ),
    };
    let at = CGEvent::new(source.clone())
        .ok()
        .map(|event| event.location())
        .unwrap_or(CGPoint::new(0.0, 0.0));
    post_mouse(&source, down, at, which);
    post_mouse(&source, up, at, which);
}

fn post_mouse(source: &CGEventSource, kind: CGEventType, at: CGPoint, button: CGMouseButton) {
    if let Ok(event) = CGEvent::new_mouse_event(source.clone(), kind, at, button) {
        event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, MARK);
        if matches!(button, CGMouseButton::Center) {
            event.set_integer_value_field(EventField::MOUSE_EVENT_BUTTON_NUMBER, 2);
        }
        event.post(CGEventTapLocation::HID);
    }
}

fn post_key(source: &CGEventSource, keycode: u16, down: bool, command: bool) {
    if let Ok(event) = CGEvent::new_keyboard_event(source.clone(), keycode, down) {
        if command {
            event.set_flags(CGEventFlags::CGEventFlagCommand);
        }
        event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, MARK);
        event.post(CGEventTapLocation::HID);
    }
}

fn place_overlay(rect: Rect) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let screen_h = NSScreen::mainScreen(mtm)
        .map(|screen| screen.frame().size.height)
        .unwrap_or(0.0);
    let height = rect.height.max(1) as f64;
    let frame = NSRect::new(
        objc2_foundation::NSPoint::new(rect.x as f64, screen_h - rect.y as f64 - height),
        objc2_foundation::NSSize::new(rect.width.max(1) as f64, height),
    );
    OVERLAY.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(window) = slot.as_ref() {
            window.setFrame_display(frame, true);
            return;
        }
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                frame,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
            0x33 as f64 / 255.0,
            0x99 as f64 / 255.0,
            1.0,
            90.0 / 255.0,
        )));
        window.setIgnoresMouseEvents(true);
        window.setLevel(NSFloatingWindowLevel);
        window.orderFrontRegardless();
        *slot = Some(window);
    });
}

fn hide_overlay() {
    OVERLAY.with(|slot| {
        if let Some(window) = slot.borrow_mut().take() {
            window.orderOut(None);
        }
    });
}

std::thread_local! {
    static OVERLAY: std::cell::RefCell<Option<objc2::rc::Retained<NSWindow>>> = const { std::cell::RefCell::new(None) };
}

fn install_status_item(
    mtm: MainThreadMarker,
    target: &MenuTarget,
) -> objc2::rc::Retained<objc2_app_kit::NSStatusItem> {
    let bar = NSStatusBar::systemStatusBar();
    let item = bar.statusItemWithLength(objc2_app_kit::NSVariableStatusItemLength);
    if let Some(button) = item.button(mtm) {
        button.setTitle(ns_string!("GrokSnip"));
    }
    let menu = NSMenu::new(mtm);
    let snip = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Snip"),
            Some(sel!(snip:)),
            ns_string!(""),
        )
    };
    unsafe { snip.setTarget(Some(target)) };
    menu.addItem(&snip);
    let quit = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Quit"),
            Some(sel!(terminate:)),
            ns_string!(""),
        )
    };
    let app = NSApplication::sharedApplication(mtm);
    unsafe { quit.setTarget(Some(&app)) };
    menu.addItem(&quit);
    item.setMenu(Some(&menu));
    // The menu does not retain the target strongly enough for a raw pointer.
    // The caller keeps `target` alive for the whole run.
    item
}

fn terminate() {
    if let Some(mtm) = MainThreadMarker::new() {
        NSApplication::sharedApplication(mtm).terminate(None);
    }
}

fn guide_permissions() {
    let trusted = unsafe { AXIsProcessTrusted() };
    let capture = unsafe { CGPreflightScreenCaptureAccess() };
    if trusted && capture {
        return;
    }
    if !capture {
        unsafe {
            CGRequestScreenCaptureAccess();
        }
    }
    notify(messages::permission_needed());
    open_privacy_settings();
}

fn open_privacy_settings() {
    for url in [
        "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
        "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
    ] {
        let _ = Command::new("open").arg(url).status();
    }
}

fn notify(text: &str) {
    let script = format!(
        "display notification \"{}\" with title \"GrokSnip\"",
        text.replace('\\', "\\\\").replace('"', "\\\"")
    );
    let _ = Command::new("osascript").args(["-e", &script]).status();
    eprintln!("GrokSnip: {text}");
}

const FIND_GROK_JS: &str = r#"
function matches(title) {
  if (!title) return false;
  title = String(title).replace(/^\s+|\s+$/g, '');
  return /(^| - )grok$/i.test(title);
}
var found = '';
function take(bounds) {
  if (found || !bounds) return;
  if (bounds.length >= 4) {
    found = [bounds[0], bounds[1], bounds[2], bounds[3]].join(',');
    return;
  }
  if (bounds.x !== undefined && bounds.width !== undefined) {
    found = [bounds.x, bounds.y, bounds.x + bounds.width, bounds.y + bounds.height].join(',');
  }
}
var systemEvents = Application('System Events');
var browsers = ['Google Chrome', 'Brave Browser', 'Microsoft Edge'];
for (var i = 0; i < browsers.length && !found; i++) {
  var name = browsers[i];
  try {
    if (!systemEvents.processes.byName(name).exists()) continue;
  } catch (e) { continue; }
  var app = Application(name);
  var windows;
  try { windows = app.windows(); } catch (e) { continue; }
  for (var w = 0; w < windows.length && !found; w++) {
    var win = windows[w];
    var tabs;
    try { tabs = win.tabs(); } catch (e) { continue; }
    for (var t = 0; t < tabs.length && !found; t++) {
      var title = '';
      try { title = tabs[t].title(); } catch (e) { continue; }
      if (matches(title)) {
        try { win.activeTabIndex = t + 1; } catch (e) {}
        try { win.index = 1; } catch (e) {}
        try { app.activate(); } catch (e) {}
        try { take(win.bounds()); } catch (e) {}
      }
    }
  }
}
var bots = ['Grok Bot', 'Grok'];
for (var b = 0; b < bots.length && !found; b++) {
  try {
    if (!systemEvents.processes.byName(bots[b]).exists()) continue;
    var bot = Application(bots[b]);
    bot.activate();
    var botWindows = bot.windows();
    if (botWindows.length > 0) take(botWindows[0].bounds());
  } catch (e) {}
}
found;
"#;
