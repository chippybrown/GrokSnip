//! X11 middle-button (and Caps Lock) gesture.
//!
//! The button is grabbed in sync mode. A press that never moves 8px is replayed
//! with the XTest extension so a quick middle click still pastes the primary
//! selection. A real drag is not replayed. Esc cancels.

use std::io::Read;
use std::os::fd::AsRawFd;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use x11rb::connection::Connection;
use x11rb::protocol::xkb;
use x11rb::protocol::xproto::*;
use x11rb::protocol::{xtest, Event};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::cli::Args;
use crate::clipboard;
use crate::config::{Config, Hotkey, Modifier};
use crate::geom::{chat_click_point, DragFinish, DragSession, MouseButton, Point, Rect};
use crate::imageutil::pixmap_to_rgba;
use crate::messages;
use crate::search::{find_grok_tab, BrowserHost, SearchConfig};

use super::{notify, tray, CommandMsg, Wake};

struct Atoms {
    client_list: Atom,
    net_wm_name: Atom,
    pid: Atom,
    state: Atom,
    state_hidden: Atom,
    active: Atom,
    opacity: Atom,
}

struct Keys {
    escape: u8,
    tab: u8,
    control: u8,
    shift: u8,
    caps: u8,
    letter_v: u8,
    chord: Option<(u16, u8)>,
}

struct App {
    conn: RustConnection,
    root: Window,
    depth: u8,
    red_mask: u32,
    green_mask: u32,
    blue_mask: u32,
    lsb_first: bool,
    atoms: Atoms,
    keys: Keys,
    cfg: Config,
    verbose: bool,
    snip_once: bool,
    mouse_button: Option<MouseButton>,
    modifier_drag: Option<(Modifier, MouseButton)>,
    drag: Option<DragSession>,
    overlay: Option<Window>,
    armed: bool,
    caps_down: bool,
    quit: bool,
}

pub fn run(args: &Args, cfg: Config) -> Result<()> {
    let (conn, screen_num) = x11rb::connect(None)
        .context("connecting to X11. On Wayland, bind a shortcut to `groksnip --snip` instead")?;
    let setup = conn.setup();
    let screen = &setup.roots[screen_num];
    let root = screen.root;
    let depth = screen.root_depth;
    let (red_mask, green_mask, blue_mask) = visual_masks(screen);
    let lsb_first = setup.image_byte_order == ImageOrder::LSB_FIRST;
    let atoms = intern_atoms(&conn)?;
    let keys = resolve_keys(&conn, &cfg)?;
    let mut app = App {
        conn,
        root,
        depth,
        red_mask,
        green_mask,
        blue_mask,
        lsb_first,
        atoms,
        keys,
        mouse_button: cfg.mouse_button(),
        modifier_drag: match cfg.modifier_drag() {
            Some(Hotkey::ModifierDrag { modifier, button }) => Some((modifier, button)),
            _ => None,
        },
        cfg,
        verbose: args.verbose,
        snip_once: args.snip,
        drag: None,
        overlay: None,
        armed: args.snip,
        caps_down: false,
        quit: false,
    };
    app.install_grabs()?;
    if app.snip_once {
        notify("GrokSnip", "Drag a box with the left button. Esc cancels.");
    }
    let (wake, wake_read) = Wake::pair()?;
    let (tx, rx) = std::sync::mpsc::channel();
    let _tray = tray::install(tx, Some(wake), false);
    app.event_loop(rx, wake_read)?;
    app.destroy_overlay()?;
    Ok(())
}

impl App {
    fn log(&self, message: impl AsRef<str>) {
        if self.verbose {
            eprintln!("groksnip: {}", message.as_ref());
        }
    }

    fn install_grabs(&self) -> Result<()> {
        if let Some(button) = self.mouse_button {
            self.grab_button(button_index(button))?;
        }
        if self.modifier_drag.is_some() || self.snip_once {
            self.grab_button(ButtonIndex::M1)?;
        }
        if self.modifier_drag.as_ref().map(|(m, _)| m) == Some(&Modifier::CapsLock)
            && self.keys.caps != 0
        {
            self.grab_key(self.keys.caps, 0)?;
        }
        if let Some((mods, keycode)) = self.keys.chord {
            if keycode != 0 {
                self.grab_key(keycode, mods)?;
            }
        }
        self.conn.flush()?;
        Ok(())
    }

    fn grab_button(&self, button: ButtonIndex) -> Result<()> {
        let mask = pointer_mask();
        let cookie = self.conn.grab_button(
            false,
            self.root,
            mask,
            GrabMode::SYNC,
            GrabMode::ASYNC,
            x11rb::NONE,
            x11rb::NONE,
            button,
            ModMask::ANY,
        )?;
        if cookie.check().is_ok() {
            return Ok(());
        }
        // AnyModifier fails outright when another client already grabbed one
        // combination. Grab the combinations a user actually has down.
        let lock = u16::from(ModMask::LOCK);
        let num = u16::from(ModMask::M2);
        for extra in [0, lock, num, lock | num] {
            let cookie = self.conn.grab_button(
                false,
                self.root,
                mask,
                GrabMode::SYNC,
                GrabMode::ASYNC,
                x11rb::NONE,
                x11rb::NONE,
                button,
                ModMask::from(extra),
            )?;
            let _ = cookie.check();
        }
        Ok(())
    }

    fn grab_key(&self, keycode: u8, base: u16) -> Result<()> {
        let lock = u16::from(ModMask::LOCK);
        let num = u16::from(ModMask::M2);
        for extra in [0, lock, num, lock | num] {
            // Skip adding lock twice when the chord already includes Caps Lock.
            let mods = ModMask::from(base | extra);
            let cookie = self.conn.grab_key(
                false,
                self.root,
                mods,
                keycode,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            )?;
            let _ = cookie.check();
        }
        Ok(())
    }

    fn event_loop(
        &mut self,
        rx: Receiver<CommandMsg>,
        mut wake_read: std::os::unix::net::UnixStream,
    ) -> Result<()> {
        let xfd = self.conn.stream().as_raw_fd();
        let wfd = wake_read.as_raw_fd();
        while !self.quit {
            let timeout = if self.drag.is_some() || self.snip_once {
                15
            } else {
                -1
            };
            let mut fds = [
                libc::pollfd {
                    fd: xfd,
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: wfd,
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            let rc = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout) };
            if rc < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err.into());
            }
            if fds[1].revents != 0 {
                let mut buf = [0u8; 32];
                let _ = wake_read.read(&mut buf);
                while let Ok(command) = rx.try_recv() {
                    match command {
                        CommandMsg::Quit => return Ok(()),
                        CommandMsg::ArmSnip => {
                            self.armed = true;
                            notify("GrokSnip", "Drag a box with the left button. Esc cancels.");
                        }
                        CommandMsg::PortalSnip => {
                            if let Err(err) = super::portal::snip() {
                                notify("GrokSnip", &err.to_string());
                            }
                        }
                    }
                }
            }
            while let Some(event) = self.conn.poll_for_event()? {
                self.handle_event(event)?;
            }
            if self.drag.is_some() && self.keys.escape != 0 && self.key_down(self.keys.escape) {
                if let Some(drag) = self.drag.as_mut() {
                    drag.cancel();
                }
                self.destroy_overlay()?;
            } else if self.snip_once
                && self.drag.is_none()
                && self.keys.escape != 0
                && self.key_down(self.keys.escape)
            {
                return Ok(());
            }
        }
        Ok(())
    }

    fn handle_event(&mut self, event: Event) -> Result<()> {
        match event {
            Event::ButtonPress(event) => self.on_button_press(event)?,
            Event::ButtonRelease(event) => self.on_button_release(event)?,
            Event::MotionNotify(event) => self.on_motion(event)?,
            Event::KeyPress(event) => self.on_key_press(event)?,
            Event::KeyRelease(event) => self.on_key_release(event),
            _ => {}
        }
        Ok(())
    }

    fn on_button_press(&mut self, event: ButtonPressEvent) -> Result<()> {
        let Some(button) = mouse_button(event.detail) else {
            self.allow(Allow::REPLAY_POINTER)?;
            return Ok(());
        };
        let from_mouse = self.mouse_button == Some(button);
        let from_modifier = self.modifier_matches(button);
        let from_arm = self.armed && button == MouseButton::Left;
        if !from_mouse && !from_modifier && !from_arm {
            self.allow(Allow::REPLAY_POINTER)?;
            return Ok(());
        }
        // Swallow the press. A short click is synthesised again on release.
        self.allow(Allow::ASYNC_POINTER)?;
        let origin = Point {
            x: i32::from(event.root_x),
            y: i32::from(event.root_y),
        };
        let mouse_mode = from_mouse && !from_modifier && !from_arm;
        let drag = DragSession::begin(origin, mouse_mode, button);
        if drag.shows_overlay() {
            let rect = drag.rect();
            self.sync_overlay(rect)?;
        }
        self.drag = Some(drag);
        self.armed = false;
        Ok(())
    }

    fn modifier_matches(&self, button: MouseButton) -> bool {
        let Some((modifier, trigger)) = &self.modifier_drag else {
            return false;
        };
        if *trigger != button {
            return false;
        }
        match modifier {
            Modifier::CapsLock => self.caps_down,
            Modifier::Shift => self.keys.shift != 0 && self.key_down(self.keys.shift),
            Modifier::Ctrl => self.keys.control != 0 && self.key_down(self.keys.control),
            Modifier::Alt | Modifier::Super => false,
        }
    }

    fn on_motion(&mut self, event: MotionNotifyEvent) -> Result<()> {
        let point = Point {
            x: i32::from(event.root_x),
            y: i32::from(event.root_y),
        };
        let threshold = self.cfg.drag_threshold_px;
        let update = {
            let Some(drag) = self.drag.as_mut() else {
                return Ok(());
            };
            if drag.cancelled {
                return Ok(());
            }
            let was_visible = drag.shows_overlay();
            drag.pointer_moved(point, threshold);
            drag.shows_overlay().then(|| (was_visible, drag.rect()))
        };
        if let Some((was_visible, rect)) = update {
            if was_visible {
                self.move_overlay(rect)?;
            } else {
                self.sync_overlay(rect)?;
            }
        }
        Ok(())
    }

    fn on_button_release(&mut self, event: ButtonReleaseEvent) -> Result<()> {
        let Some(button) = mouse_button(event.detail) else {
            return Ok(());
        };
        let Some(drag) = self.drag.take() else {
            return Ok(());
        };
        if drag.button != button {
            self.drag = Some(drag);
            return Ok(());
        }
        self.destroy_overlay()?;
        match drag.finish(self.cfg.min_snip_px) {
            DragFinish::PassThroughClick => self.replay_click(button)?,
            DragFinish::Cancelled => {
                self.log("cancelled");
                if self.snip_once {
                    self.quit = true;
                }
            }
            DragFinish::TooSmall => {
                self.log("box was too small");
                if self.snip_once {
                    self.quit = true;
                }
            }
            DragFinish::Snip(rect) => {
                self.deliver(rect)?;
                if self.snip_once {
                    self.quit = true;
                }
            }
        }
        Ok(())
    }

    fn on_key_press(&mut self, event: KeyPressEvent) -> Result<()> {
        if event.detail == self.keys.caps {
            let shift = u16::from(event.state) & u16::from(ModMask::SHIFT) != 0;
            if shift {
                if let Err(err) = self.toggle_caps_lock() {
                    self.log(format!("could not toggle Caps Lock: {err}"));
                }
            } else {
                self.caps_down = true;
            }
            return Ok(());
        }
        if self.keys.chord.map(|(_, code)| code) == Some(event.detail) {
            self.armed = true;
            notify("GrokSnip", "Drag a box with the left button. Esc cancels.");
        }
        Ok(())
    }

    fn on_key_release(&mut self, event: KeyReleaseEvent) {
        if event.detail == self.keys.caps {
            self.caps_down = false;
        }
    }

    fn allow(&self, mode: Allow) -> Result<()> {
        self.conn.allow_events(mode, x11rb::CURRENT_TIME)?.check()?;
        self.conn.flush()?;
        Ok(())
    }

    fn replay_click(&mut self, button: MouseButton) -> Result<()> {
        // Drop the grab so the synthetic click is delivered to the window
        // under the pointer, then grab again.
        self.conn
            .ungrab_button(button_index(button), self.root, ModMask::ANY)?
            .check()?;
        if button == MouseButton::Left {
            self.conn
                .ungrab_button(ButtonIndex::M1, self.root, ModMask::ANY)?
                .check()?;
        }
        self.conn.flush()?;
        self.fake_button(button, true)?;
        self.fake_button(button, false)?;
        self.conn.flush()?;
        thread::sleep(Duration::from_millis(20));
        self.install_grabs()?;
        Ok(())
    }

    fn fake_button(&self, button: MouseButton, down: bool) -> Result<()> {
        let kind = if down {
            BUTTON_PRESS_EVENT
        } else {
            BUTTON_RELEASE_EVENT
        };
        xtest::fake_input(
            &self.conn,
            kind,
            button as u8,
            x11rb::CURRENT_TIME,
            x11rb::NONE,
            0,
            0,
            0,
        )?
        .check()?;
        Ok(())
    }

    fn fake_key(&self, keycode: u8, down: bool) -> Result<()> {
        if keycode == 0 {
            anyhow::bail!("missing keycode");
        }
        let kind = if down {
            KEY_PRESS_EVENT
        } else {
            KEY_RELEASE_EVENT
        };
        xtest::fake_input(
            &self.conn,
            kind,
            keycode,
            x11rb::CURRENT_TIME,
            x11rb::NONE,
            0,
            0,
            0,
        )?
        .check()?;
        Ok(())
    }

    fn toggle_caps_lock(&self) -> Result<()> {
        let _ = xkb::use_extension(&self.conn, 1, 0)?.reply()?;
        let state = xkb::get_state(&self.conn, 256)?.reply()?;
        let locked = u16::from(state.locked_mods);
        let bit = u16::from(ModMask::LOCK);
        let new_value = if locked & bit == 0 { bit } else { 0 };
        xkb::latch_lock_state(
            &self.conn,
            256,
            ModMask::LOCK,
            ModMask::from(new_value),
            false,
            xkb::Group::M1,
            ModMask::from(0u16),
            false,
            0,
        )?
        .check()?;
        Ok(())
    }

    fn key_down(&self, keycode: u8) -> bool {
        let Ok(cookie) = self.conn.query_keymap() else {
            return false;
        };
        let Ok(map) = cookie.reply() else {
            return false;
        };
        let index = keycode as usize;
        map.keys
            .get(index / 8)
            .map(|byte| byte & (1 << (index % 8)) != 0)
            .unwrap_or(false)
    }

    fn deliver(&mut self, rect: Rect) -> Result<()> {
        self.log(format!(
            "snip {}x{} at {},{}",
            rect.width, rect.height, rect.x, rect.y
        ));
        thread::sleep(Duration::from_millis(80));
        let rgba = match self.capture(rect) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.log(format!("capture failed: {err}"));
                notify("GrokSnip", messages::capture_failed());
                return Ok(());
            }
        };
        if let Err(err) = clipboard::copy_rgba(rect.width as usize, rect.height as usize, rgba) {
            self.log(format!("clipboard failed: {err}"));
            notify("GrokSnip", messages::capture_failed());
            return Ok(());
        }
        let Some(window) = self.find_target() else {
            notify("GrokSnip", messages::grok_not_found());
            return Ok(());
        };
        if !self.activate(window) {
            notify("GrokSnip", messages::activate_failed());
            return Ok(());
        }
        thread::sleep(Duration::from_millis(300));
        if let Some(point) = self.chat_point(window) {
            self.click_and_paste(point)?;
        } else {
            self.paste_keys()?;
        }
        Ok(())
    }

    fn capture(&self, rect: Rect) -> Result<Vec<u8>> {
        let reply = self
            .conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                self.root,
                i16_sat(rect.x),
                i16_sat(rect.y),
                u16_sat(rect.width),
                u16_sat(rect.height),
                u32::MAX,
            )?
            .reply()
            .context("reading the screen")?;
        let pixels = (rect.width as usize).saturating_mul(rect.height as usize);
        let bpp = if pixels == 0 {
            4
        } else {
            (reply.data.len() / pixels).max(1)
        };
        Ok(pixmap_to_rgba(
            &reply.data,
            rect.width as usize,
            rect.height as usize,
            bpp,
            self.red_mask,
            self.green_mask,
            self.blue_mask,
            self.lsb_first,
        ))
    }

    fn find_target(&mut self) -> Option<Window> {
        let max_tabs = self.cfg.tab_search_max as usize;
        let found = find_grok_tab(self, &SearchConfig { max_tabs });
        if found.is_some() {
            return found;
        }
        self.client_list()
            .into_iter()
            .rev()
            .find(|window| self.is_grok_bot(*window))
    }

    fn chat_point(&self, window: Window) -> Option<Point> {
        let geom = self.conn.get_geometry(window).ok()?.reply().ok()?;
        let translated = self
            .conn
            .translate_coordinates(window, self.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        Some(chat_click_point(
            i32::from(translated.dst_x),
            i32::from(translated.dst_y),
            i32::from(geom.width),
            i32::from(geom.height),
            self.cfg.chat_click_margin_px,
        ))
    }

    fn click_and_paste(&self, point: Point) -> Result<()> {
        let saved = self.conn.query_pointer(self.root)?.reply()?;
        self.conn.warp_pointer(
            x11rb::NONE,
            self.root,
            0,
            0,
            0,
            0,
            i16_sat(point.x),
            i16_sat(point.y),
        )?;
        self.conn.flush()?;
        thread::sleep(Duration::from_millis(30));
        self.fake_button(MouseButton::Left, true)?;
        self.fake_button(MouseButton::Left, false)?;
        self.conn.flush()?;
        thread::sleep(Duration::from_millis(150));
        self.conn.warp_pointer(
            x11rb::NONE,
            self.root,
            0,
            0,
            0,
            0,
            saved.root_x,
            saved.root_y,
        )?;
        self.conn.flush()?;
        self.paste_keys()?;
        Ok(())
    }

    fn paste_keys(&self) -> Result<()> {
        self.fake_key(self.keys.control, true)?;
        self.fake_key(self.keys.letter_v, true)?;
        self.fake_key(self.keys.letter_v, false)?;
        self.fake_key(self.keys.control, false)?;
        self.conn.flush()?;
        Ok(())
    }

    fn sync_overlay(&mut self, rect: Rect) -> Result<()> {
        if self.overlay.is_none() {
            self.create_overlay(rect)?;
        } else {
            self.move_overlay(rect)?;
        }
        Ok(())
    }

    fn create_overlay(&mut self, rect: Rect) -> Result<()> {
        let window = self.conn.generate_id()?;
        let pixel = color_pixel(
            0x33,
            0x99,
            0xff,
            self.red_mask,
            self.green_mask,
            self.blue_mask,
        );
        self.conn.create_window(
            self.depth,
            window,
            self.root,
            i16_sat(rect.x),
            i16_sat(rect.y),
            u16_sat(rect.width),
            u16_sat(rect.height),
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new()
                .background_pixel(pixel)
                .override_redirect(1u32),
        )?;
        let opacity = ((u64::from(u32::MAX) * 90) / 255) as u32;
        self.conn.change_property32(
            PropMode::REPLACE,
            window,
            self.atoms.opacity,
            XA_CARDINAL,
            &[opacity],
        )?;
        self.conn.map_window(window)?;
        self.conn.flush()?;
        self.overlay = Some(window);
        Ok(())
    }

    fn move_overlay(&self, rect: Rect) -> Result<()> {
        let Some(window) = self.overlay else {
            return Ok(());
        };
        self.conn.configure_window(
            window,
            &ConfigureWindowAux::new()
                .x(rect.x)
                .y(rect.y)
                .width(u16_sat(rect.width) as u32)
                .height(u16_sat(rect.height) as u32),
        )?;
        self.conn.flush()?;
        Ok(())
    }

    fn destroy_overlay(&mut self) -> Result<()> {
        if let Some(window) = self.overlay.take() {
            let _ = self.conn.destroy_window(window)?.check();
            self.conn.flush()?;
        }
        Ok(())
    }

    fn client_list(&self) -> Vec<Window> {
        let Ok(cookie) =
            self.conn
                .get_property(false, self.root, self.atoms.client_list, XA_WINDOW, 0, 4096)
        else {
            return Vec::new();
        };
        let Ok(reply) = cookie.reply() else {
            return Vec::new();
        };
        reply
            .value32()
            .map(|values| values.collect())
            .unwrap_or_default()
    }

    fn raw_title_of(&self, window: Window) -> String {
        let modern = self.text_property(window, self.atoms.net_wm_name);
        if !modern.is_empty() {
            return modern;
        }
        self.text_property(window, XA_WM_NAME)
    }

    fn text_property(&self, window: Window, property: Atom) -> String {
        let bytes = self.property_bytes(window, property);
        let end = bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    }

    fn property_bytes(&self, window: Window, property: Atom) -> Vec<u8> {
        let Ok(cookie) = self
            .conn
            .get_property(false, window, property, x11rb::NONE, 0, 2048)
        else {
            return Vec::new();
        };
        cookie.reply().map(|reply| reply.value).unwrap_or_default()
    }

    fn wm_class(&self, window: Window) -> String {
        String::from_utf8_lossy(&self.property_bytes(window, XA_WM_CLASS)).replace('\0', " ")
    }

    fn process_name(&self, window: Window) -> String {
        let Some(pid) = self.cardinal(window, self.atoms.pid) else {
            return String::new();
        };
        std::fs::read_link(format!("/proc/{pid}/exe"))
            .ok()
            .and_then(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .or_else(|| {
                std::fs::read_to_string(format!("/proc/{pid}/comm"))
                    .ok()
                    .map(|text| text.trim().to_string())
            })
            .unwrap_or_default()
    }

    fn cardinal(&self, window: Window, property: Atom) -> Option<u32> {
        let reply = self
            .conn
            .get_property(false, window, property, XA_CARDINAL, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let mut values = reply.value32()?;
        values.next()
    }

    fn is_browser(&self, window: Window) -> bool {
        is_browser_name(&self.process_name(window), &self.wm_class(window))
    }

    fn is_grok_bot(&self, window: Window) -> bool {
        let exe = self.process_name(window);
        let class = self.wm_class(window);
        if is_browser_name(&exe, &class) {
            return false;
        }
        let title = self.raw_title_of(window);
        let blob = format!(
            "{} {}",
            exe.to_ascii_lowercase(),
            class.to_ascii_lowercase()
        );
        blob.contains("grok")
            || title == "Grok"
            || title == "Grok Bot"
            || title.starts_with("Grok Bot ")
    }

    fn is_hidden(&self, window: Window) -> bool {
        let Ok(cookie) = self
            .conn
            .get_property(false, window, self.atoms.state, 4u32, 0, 32)
        else {
            return false;
        };
        let Ok(reply) = cookie.reply() else {
            return false;
        };
        reply
            .value32()
            .map(|values| {
                values
                    .into_iter()
                    .any(|atom| atom == self.atoms.state_hidden)
            })
            .unwrap_or(false)
    }

    fn active_window(&self) -> Option<Window> {
        self.cardinal(self.root, self.atoms.active)
    }
}

impl BrowserHost for App {
    type Id = Window;

    fn browser_windows(&self) -> Vec<Window> {
        self.client_list()
            .into_iter()
            .rev()
            .filter(|window| self.is_browser(*window))
            .collect()
    }

    fn raw_title(&self, id: Window) -> String {
        self.raw_title_of(id)
    }

    fn can_search_tabs(&self, id: Window) -> bool {
        !self.raw_title_of(id).is_empty()
    }

    fn is_minimized(&self, id: Window) -> bool {
        self.is_hidden(id)
    }

    fn restore(&mut self, id: Window) {
        let _ = self.conn.map_window(id);
        let event = ClientMessageEvent::new(
            32,
            id,
            self.atoms.state,
            [0u32, self.atoms.state_hidden, 0, 1, 0],
        );
        let _ = self
            .conn
            .send_event(false, self.root, substructure_mask(), event);
        let _ = self.conn.flush();
    }

    fn activate(&mut self, id: Window) -> bool {
        let event = ClientMessageEvent::new(32, id, self.atoms.active, [1u32, 0, 0, 0, 0]);
        if self
            .conn
            .send_event(false, self.root, substructure_mask(), event)
            .is_err()
        {
            return false;
        }
        let _ = self
            .conn
            .set_input_focus(InputFocus::POINTER_ROOT, id, x11rb::CURRENT_TIME);
        let _ = self.conn.flush();
        for _ in 0..40 {
            if self.active_window() == Some(id) {
                return true;
            }
            thread::sleep(Duration::from_millis(50));
        }
        self.active_window() == Some(id)
    }

    fn send_ctrl_tab(&mut self, id: Window) -> bool {
        if self.active_window() != Some(id) && !self.activate(id) {
            return false;
        }
        if self.fake_key(self.keys.control, true).is_err() {
            return false;
        }
        let pressed = self.fake_key(self.keys.tab, true).is_ok();
        let _ = self.fake_key(self.keys.tab, false);
        let _ = self.fake_key(self.keys.control, false);
        let _ = self.conn.flush();
        if !pressed {
            return false;
        }
        thread::sleep(Duration::from_millis(self.cfg.tab_search_wait_ms));
        true
    }
}

fn intern_atoms(conn: &RustConnection) -> Result<Atoms> {
    fn one(conn: &RustConnection, name: &str) -> Result<Atom> {
        Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
    }
    Ok(Atoms {
        client_list: one(conn, "_NET_CLIENT_LIST_STACKING")?,
        net_wm_name: one(conn, "_NET_WM_NAME")?,
        pid: one(conn, "_NET_WM_PID")?,
        state: one(conn, "_NET_WM_STATE")?,
        state_hidden: one(conn, "_NET_WM_STATE_HIDDEN")?,
        active: one(conn, "_NET_ACTIVE_WINDOW")?,
        opacity: one(conn, "_NET_WM_WINDOW_OPACITY")?,
    })
}

fn resolve_keys(conn: &RustConnection, cfg: &Config) -> Result<Keys> {
    let setup = conn.setup();
    let min = setup.min_keycode;
    let count = setup.max_keycode.wrapping_sub(min).wrapping_add(1);
    let reply = conn.get_keyboard_mapping(min, count)?.reply()?;
    let per = reply.keysyms_per_keycode as usize;
    let find = |keysym: u32| -> u8 {
        if per == 0 {
            return 0;
        }
        reply
            .keysyms
            .chunks(per)
            .position(|chunk| chunk.contains(&keysym))
            .map(|index| min.wrapping_add(index as u8))
            .unwrap_or(0)
    };
    let chord = match cfg.chord() {
        Some(Hotkey::Chord { modifiers, key }) => {
            let mask = modifiers
                .iter()
                .fold(0u16, |mask, modifier| mask | modifier_bit(modifier));
            let keysym = keysym_for(&key).unwrap_or(0);
            Some((mask, find(keysym)))
        }
        _ => None,
    };
    Ok(Keys {
        escape: find(0xff1b),
        tab: find(0xff09),
        control: find(0xffe3),
        shift: find(0xffe1),
        caps: find(0xffe5),
        letter_v: find(0x0076),
        chord,
    })
}

fn keysym_for(key: &str) -> Option<u32> {
    match key {
        "tab" => Some(0xff09),
        "space" => Some(0x0020),
        "esc" | "escape" => Some(0xff1b),
        "f1" => Some(0xffbe),
        "f2" => Some(0xffbf),
        "f3" => Some(0xffc0),
        "f4" => Some(0xffc1),
        other => {
            let mut chars = other.chars();
            let ch = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            if ch.is_ascii() {
                Some(u32::from(ch as u8))
            } else {
                None
            }
        }
    }
}

fn modifier_bit(modifier: &Modifier) -> u16 {
    match modifier {
        Modifier::Shift => u16::from(ModMask::SHIFT),
        Modifier::CapsLock => u16::from(ModMask::LOCK),
        Modifier::Ctrl => u16::from(ModMask::CONTROL),
        Modifier::Alt => u16::from(ModMask::M1),
        Modifier::Super => u16::from(ModMask::M4),
    }
}

fn is_browser_name(exe: &str, class: &str) -> bool {
    let exe = exe.to_ascii_lowercase();
    let class = class.to_ascii_lowercase();
    let chrome =
        (exe == "chrome" || exe.starts_with("google-chrome") || class.contains("google-chrome"))
            && !exe.contains("chromium")
            && !class.contains("chromium");
    let brave = exe.contains("brave") || class.contains("brave");
    let edge = exe.contains("msedge")
        || exe.contains("microsoft-edge")
        || class.contains("microsoft-edge");
    chrome || brave || edge
}

fn visual_masks(screen: &Screen) -> (u32, u32, u32) {
    for depth in &screen.allowed_depths {
        for visual in &depth.visuals {
            if visual.visual_id == screen.root_visual {
                return (visual.red_mask, visual.green_mask, visual.blue_mask);
            }
        }
    }
    (0x00ff_0000, 0x0000_ff00, 0x0000_00ff)
}

fn color_pixel(r: u8, g: u8, b: u8, red: u32, green: u32, blue: u32) -> u32 {
    fn channel(component: u8, mask: u32) -> u32 {
        if mask == 0 {
            return 0;
        }
        let bits = mask.count_ones();
        let max = (1u32 << bits) - 1;
        let value = (u32::from(component) * max) / 255;
        value << mask.trailing_zeros()
    }
    channel(r, red) | channel(g, green) | channel(b, blue)
}

const XA_CARDINAL: u32 = 6;
const XA_WINDOW: u32 = 33;
const XA_WM_NAME: u32 = 39;
const XA_WM_CLASS: u32 = 67;

fn pointer_mask() -> EventMask {
    EventMask::from(
        u32::from(EventMask::BUTTON_PRESS)
            | u32::from(EventMask::BUTTON_RELEASE)
            | u32::from(EventMask::POINTER_MOTION),
    )
}

fn substructure_mask() -> EventMask {
    EventMask::from(
        u32::from(EventMask::SUBSTRUCTURE_REDIRECT) | u32::from(EventMask::SUBSTRUCTURE_NOTIFY),
    )
}

fn button_index(button: MouseButton) -> ButtonIndex {
    match button {
        MouseButton::Left => ButtonIndex::M1,
        MouseButton::Middle => ButtonIndex::M2,
        MouseButton::Right => ButtonIndex::M3,
    }
}

fn mouse_button(detail: u8) -> Option<MouseButton> {
    match detail {
        1 => Some(MouseButton::Left),
        2 => Some(MouseButton::Middle),
        3 => Some(MouseButton::Right),
        _ => None,
    }
}

fn i16_sat(value: i32) -> i16 {
    value.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

fn u16_sat(value: i32) -> u16 {
    value.clamp(1, i32::from(u16::MAX)) as u16
}
