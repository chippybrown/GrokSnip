//! Find the browser window whose tab is Grok.
//!
//! Pass 1 checks the tab each window is already showing (no keystrokes),
//! topmost window first. Pass 2 activates each window and sends Ctrl+Tab until
//! the Grok tab appears, the window is back on its starting title, or
//! `max_tabs` tabs have been tried. A window that does not have the tab is
//! sent back to its starting title, unless the cap was hit or it was already
//! home. This is the AutoHotkey `FindGrokTab` loop.

use crate::title::is_grok_title;

pub struct SearchConfig {
    pub max_tabs: usize,
}

pub trait BrowserHost {
    type Id: Copy;

    /// Visible browser windows, topmost first.
    fn browser_windows(&self) -> Vec<Self::Id>;

    fn raw_title(&self, id: Self::Id) -> String;

    /// Visible, still open, and the title is not empty.
    fn can_search_tabs(&self, id: Self::Id) -> bool;

    fn is_minimized(&self, id: Self::Id) -> bool;

    fn restore(&mut self, id: Self::Id);

    /// Bring the window forward. False if it did not become active in time.
    fn activate(&mut self, id: Self::Id) -> bool;

    /// Send Ctrl+Tab. False if the window lost focus and could not be restored.
    fn send_ctrl_tab(&mut self, id: Self::Id) -> bool;
}

pub fn find_grok_tab<H: BrowserHost>(host: &mut H, cfg: &SearchConfig) -> Option<H::Id> {
    let wins = host.browser_windows();
    for id in &wins {
        if is_grok_title(&host.raw_title(*id)) {
            return Some(*id);
        }
    }
    for id in wins {
        if !host.can_search_tabs(id) {
            continue;
        }
        if host.is_minimized(id) {
            host.restore(id);
        }
        if !host.activate(id) {
            continue;
        }
        let start_title = host.raw_title(id);
        let mut found = false;
        let mut back_home = false;
        let mut steps = 0usize;
        for i in 1..=cfg.max_tabs.max(1) {
            steps = i;
            if !host.send_ctrl_tab(id) {
                break;
            }
            let title = host.raw_title(id);
            if is_grok_title(&title) {
                found = true;
                break;
            }
            if title == start_title {
                back_home = true;
                break;
            }
        }
        if found {
            return Some(id);
        }
        let capped = steps >= cfg.max_tabs && !back_home;
        if !back_home && !capped {
            for _ in 0..cfg.max_tabs {
                if host.raw_title(id) == start_title || !host.send_ctrl_tab(id) {
                    break;
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct Win {
        id: u32,
        tabs: Vec<String>,
        index: usize,
        visible: bool,
        minimized: bool,
        activate_ok: bool,
        send_ok: bool,
    }

    struct Host {
        wins: Vec<Win>,
        sends: Vec<(u32, usize)>,
        restores: Vec<u32>,
        activates: Vec<u32>,
    }

    impl Host {
        fn new(wins: Vec<Win>) -> Self {
            Self {
                wins,
                sends: Vec::new(),
                restores: Vec::new(),
                activates: Vec::new(),
            }
        }

        fn win(&self, id: u32) -> &Win {
            self.wins.iter().find(|w| w.id == id).unwrap()
        }

        fn win_mut(&mut self, id: u32) -> &mut Win {
            self.wins.iter_mut().find(|w| w.id == id).unwrap()
        }
    }

    impl BrowserHost for Host {
        type Id = u32;

        fn browser_windows(&self) -> Vec<u32> {
            self.wins
                .iter()
                .filter(|w| w.visible)
                .map(|w| w.id)
                .collect()
        }

        fn raw_title(&self, id: u32) -> String {
            let w = self.win(id);
            w.tabs.get(w.index).cloned().unwrap_or_default()
        }

        fn can_search_tabs(&self, id: u32) -> bool {
            let w = self.win(id);
            w.visible && !self.raw_title(id).is_empty()
        }

        fn is_minimized(&self, id: u32) -> bool {
            self.win(id).minimized
        }

        fn restore(&mut self, id: u32) {
            self.restores.push(id);
            self.win_mut(id).minimized = false;
        }

        fn activate(&mut self, id: u32) -> bool {
            self.activates.push(id);
            self.win(id).activate_ok
        }

        fn send_ctrl_tab(&mut self, id: u32) -> bool {
            let ok = self.win(id).send_ok;
            if ok {
                let w = self.win_mut(id);
                if !w.tabs.is_empty() {
                    w.index = (w.index + 1) % w.tabs.len();
                }
            }
            let count = self.sends.iter().filter(|(i, _)| *i == id).count() + 1;
            self.sends.push((id, count));
            ok
        }
    }

    fn chrome(title: &str) -> String {
        format!("{title} - Google Chrome")
    }

    fn cfg(max: usize) -> SearchConfig {
        SearchConfig { max_tabs: max }
    }

    #[test]
    fn pass_one_returns_the_topmost_window_already_on_grok() {
        let mut host = Host::new(vec![
            Win {
                id: 1,
                tabs: vec![chrome("Grok")],
                index: 0,
                visible: true,
                minimized: false,
                activate_ok: true,
                send_ok: true,
            },
            Win {
                id: 2,
                tabs: vec![chrome("Grok")],
                index: 0,
                visible: true,
                minimized: false,
                activate_ok: true,
                send_ok: true,
            },
        ]);
        assert_eq!(find_grok_tab(&mut host, &cfg(40)), Some(1));
        assert!(host.sends.is_empty());
        assert!(host.activates.is_empty());
    }

    #[test]
    fn pass_two_cycles_and_restores_the_window_that_lacks_grok() {
        let mut host = Host::new(vec![
            Win {
                id: 1,
                tabs: vec![chrome("Inbox"), chrome("News")],
                index: 0,
                visible: true,
                minimized: false,
                activate_ok: true,
                send_ok: true,
            },
            Win {
                id: 2,
                tabs: vec![chrome("Inbox"), chrome("Grok")],
                index: 0,
                visible: true,
                minimized: true,
                activate_ok: true,
                send_ok: true,
            },
        ]);
        assert_eq!(find_grok_tab(&mut host, &cfg(40)), Some(2));
        assert_eq!(host.restores, vec![2]);
        // Window 1 has two tabs: Ctrl+Tab twice lands back on the start title.
        assert_eq!(host.win(1).index, 0);
        assert_eq!(host.sends.iter().filter(|(id, _)| *id == 1).count(), 2);
        // Window 2 finds Grok on the first Ctrl+Tab.
        assert_eq!(host.win(2).index, 1);
        assert_eq!(host.sends.iter().filter(|(id, _)| *id == 2).count(), 1);
    }

    #[test]
    fn single_tab_without_grok_stops_when_the_title_returns() {
        let mut host = Host::new(vec![Win {
            id: 1,
            tabs: vec![chrome("Inbox")],
            index: 0,
            visible: true,
            minimized: false,
            activate_ok: true,
            send_ok: true,
        }]);
        assert_eq!(find_grok_tab(&mut host, &cfg(40)), None);
        assert_eq!(host.sends.len(), 1);
        assert_eq!(host.win(1).index, 0);
    }

    #[test]
    fn cap_stops_the_search_and_does_not_walk_back() {
        let tabs: Vec<String> = (0..50).map(|i| chrome(&format!("Tab {i}"))).collect();
        let mut host = Host::new(vec![Win {
            id: 1,
            tabs,
            index: 0,
            visible: true,
            minimized: false,
            activate_ok: true,
            send_ok: true,
        }]);
        assert_eq!(find_grok_tab(&mut host, &cfg(40)), None);
        assert_eq!(host.sends.len(), 40);
        assert_eq!(host.win(1).index, 40);
    }

    #[test]
    fn empty_title_is_skipped_and_activate_failure_moves_on() {
        let mut host = Host::new(vec![
            Win {
                id: 1,
                tabs: vec![String::new()],
                index: 0,
                visible: true,
                minimized: false,
                activate_ok: true,
                send_ok: true,
            },
            Win {
                id: 2,
                tabs: vec![chrome("Other"), chrome("Grok")],
                index: 0,
                visible: true,
                minimized: false,
                activate_ok: false,
                send_ok: true,
            },
            Win {
                id: 3,
                tabs: vec![chrome("Grok")],
                index: 0,
                visible: false,
                minimized: false,
                activate_ok: true,
                send_ok: true,
            },
            Win {
                id: 4,
                tabs: vec![chrome("Elsewhere"), chrome("Hi - Grok")],
                index: 0,
                visible: true,
                minimized: false,
                activate_ok: true,
                send_ok: true,
            },
        ]);
        assert_eq!(find_grok_tab(&mut host, &cfg(40)), Some(4));
        assert!(!host.activates.contains(&1));
        assert!(host.activates.contains(&2));
        assert!(!host.sends.iter().any(|(id, _)| *id == 2));
        assert_eq!(host.win(4).index, 1);
    }

    #[test]
    fn send_failure_tries_to_return_home_then_stops() {
        let mut host = Host::new(vec![Win {
            id: 1,
            tabs: vec![chrome("Inbox"), chrome("News"), chrome("Other")],
            index: 0,
            visible: true,
            minimized: false,
            activate_ok: true,
            send_ok: false,
        }]);
        assert_eq!(find_grok_tab(&mut host, &cfg(40)), None);
        // The failed keystroke did not change the title, so the walk-home loop
        // sees the start title and does not send again.
        assert_eq!(host.sends.len(), 1);
        assert_eq!(host.win(1).index, 0);
    }

    #[test]
    fn edge_profile_title_matches_on_pass_one() {
        let mut host = Host::new(vec![Win {
            id: 7,
            tabs: vec!["Grok - Personal - Microsoft Edge".to_string()],
            index: 0,
            visible: true,
            minimized: false,
            activate_ok: true,
            send_ok: true,
        }]);
        assert_eq!(find_grok_tab(&mut host, &cfg(40)), Some(7));
        assert!(host.sends.is_empty());
    }
}
