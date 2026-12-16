//! Optional middle-button watch via `/dev/input`.
//!
//! This does not swallow the click: on Wayland a middle-drag can still paste
//! the primary selection. Only devices that look like mice are opened. Being
//! in the `input` group can also grant access to other devices; that is the
//! tradeoff documented in the config file.

use std::sync::mpsc::Sender;
use std::thread;

use evdev::{Device, EventSummary, EventType, KeyCode, RelativeAxisCode};

use super::CommandMsg;

pub fn start(tx: Sender<CommandMsg>) -> usize {
    let mut started = 0;
    for (_path, device) in evdev::enumerate() {
        if !is_mouse(&device) {
            continue;
        }
        started += 1;
        let tx = tx.clone();
        thread::spawn(move || watch(device, tx));
    }
    started
}

fn is_mouse(device: &Device) -> bool {
    let events = device.supported_events();
    if !events.contains(EventType::KEY) || !events.contains(EventType::RELATIVE) {
        return false;
    }
    let Some(keys) = device.supported_keys() else {
        return false;
    };
    // Skip anything that can report a letter. That keeps keyboards closed.
    keys.contains(KeyCode::BTN_MIDDLE) && !keys.contains(KeyCode::KEY_A)
}

fn watch(mut device: Device, tx: Sender<CommandMsg>) {
    let mut down = false;
    let mut travel = 0i32;
    loop {
        let events = match device.fetch_events() {
            Ok(events) => events,
            Err(_) => break,
        };
        for event in events {
            match event.destructure() {
                EventSummary::Key(_, KeyCode::BTN_MIDDLE, 1) => {
                    down = true;
                    travel = 0;
                }
                EventSummary::Key(_, KeyCode::BTN_MIDDLE, 0) if down => {
                    down = false;
                    if travel >= 8 {
                        if tx.send(CommandMsg::PortalSnip).is_err() {
                            return;
                        }
                    }
                    travel = 0;
                }
                EventSummary::RelativeAxis(_, RelativeAxisCode::REL_X, value)
                | EventSummary::RelativeAxis(_, RelativeAxisCode::REL_Y, value)
                    if down =>
                {
                    travel = travel.saturating_add(value.abs());
                }
                _ => {}
            }
        }
    }
}
