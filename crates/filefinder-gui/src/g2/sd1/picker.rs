//! The picker's lifecycle: menu open, reply and pick, each process an Action for the host.
use super::seams::{Action, ProviderState, Wire};
use super::ProviderSend;
use filefinder::i18n::I18n;
use filefinder::ui_logic_mn1::build::Peer;
use filefinder::ui_logic_sd1::providers::{Facts, Role};
use filefinder::ui_logic_sd1::{localsend, wire, Send};

impl ProviderSend {
    // A file menu open refreshes LocalSend by its warm policy; nothing polls while shut.
    pub fn menu_opened(
        &mut self,
        wire: &dyn Wire,
        facts: &Facts,
        states: Option<&[ProviderState]>,
        hidden: &[String],
        now_ms: u64,
    ) -> Vec<Action> {
        self.menu_refresh(wire, facts, states, hidden, now_ms, None)
    }

    pub(super) fn menu_refresh(
        &mut self,
        wire: &dyn Wire,
        facts: &Facts,
        states: Option<&[ProviderState]>,
        hidden: &[String],
        now_ms: u64,
        only: Option<Role>,
    ) -> Vec<Action> {
        self.hidden = hidden.to_vec();
        self.gated = states.is_some();
        self.facts = facts.clone();
        self.derive_providers(states);
        // A row that left the menu keeps no peers from an earlier open.
        if !self.row_on(Role::LocalSend) {
            self.ls_peers.clear();
        }
        // An uninstalled CLI empties the peers and forgets the answer.
        if facts.localsend_command.is_empty() {
            self.ls_peers.clear();
            self.ls_answered_once = false;
            self.ls_reason.clear();
        } else if self.row_on(Role::LocalSend)
            && only.is_none()
            && localsend::should_refresh(true, self.ls_checking, self.ls_asked_at_ms, now_ms)
        {
            let id = self.request_id();
            if wire.send(wire::peers_line(id)) {
                self.ls_asking = Some(id);
                self.ls_checking = true;
            }
        }
        Vec::new()
    }

    pub fn menu_closed(&mut self) {}

    // A plugin switch while the menu stays open re-derives the rows from the stored facts, no runs.
    pub fn states_changed(&mut self, states: Option<&[ProviderState]>, hidden: &[String]) {
        self.hidden = hidden.to_vec();
        self.gated = states.is_some();
        self.derive_providers(states);
        // A switch that hides a row also forgets the peers that row was offering.
        if !self.row_on(Role::LocalSend) {
            self.ls_peers.clear();
        }
    }

    // One backend line in; the same line stays unclaimed for op1's Jobs projection at join.
    pub fn line(&mut self, text: &str, i18n: &I18n, now_ms: u64) -> Vec<Action> {
        let mut out = Vec::new();
        match wire::parse_line(text) {
            Some(wire::Event::Peers { id, peers, reason }) if self.ls_asking == Some(id) => {
                self.ls_asking = None;
                self.ls_checking = false;
                self.ls_answered_once = true;
                self.ls_asked_at_ms = Some(now_ms);
                self.builds.set(self.builds.get() + 1);
                self.ls_peers = peers
                    .iter()
                    .map(|peer| Peer {
                        id: localsend::row_id(&peer.name).into(),
                        label: peer.name.clone(),
                    })
                    .collect();
                self.ls_reason = reason;
            }
            Some(wire::Event::Peers { .. }) => {}
            Some(wire::Event::Sent { id, ok, reason }) => {
                let mut said = None;
                if let Some(send) = self
                    .sends
                    .iter_mut()
                    .find(|send| send.request == id && send.running())
                {
                    if send.apply(&wire::Event::Sent {
                        id,
                        ok,
                        reason: reason.clone(),
                    }) {
                        said = Some(localsend::verdict(i18n, ok, &reason));
                    }
                }
                // A finished send keeps no paths, as a 1,204-file transfer must not stay held.
                self.sends.retain(Send::running);
                if let Some(said) = said {
                    out.push(Action::Say(said, !ok));
                }
            }
            None => {}
        }
        out
    }

    // A LocalSend pick: an empty pick and a gone CLI each say their sentence; a dead wire is the host's lost backend.
    pub fn send_localsend(
        &mut self,
        wire: &dyn Wire,
        peer: &str,
        paths: &[String],
        i18n: &I18n,
    ) -> Vec<Action> {
        if paths.is_empty() {
            return vec![Action::Say(localsend::dispatch_empty(i18n), true)];
        }
        // An empty peer is refused as a missing CLI is.
        if peer.is_empty() || !self.provider(Role::LocalSend).installed {
            // The provider's own reason words the refusal.
            let reason = (!self.facts.localsend_reason.is_empty())
                .then_some(self.facts.localsend_reason.as_str());
            return vec![Action::Say(localsend::missing(i18n, reason), true)];
        }
        // A disabled, failed or hidden provider row never writes its send line.
        if !self.row_on(Role::LocalSend) {
            return vec![Action::Say(i18n.tr("send.providers.menu_stale"), true)];
        }
        let id = self.request_id();
        if !wire.send(wire::send_line(id, peer, paths)) {
            return Vec::new();
        }
        self.sends.push(Send::new(id, peer, paths));
        vec![Action::Say(localsend::sending(i18n, peer, paths), false)]
    }

    // The backend ended: live sends are lost.
    pub fn backend_dead(&mut self) {
        self.ls_asking = None;
        self.ls_checking = false;
        for send in &mut self.sends {
            send.backend_dead();
        }
        self.sends.retain(Send::running);
    }
}
