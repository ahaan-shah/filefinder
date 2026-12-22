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
use gpui::{Context, Subscription, Task, Window};
use std::time::Duration;
#[path = "join_process.rs"]
mod process;

/// Each pane backend numbers its own requests, so each keeps its own ProviderSend and facts ask.
#[derive(Default)]
pub(crate) struct Senders {
    pub(crate) sides: [ProviderSend; 2],
    // The menu snapshot each side's providers facts ask belongs to; zero while none is out.
    pub(super) asked: [u64; 2],
    pub(super) facts: [Option<Json>; 2],
    // The send row the pointer or the cursor is on, and the pause before its devices are looked for.
    resting: Option<((u64, Role), Task<()>)>,
    chosen: Option<Subscription>,
}

// Long enough that crossing a send row on the way down the menu is not resting on it.
const REST: Duration = Duration::from_millis(180);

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
        self.menu.providers.asked[side] = id;
        self.menu_send(side, format!("{{\"c\":\"formats\",\"id\":{id}}}"), cx);
    }

    pub(crate) fn providers_menu_closed(&mut self) {
        self.menu.providers.resting = None;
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
        self.menu.providers.sides[side].menu_opened(&facts, Some(&states), &hidden);
        self.provider_refresh(window, cx);
    }

    // The provider rows mn1 draws, from this side's sender: rows show only when usable and on.
    pub(crate) fn provider_context(&self, side: usize, _folder: &str, context: &mut MenuContext) {
        let sender = &self.menu.providers.sides[side];
        let declared = |role: Role| {
            self.declared_menu_plugins("send-target")
                .any(|p| p.manifest.id == role.plugin_id())
        };
        let to = |role: Role| sender.send_to(role).filter(|_| declared(role));
        context.taildrop = to(Role::Taildrop);
        context.localsend = to(Role::LocalSend);
    }

    /// A menu flyout may have just opened: once the pointer or the cursor has rested on a send row, look for its
    /// devices. Passing over the row on the way to another asks the network nothing.
    pub(crate) fn provider_flyout_opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((side, menu, role)) = self.provider_flyout() else {
            self.menu.providers.resting = None;
            return;
        };
        if self.menu.providers.resting.as_ref().is_some_and(|(at, _)| *at == (menu, role)) {
            return;
        }
        let rest = cx.spawn_in(window, async move |shell, cx| {
            cx.background_executor().timer(REST).await;
            let _ = shell.update_in(cx, |shell, window, cx| {
                if shell.provider_flyout() != Some((side, menu, role)) {
                    return;
                }
                let backend = shell.panes[side]
                    .as_ref()
                    .and_then(|host| host.backend.as_ref());
                if shell.menu.providers.sides[side].row_opened(&Pipe(backend), role, now_ms()) {
                    shell.provider_refresh(window, cx);
                }
            });
        });
        self.menu.providers.resting = Some(((menu, role), rest));
    }

    // The open menu's side and id, and the send row whose flyout is out.
    fn provider_flyout(&self) -> Option<(usize, u64, Role)> {
        let captured = self.menu.captured.as_ref().filter(|c| !c.background)?;
        let menu = self.menu.menu.borrow();
        let role = Role::from_menu(&menu.flyout.as_ref()?.action)?;
        Some((captured.side, captured.id, role))
    }

    // A provider answer under an open menu rebuilds its rows in place; before the card shows, the load path does.
    pub(crate) fn provider_refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.menu_opened() {
            self.refresh_menu(window, cx);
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
        let Some(role) = Role::from_menu(&chosen.action) else {
            return;
        };
        if chosen.captured.background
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
        let actions = self.menu.providers.sides[side].send(
            &Pipe(backend),
            role,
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
