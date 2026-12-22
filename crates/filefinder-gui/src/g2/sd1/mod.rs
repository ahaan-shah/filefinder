//! Sending over LocalSend and Taildrop: which devices each offers, the sends in flight, and the share browser.
pub mod ipc;
pub(crate) mod join;
#[cfg(test)]
mod join_tests;
mod picker;
pub(crate) mod reader;
pub mod seams;
#[cfg(test)]
mod tests;
pub mod view;
#[cfg(test)]
mod view_split_tests;
#[cfg(test)]
mod view_tests;

use crate::list::{Palette, Typeface};
use filefinder::ui_logic_mn1::{
    build::{Peer, SendTo},
    entry::Text,
};
use filefinder::ui_logic_sd1::providers::{self, Facts, Provider, Role};
use filefinder::ui_logic_sd1::{share, Send};
use seams::ProviderState;
use std::{cell::RefCell, rc::Rc};

/// What one way of sending knows of its devices: asked for when its row opens, kept warm, never read on its own.
#[derive(Default)]
struct Look {
    asking: Option<u64>,
    peers: Vec<Peer>,
    // Why the last look found nobody.
    reason: String,
    answered_at_ms: Option<u64>,
}

/// One pane backend's provider send state, one per backend since each numbers its requests from 1.
#[derive(Default)]
pub struct ProviderSend {
    next: u64,
    providers: Vec<Provider>,
    gated: bool,
    hidden: Vec<String>,
    // The facts the open menu was handed, kept so a plugin toggle re-derives rows without a spawn.
    facts: Facts,
    // By Role, in Role::ALL's order.
    looks: [Look; 2],
    // One send per request id, newest last; each ends exactly once on its verdict.
    sends: Vec<(Role, Send)>,
    // The ShareBrowser overlay state shared with its Element and its IPC read-back.
    browser: Rc<RefCell<share::ShareBrowser>>,
    rows: Rc<RefCell<view::ShapedShares>>,
    probe: Rc<RefCell<view::Probe>>,
    // Times the peer rows were rebuilt, for tests and the headless gate.
    pub builds: std::cell::Cell<usize>,
}

impl ProviderSend {
    fn request_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn provider(&self, role: Role) -> Provider {
        providers::provider(&self.providers, role)
            .cloned()
            .unwrap_or_default()
    }

    // One row per provider, suppressed while disabled or failed once the st2 join lands.
    fn derive_providers(&mut self, states: Option<&[ProviderState]>) {
        self.providers = Role::ALL
            .iter()
            .map(|role| Provider {
                plugin: role.plugin_id().into(),
                installed: self.facts.of(*role).installed,
                enabled: states
                    .and_then(|states| states.iter().find(|s| s.plugin == role.plugin_id()))
                    .map(|s| s.enabled)
                    .unwrap_or(true),
                failed: states
                    .and_then(|states| states.iter().find(|s| s.plugin == role.plugin_id()))
                    .map(|s| s.failed)
                    .unwrap_or(false),
            })
            .collect();
    }

    pub fn row_on(&self, role: Role) -> bool {
        if self.gated {
            self.provider(role).row_on(&self.hidden, role.menu_id())
        } else {
            self.provider(role).installed && !self.hidden.iter().any(|id| id == role.menu_id())
        }
    }

    fn look(&self, role: Role) -> &Look {
        &self.looks[role as usize]
    }

    // The devices found so far, in the order they answered, so none moves under the pointer.
    pub fn peers_for(&self, role: Role) -> &[Peer] {
        &self.look(role).peers
    }

    pub fn looking(&self, role: Role) -> bool {
        self.look(role).asking.is_some()
    }

    /// What mn1 draws under this provider's row; None draws no row.
    pub fn send_to(&self, role: Role) -> Option<SendTo> {
        if !self.row_on(role) {
            return None;
        }
        let look = self.look(role);
        let note = if look.asking.is_some() || look.answered_at_ms.is_none() {
            Some(Text::Key("send.providers.looking"))
        } else if !look.peers.is_empty() {
            None
        } else if look.reason.is_empty() {
            Some(Text::Key("send.providers.none_near"))
        } else {
            Some(Text::Data(sentence(&look.reason)))
        };
        Some(SendTo {
            peers: look.peers.clone(),
            note,
        })
    }

    // Live sends only: a terminal verdict is pruned in `line`, and backend death in `backend_dead`.
    pub fn live_sends(&self) -> usize {
        self.sends.len()
    }

    // The ShareBrowser overlay over the listing slot; the shares list arrives from pl2 at join.
    pub fn browser_shared(&self) -> Rc<RefCell<share::ShareBrowser>> {
        Rc::clone(&self.browser)
    }

    pub fn browser_probe(&self) -> Rc<RefCell<view::Probe>> {
        Rc::clone(&self.probe)
    }

    // The mountable overlay view for one Slots.states side: G1 mounts it, then drains browser_take_pick.
    pub fn browser_view(&self, typeface: Typeface, palette: Palette) -> view::ShareBrowserView {
        view::ShareBrowserView::new(
            Rc::clone(&self.browser),
            Rc::clone(&self.rows),
            Rc::clone(&self.probe),
            typeface,
            palette,
        )
    }

    // The overlay Element over the listing slot, drawn from this host's browser state each frame.
    pub fn browser_element(
        &self,
        typeface: Typeface,
        palette: Palette,
    ) -> view::ShareBrowserElement {
        view::ShareBrowserElement::new(
            Rc::clone(&self.browser),
            Rc::clone(&self.rows),
            Rc::clone(&self.probe),
            typeface,
            palette,
        )
    }

    // A row click makes that row the cursor and its share the pick; a gap or shut overlay picks nothing.
    pub fn browser_click(&mut self, row: Option<usize>) -> Option<(String, String)> {
        self.browser.borrow_mut().pick(row)
    }

    // The pick an overlay click published for the host to open, taken once.
    pub fn browser_take_pick(&self) -> Option<(String, String)> {
        self.probe.borrow_mut().pick.take()
    }

    pub fn browser_open(&mut self, uri: &str, label: &str, names: &[String]) {
        self.browser.borrow_mut().open(uri, label, names);
    }

    pub fn browser_close(&mut self) -> bool {
        self.browser.borrow_mut().close()
    }

    pub fn browser_move(&mut self, delta: i64) {
        self.browser.borrow_mut().move_cursor(delta);
    }

    pub fn browser_activate(&self) -> Option<(String, String)> {
        self.browser.borrow().activate()
    }

    pub fn browser_open_ipc(&self) -> bool {
        self.browser.borrow().active
    }

    pub fn browser_entries_ipc(&self) -> String {
        self.browser.borrow().entries_text()
    }

    pub fn browser_cursor_ipc(&self) -> i64 {
        self.browser.borrow().cursor_ipc()
    }
}

// The backend's reasons follow a "LocalSend · " in the footer; alone on a row they start as a sentence does.
fn sentence(reason: &str) -> String {
    let mut rest = reason.chars();
    rest.next()
        .map(|first| first.to_uppercase().chain(rest).collect())
        .unwrap_or_default()
}
