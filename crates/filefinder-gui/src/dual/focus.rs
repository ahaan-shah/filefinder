//! Dual lists are consecutive keyboard stops; optional stops belong to mounted surfaces.
use crate::{state::Shell, window::startup::View};
use gpui::{Context, FocusHandle, Window};

pub struct Focus {
    pub last_side: usize,
    pub rail: FocusHandle,
    pub chrome: FocusHandle,
    pub strip: FocusHandle,
}

impl Focus {
    pub fn new(cx: &mut Context<Shell>) -> Self {
        Self {
            last_side: 0,
            rail: cx.focus_handle(),
            chrome: cx.focus_handle(),
            strip: cx.focus_handle(),
        }
    }
}

impl Shell {
    pub fn focus_view(&self, window: &Window, cx: &gpui::App) -> &'static str {
        if let Some(stop) = self.input.current(window) {
            stop.name
        } else if self.dual_focus.rail.contains_focused(window, cx) {
            "rail"
        } else if self.dual_focus.chrome.contains_focused(window, cx) {
            "chrome"
        } else if self.dual_focus.strip.contains_focused(window, cx) {
            "strip"
        } else if self.focus.is_focused(window) {
            "list"
        } else {
            ""
        }
    }

    pub(crate) fn dual_tab(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.view != View::Dual {
            return false;
        }
        let current = match self.focus_view(window, cx) {
            "list" => self.focus_side,
            "rail" => 2,
            "chrome" => 3,
            "strip" => 4,
            _ => return false,
        };
        let places = self
            .launch
            .settings
            .data
            .get("places")
            .unwrap_or(&filefinder::jsondoc::Json::Null);
        let shown = [
            true,
            self.panes[1].is_some(),
            self.slots.rail.is_some()
                && crate::rail::Mode::from_places(places) != crate::rail::Mode::Hidden,
            self.slots.chrome.is_some(),
            self.slots.tabs.is_some() && self.geometry(window).tabs.height > 0.,
        ];
        let mut to = current;
        for _ in 0..shown.len() {
            to = (to + if forward { 1 } else { shown.len() - 1 }) % shown.len();
            if shown[to] {
                break;
            }
        }
        self.keyboard.disarm();
        // The chrome and the strip keep the side the walk left from; the rail belongs to the left pane.
        if to <= 2 {
            self.focus_pane(usize::from(to == 1), cx);
        }
        let handle = match to {
            2 => &self.dual_focus.rail,
            3 => &self.dual_focus.chrome,
            4 => &self.dual_focus.strip,
            _ => &self.focus,
        };
        window.focus(handle, cx);
        if to == 3 {
            self.enter_chrome(forward, window, cx);
        } else if to == 4 {
            self.enter_strip(forward);
        }
        self.keyboard.context = match to {
            2 => filefinder::keys::Context::Rail,
            3 | 4 => filefinder::keys::Context::Panel,
            _ => filefinder::keys::Context::Listing,
        };
        self.focus_rail(to == 2, cx);
        cx.notify();
        true
    }

    /// Ctrl+Left and Ctrl+Right walk the areas as they sit on screen: places, the files of each pane, the preview. Both ends hold.
    pub(crate) fn focus_sideways(
        &mut self,
        right: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let side = self.focus_side;
        let preview = self.panes[side]
            .as_ref()
            .and_then(|host| host.preview.clone());
        let on_preview = preview
            .as_ref()
            .is_some_and(|preview| preview.read(cx).focus.is_focused(window));
        let on_rail = self.dual_focus.rail.contains_focused(window, cx)
            || self
                .rail
                .as_ref()
                .is_some_and(|join| join.focus_pending == Some(true));
        let last = usize::from(self.view == View::Dual && self.panes[1].is_some());
        self.keyboard.disarm();
        let files = match (right, on_rail, on_preview) {
            (true, _, true) | (false, true, _) => return,
            (true, true, _) => Some(0),
            (false, _, true) => Some(side),
            (true, _, _) if side < last => Some(side + 1),
            (false, _, _) if side > 0 => Some(side - 1),
            _ => None,
        };
        if let Some(to) = files {
            if let Some(join) = &mut self.rail {
                join.focus_pending = None;
            }
            self.focus_pane(to, cx);
            window.focus(&self.focus, cx);
            self.keyboard.context = filefinder::keys::Context::Listing;
        } else if right {
            let Some(preview) = preview.filter(|preview| preview.read(cx).visible) else {
                return;
            };
            let handle = preview.read(cx).focus.clone();
            window.focus(&handle, cx);
            self.keyboard.context = preview.read(cx).key_context();
        } else if self.rail.as_ref().is_some_and(|join| {
            join.host.read(cx).rail.mode() != crate::rail::Mode::Hidden
        }) {
            self.focus_rail(true, cx);
            window.focus(&self.dual_focus.rail, cx);
            self.keyboard.context = filefinder::keys::Context::Rail;
        }
        cx.notify();
    }

    pub(crate) fn focus_rail(&self, held: bool, cx: &mut Context<Self>) {
        if let Some(join) = &self.rail {
            join.places.update(cx, |producer, cx| {
                // New requests take the pane selected by this synchronous focus handoff.
                producer.side = self.focus_side;
                producer.model.borrow_mut().focused = held;
                if !held {
                    producer.cancel_rename(cx);
                }
            });
        }
        if let Some(host) = self
            .slots
            .rail
            .clone()
            .and_then(|view| view.downcast::<crate::rail::host::Host>().ok())
        {
            host.update(cx, |host, cx| host.focus(held, cx));
        }
    }
}
