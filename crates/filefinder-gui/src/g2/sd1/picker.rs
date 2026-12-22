//! The picker's lifecycle: menu open, a send row opened, replies, and a device picked.
use super::seams::{Action, ProviderState, Wire};
use super::{Look, ProviderSend};
use filefinder::i18n::I18n;
use filefinder::ui_logic_mn1::build::Peer;
use filefinder::ui_logic_sd1::providers::{Facts, Role};
use filefinder::ui_logic_sd1::{localsend, wire, Send};

impl ProviderSend {
    /// A file menu opened: which rows it draws. Nothing is looked for yet.
    pub fn menu_opened(
        &mut self,
        facts: &Facts,
        states: Option<&[ProviderState]>,
        hidden: &[String],
    ) {
        self.facts = facts.clone();
        self.states_changed(states, hidden);
    }

    /// A plugin switch or a menu open re-derives the rows from the held facts; a row that left keeps no devices.
    pub fn states_changed(&mut self, states: Option<&[ProviderState]>, hidden: &[String]) {
        self.hidden = hidden.to_vec();
        self.gated = states.is_some();
        self.derive_providers(states);
        for role in Role::ALL {
            if !self.row_on(role) {
                self.looks[role as usize] = Look::default();
            }
        }
    }

    /// Its row was opened: look for devices, unless a look is out or the last one is still warm.
    pub fn row_opened(&mut self, wire: &dyn Wire, role: Role, now_ms: u64) -> bool {
        let look = self.look(role);
        if !self.row_on(role)
            || !localsend::should_look(look.asking.is_some(), look.answered_at_ms, now_ms)
        {
            return false;
        }
        let id = self.request_id();
        let asked = wire.send(wire::peers_line(id, role));
        if asked {
            self.looks[role as usize].asking = Some(id);
        }
        asked
    }

    // One backend line in; the same line stays unclaimed for op1's Jobs projection at join.
    pub fn line(&mut self, text: &str, i18n: &I18n, now_ms: u64) -> Vec<Action> {
        match wire::parse_line(text) {
            Some(wire::Event::Peers {
                id,
                looking,
                peers,
                reason,
            }) => {
                if let Some(look) = self.looks.iter_mut().find(|look| look.asking == Some(id)) {
                    look.answer(looking, &peers);
                    if !looking {
                        look.asking = None;
                        look.answered_at_ms = Some(now_ms);
                        look.reason = reason;
                    }
                    self.builds.set(self.builds.get() + 1);
                }
                Vec::new()
            }
            Some(event @ wire::Event::Sent { .. }) => {
                let ended = self
                    .sends
                    .iter_mut()
                    .find_map(|(role, send)| send.apply(&event).then_some(*role));
                // A finished send keeps no paths, as a 1,204-file transfer must not stay held.
                self.sends.retain(|(_, send)| send.running());
                match (ended, event) {
                    (Some(role), wire::Event::Sent { ok, reason, .. }) => {
                        vec![Action::Say(localsend::verdict(i18n, role, ok, &reason), !ok)]
                    }
                    _ => Vec::new(),
                }
            }
            None => Vec::new(),
        }
    }

    /// A device picked: it must be one this row still offers, or nothing leaves. A dead wire is the host's lost backend.
    pub fn send(
        &mut self,
        wire: &dyn Wire,
        role: Role,
        peer: &str,
        paths: &[String],
        i18n: &I18n,
    ) -> Vec<Action> {
        if paths.is_empty() {
            return vec![Action::Say(i18n.tr("send.providers.empty"), true)];
        }
        let offered = self.look(role).peers.iter().find(|held| held.id == peer);
        let Some(name) = offered
            .filter(|_| self.row_on(role))
            .map(|held| held.label.clone())
        else {
            return vec![Action::Say(i18n.tr("send.providers.menu_stale"), true)];
        };
        let id = self.request_id();
        if !wire.send(wire::send_line(id, role, peer, &name, paths)) {
            return Vec::new();
        }
        self.sends.push((role, Send::new(id, &name, paths)));
        vec![Action::Say(
            localsend::sending(i18n, role, &name, paths),
            false,
        )]
    }

    // The backend ended: live sends are lost, and the next one is asked afresh.
    pub fn backend_dead(&mut self) {
        self.looks = Default::default();
        self.sends.clear();
    }
}

impl Look {
    // Devices keep the place they first took and new ones join the end; only a finished look drops those that left.
    fn answer(&mut self, looking: bool, found: &[wire::Discovered]) {
        if !looking {
            self.peers
                .retain(|held| found.iter().any(|device| device.id == held.id));
        }
        for device in found {
            // Two devices of one name are told apart by where they are.
            let twin = found
                .iter()
                .any(|other| other.name == device.name && other.id != device.id);
            let label = if twin {
                format!("{} ({})", device.name, device.address)
            } else {
                device.name.clone()
            };
            match self.peers.iter_mut().find(|held| held.id == device.id) {
                Some(held) => held.label = label,
                None => self.peers.push(Peer {
                    id: device.id.clone(),
                    label,
                }),
            }
        }
    }
}
