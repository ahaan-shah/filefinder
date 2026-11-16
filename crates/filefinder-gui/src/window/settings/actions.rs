use crate::{
    state::Shell,
    window::{dispatch::Order, input::ActionEvent, startup::View},
};
use filefinder::{
    jsondoc::Json,
    ui_logic_st1::{edit, pages, textsize},
};
use gpui::{Context, Window};

impl Shell {
    pub(crate) fn settings_action(
        &mut self,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match action {
            "settings" => self.open_settings(window, cx),
            "keymapSheet" => self.open_sheet(window, cx),
            "toggleHidden" => {
                // Pane.qml:553: Recent shows every item it lists, so the hidden setting stays put under it.
                if self.recent_refuses(self.focus_side, "places.recent.hidden_refused", cx) {
                    return true;
                }
                let hidden = !pages::is_true(&self.launch.settings.data, &["hidden"]);
                self.change_settings(edit::setting("hidden", Json::Bool(hidden)), window, cx);
            }
            "textSizeUp" | "textSizeDown" | "textSizeReset" => {
                let stored = textsize::parse(
                    pages::at(&self.launch.settings.data, &["display", "textSize"])
                        .unwrap_or(&Json::Null),
                );
                let size = if action == "textSizeReset" {
                    textsize::Stored::Follow
                } else {
                    textsize::stepped(stored, self.settings_base(cx), textsize::direction(action))
                };
                let patch = Json::Obj(vec![(
                    "display".into(),
                    Json::Obj(vec![("textSize".into(), textsize::to_json(&size))]),
                )]);
                self.change_settings(patch, window, cx);
                let base = self.settings_base(cx);
                let preset = pages::word(&self.launch.settings.data, &["keys"], "default");
                // TextSize.js announce: the footer says the new size and its way back, since a chord with the panel shut has no other readout.
                let sentence =
                    textsize::announce_for(size, base, preset).resolve(&self.locale.catalog);
                if let Some(host) = &mut self.panes[self.focus_side] {
                    host.status = sentence.clone().into();
                }
                self.status_note(&sentence, cx);
            }
            "viewList" | "viewColumns" | "viewGrid" | "viewDual" => {
                self.choose_settings_view(
                    match action {
                        "viewColumns" => View::Columns,
                        "viewGrid" => View::Grid,
                        "viewDual" => View::Dual,
                        _ => View::List,
                    },
                    window,
                    cx,
                );
            }
            _ => return false,
        }
        true
    }

    pub(super) fn settings_host_action(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if id == "newSection" || id.starts_with("renameSection:") {
            // The name card cannot sit over Settings, so Settings steps aside for it.
            self.settings.opened = false;
            window.focus(&self.focus, cx);
        }
        if id == "newSection" {
            self.ask_section_name("New section", "Create", None, window, cx, |shell, name, window, cx| {
                let mut names = filefinder::ui_logic_pl4::sections::section_names(&shell.launch.settings.data);
                if !names.contains(&name) {
                    names.push(name);
                }
                shell.change_settings(filefinder::ui_logic_pl4::sections::sections_patch(&names), window, cx);
            });
        } else if let Some(old) = id.strip_prefix("renameSection:") {
            let old = old.to_owned();
            self.ask_section_name("Rename section", "Rename", Some(old.clone()), window, cx, move |shell, name, window, cx| {
                shell.rename_section(&old, &name, window, cx);
            });
        } else if let Some(name) = id.strip_prefix("deleteSection:") {
            self.delete_section(name, window, cx);
        } else if id == "makeDefault" {
            self.toggle_settings_claim(window, cx);
        } else if id == "addFavourite" {
            let Some(host) = &self.panes[self.focus_side] else {
                return;
            };
            let path = host.path.clone();
            self.add_favourite(&path, window, cx);
        } else if let Some(index) = id
            .strip_prefix("favourite:")
            .and_then(|s| s.parse::<usize>().ok())
        {
            let row = pages::at(&self.launch.settings.data, &["places", "favourites"])
                .and_then(Json::as_array)
                .and_then(|rows| rows.get(index))
                .cloned();
            // Places.js openEntry: a bad record says why in the status line, and nothing opens.
            if let Some(error) = row
                .as_ref()
                .and_then(filefinder::ui_logic_pl4::places::record_error)
            {
                let catalog = self.locale.catalog.clone();
                let label = row
                    .as_ref()
                    .and_then(|row| row.get("label"))
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let text = catalog.tr_args(
                    "places.favorite.open_failed",
                    &[&label, &catalog.tr(error.key())],
                );
                self.status_messages(cx, |messages, now| {
                    messages.say(&text, true, "", filefinder::ui_logic_fb1::status::Hint::None, now)
                });
                cx.notify();
                return;
            }
            let path = row
                .as_ref()
                .and_then(|row| row.get("path"))
                .and_then(Json::as_str)
                .map(str::to_owned);
            if let Some(path) = path {
                self.settings.opened = false;
                window.focus(&self.focus, cx);
                let _ = self.step(
                    self.focus_side,
                    crate::window::navigate::Step::OpenPlace(path),
                    window,
                    cx,
                );
            }
        } else {
            let Some(action) = filefinder::keys::binding_rows("default", filefinder::keys::Frontend::Gui)
                .find(|action| action.action == id)
            else {
                return;
            };
            if !self.settings_action(action.action, window, cx) {
                let event = ActionEvent {
                    action: action.action,
                    context: self.keyboard.context,
                    seat: filefinder::keys::sequence::Seat::default(),
                    pair_armed: false,
                };
                self.dispatch(Order::Action(event), window, cx);
            }
        }
    }

    /// Favourites.add: the folder joins the favourites under its last path segment, "/" for the root.
    pub(crate) fn add_favourite(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let label = path
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("/");
        let operation = Json::Obj(vec![
            ("op".into(), Json::Str("add".into())),
            (
                "record".into(),
                Json::Obj(vec![
                    ("path".into(), Json::Str(path.into())),
                    ("label".into(), Json::Str(label.into())),
                ]),
            ),
        ]);
        self.settings_favourite(operation, window, cx);
    }

    /// Folders dropped onto Places join the favourites together, before favourite `at` or at the end.
    pub(crate) fn add_favourites(
        &mut self,
        paths: &[String],
        at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let records = paths
            .iter()
            .map(|path| {
                let label = path
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("/");
                Json::Obj(vec![
                    ("path".into(), Json::Str(path.clone())),
                    ("label".into(), Json::Str(label.into())),
                ])
            })
            .collect();
        let mut fields = vec![
            ("op".into(), Json::Str("add".into())),
            ("records".into(), Json::Arr(records)),
        ];
        if let Some(at) = at {
            fields.push(("at".into(), Json::Num(at.to_string())));
        }
        self.settings_favourite(Json::Obj(fields), window, cx);
    }

    pub(super) fn move_settings_favourite(
        &mut self,
        from: usize,
        to: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = pages::at(&self.launch.settings.data, &["places", "favourites"])
            .cloned()
            .unwrap_or(Json::Arr(Vec::new()));
        let mut fields = vec![
            (
                "op".into(),
                Json::Str(if to.is_some() { "move" } else { "remove" }.into()),
            ),
            ("index".into(), Json::Num(from.to_string())),
            ("expected".into(), current),
        ];
        if let Some(to) = to {
            fields.push(("to".into(), Json::Num(to.to_string())));
        }
        self.settings_favourite(Json::Obj(fields), window, cx);
    }

    pub(crate) fn settings_favourite(
        &mut self,
        operation: Json,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok(next) = filefinder::favourites::changed(&self.launch.settings.data, &operation) else {
            return;
        };
        let Some(favourites) = pages::at(&next, &["places", "favourites"]) else {
            return;
        };
        let patch = Json::Obj(vec![(
            "places".into(),
            Json::Obj(vec![("favourites".into(), favourites.clone())]),
        )]);
        let follow = match operation.get("to") {
            Some(Json::Num(to)) => to.parse::<usize>().ok(),
            _ => None,
        };
        let delayed = self.settings.worker.is_some();
        if delayed {
            self.settings.favourite_focus = follow.map(|to| (self.settings.revision + 1, to));
        }
        self.write_settings(patch, Some(operation), window, cx);
        if !delayed {
            if let Some(to) = follow {
                self.focus_settings_favourite(to, cx);
            }
        }
    }

    pub(super) fn focus_settings_favourite(&mut self, to: usize, cx: &mut Context<Self>) {
        if let Some(view) = &self.settings.panel {
            view.update(cx, |view, cx| {
                if let Some(at) = view
                    .panel
                    .rows
                    .iter()
                    .position(|row| row.favourite == Some(to))
                {
                    view.panel.cursor = at;
                    view.panel.reveal();
                    cx.notify();
                }
            });
        }
    }
}
