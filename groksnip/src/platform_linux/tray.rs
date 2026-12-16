//! StatusNotifierItem tray. Desktops without a watcher still run the app.

use std::sync::mpsc::Sender;

use super::{CommandMsg, Wake};

pub struct TrayIcon {
    tx: Sender<CommandMsg>,
    wake: Option<Wake>,
    /// Wayland menu items open the portal. X11 arms a left-button drag.
    portal: bool,
}

pub fn install(
    tx: Sender<CommandMsg>,
    wake: Option<Wake>,
    portal: bool,
) -> Option<ksni::blocking::Handle<TrayIcon>> {
    let icon = TrayIcon { tx, wake, portal };
    match icon.spawn() {
        Ok(handle) => Some(handle),
        Err(err) => {
            eprintln!("groksnip: no tray icon ({err}). The app is still running.");
            None
        }
    }
}

impl ksni::Tray for TrayIcon {
    fn id(&self) -> String {
        "groksnip".into()
    }

    fn title(&self) -> String {
        "GrokSnip".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![blue_icon()]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            icon_name: String::new(),
            icon_pixmap: Vec::new(),
            title: "GrokSnip".into(),
            description: crate::messages::tooltip().into(),
        }
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: "Snip".into(),
                activate: Box::new(|this: &mut Self| {
                    this.send(if this.portal {
                        CommandMsg::PortalSnip
                    } else {
                        CommandMsg::ArmSnip
                    })
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|this: &mut Self| this.send(CommandMsg::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

impl TrayIcon {
    fn send(&self, command: CommandMsg) {
        let _ = self.tx.send(command);
        if let Some(wake) = &self.wake {
            wake.poke();
        }
    }
}

fn blue_icon() -> ksni::Icon {
    let size = 22i32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let border = x < 2 || y < 2 || x >= size - 2 || y >= size - 2;
            let (r, g, b) = if border {
                (255, 255, 255)
            } else {
                (0x33, 0x99, 0xff)
            };
            // StatusNotifier pixmaps are ARGB.
            data.extend_from_slice(&[255, r, g, b]);
        }
    }
    ksni::Icon {
        width: size,
        height: size,
        data,
    }
}

use ksni::blocking::TrayMethods;
