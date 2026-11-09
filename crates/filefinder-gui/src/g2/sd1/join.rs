//! The window's provider sends: one ProviderSend per pane backend, its rows reaching mn1 through the menu Context.
use super::{
    seams::{Action, Wire},
    ProviderSend,
};
use crate::{backend::Backend, backend::Event as BackendEvent, state::Shell};
use filefinder::{
    jsondoc::{self, Json},
    ui_logic_mn1::build::Context as MenuContext,
    ui_logic_sd1::providers::{self, Role},
};
use gpui::{Context, Subscription, Window};
#[path = "join_process.rs"]
mod process;

/// Each pane backend numbers its own requests, so each keeps its own ProviderSend and facts ask.
#[derive(Default)]
pub(crate) struct Senders {
    pub(crate) sides: [ProviderSend; 2],
    // The menu snapshot each side's providers facts ask belongs to; zero while none is out.
    pub(super) asked: [u64; 2],
    pub(super) facts: [Option<Json>; 2],
    pub(super) activation: Option<super::activation::Activation>,
    chosen: Option<Subscription>,
}

// The pane backend's ordered pipe; false when that backend is gone.
struct Pipe<'a>(Option<&'a Backend>);

impl Wire for Pipe<'_> {
    fn send(&self, line: String) -> bool {
        self.0.is_some_and(|backend| backend.line(line).is_ok())
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

impl Shell {
    // A file menu opened: ask this side's backend for the providers facts under the menu's own id.
    pub(crate) fn providers_menu_opened(
        &mut self,
        side: usize,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.observe_providers(window, cx);
        self.rclone_menu_opened(side);
        self.provider_query(side, id, cx);
    }

    pub(crate) fn providers_menu_closed(&mut self) {
        self.menu.providers.activation = None;
        for sender in &self.menu.rclone {
            sender.borrow_mut().menu_closed();
        }
        self.retire_plugin_menu();
    }

    // Sample input: {"t":"localsendpeers","id":7,...} (dead backend: sends lost).
    pub(crate) fn provider_event(
        &mut self,
        side: usize,
        event: &BackendEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let line = match event {
            BackendEvent::Producer(line) | BackendEvent::Operations(line) => line,
            BackendEvent::Failed(_) | BackendEvent::Drained => {
                self.menu.rclone[side].borrow_mut().backend_ended();
                self.menu.providers.sides[side].backend_dead();
                self.menu.providers.asked[side] = 0;
                if self
                    .menu
                    .providers
                    .activation
                    .as_ref()
                    .is_some_and(|a| a.side == side)
                {
                    self.menu.providers.activation = None;
                }
                return false;
            }
            _ => return false,
        };
        let Ok(reply) = jsondoc::parse(line) else {
            return false;
        };
        let id = match reply.get("id") {
            Some(Json::Num(value)) => value.parse::<u64>().unwrap_or(0),
            _ => 0,
        };
        let kind = reply.get("t").and_then(Json::as_str).unwrap_or("");
        if self.plugin_selection_reply(side, &reply) {
            self.provider_refresh(window, cx);
        }
        let asked = self.menu.providers.asked[side];
        if kind == "formats" && asked != 0 && id == asked {
            self.menu.providers.asked[side] = 0;
            // The same reply names the archive formats and extract tools Compress and Extract read.
            self.record_formats(side, &reply);
            self.menu.providers.facts[side] = reply.get("providers").cloned();
            // A menu dismissed before its facts landed starts no discovery.
            if self
                .menu
                .captured
                .as_ref()
                .is_some_and(|c| c.side == side && c.id == id)
            {
                self.provider_facts(side, &reply, window, cx);
            }
            return true;
        }
        let actions = self.menu.providers.sides[side].line(line, &self.locale.catalog, now_ms());
        let peers = matches!(kind, "localsendpeers");
        self.provider_actions(side, actions, window, cx);
        if peers {
            self.provider_refresh(window, cx);
        }
        false
    }

    fn provider_facts(
        &mut self,
        side: usize,
        reply: &Json,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw = reply
            .get("providers")
            .map(jsondoc::render)
            .unwrap_or_default();
        let Ok(facts) = providers::parse_facts(&raw) else {
            return;
        };
        let states = self.declared_provider_states();
        let hidden = self.menu_hidden();
        let only = self.menu.providers.activation_role(side);
        let backend = self.panes[side]
            .as_ref()
            .and_then(|host| host.backend.as_ref());
        let actions = self.menu.providers.sides[side].menu_refresh(
            &Pipe(backend),
            &facts,
            Some(&states),
            &hidden,
            now_ms(),
            only,
        );
        self.provider_actions(side, actions, window, cx);
        self.provider_refresh(window, cx);
    }

    // The provider rows mn1 draws, from this side's sender: rows show only when usable and on.
    pub(crate) fn provider_context(&self, side: usize, _folder: &str, context: &mut MenuContext) {
        let sender = &self.menu.providers.sides[side];
        let declared = |role: Role| {
            self.declared_menu_plugins("send-target")
                .any(|p| p.manifest.id == role.plugin_id())
        };
        context.localsend_installed = sender.row_on(Role::LocalSend) && declared(Role::LocalSend);
        context.localsend_peers = sender.peers_for(Role::LocalSend);
        context.localsend_checking = sender.localsend_checking() && !sender.localsend_answered();
    }

    // A provider answer under an open menu rebuilds its rows in place; before the card shows, the load path does.
    pub(crate) fn provider_refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.menu_opened() {
            self.refresh_menu(window, cx);
            self.provider_activation_ready(window, cx);
            return;
        }
        let Some(side) = self.menu.captured.as_ref().map(|c| c.side) else {
            return;
        };
        let entries = self.menu_entries();
        let Some(host) = self.panes[side].as_ref() else {
            return;
        };
        let list = host.list.borrow();
        let env = self.menu_env(&list.typeface);
        let changed = self.menu.menu.borrow_mut().refresh(entries, &env, window);
        drop(list);
        if changed {
            cx.notify();
        }
        self.provider_activation_ready(window, cx);
    }

    fn observe_providers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.providers.chosen.is_some() {
            return;
        }
        let entity = cx.entity();
        self.menu.providers.chosen = Some(cx.subscribe_in(
            &entity,
            window,
            |shell, _, chosen: &crate::g2::mn1::join::Chosen, window, cx| {
                shell.provider_chosen(chosen, window, cx);
            },
        ));
    }

    // A checked provider row: claim it, dispatch through this side's sender, then close the snapshot.
    pub(crate) fn provider_chosen(
        &mut self,
        chosen: &crate::g2::mn1::join::Chosen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let side = chosen.captured.side;
        if chosen.action != "localsend"
            || chosen.captured.background
            || self.panes.get(side).and_then(Option::as_ref).is_none()
            || !chosen.claim()
        {
            return;
        }
        let catalog = self.locale.catalog.clone();
        let id = chosen.captured.id;
        let backend = self.panes[side]
            .as_ref()
            .and_then(|host| host.backend.as_ref());
        let actions = self.menu.providers.sides[side].send_localsend(
            &Pipe(backend),
            &chosen.leaf,
            &chosen.paths,
            &catalog,
        );
        self.menu_send(
            side,
            format!("{{\"c\":\"menuaction\",\"op\":\"close\",\"id\":{id}}}"),
            cx,
        );
        self.provider_actions(side, actions, window, cx);
    }
}
