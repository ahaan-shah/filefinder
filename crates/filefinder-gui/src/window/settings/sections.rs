//! filefinder's sidebar customisation from the rail's right-click menu: hide built-in places and file
//! saved folders under named sections (see filefinder::ui_logic_pl4::sections for the stored shape).
use crate::state::Shell;
use filefinder::jsondoc::Json;
use filefinder::ui_logic_pl4::rail::{Kind, RailEntry};
use filefinder::ui_logic_pl4::sections::{
    hidden_patch, hidden_places, record_section, section_names, section_of,
};
use filefinder::ui_logic_st2::contributions::ActionInput;
use gpui::{Context, Window};

fn favourites(data: &Json) -> Vec<Json> {
    data.get("places")
        .and_then(|places| places.get("favourites"))
        .and_then(Json::as_array)
        .map(<[Json]>::to_vec)
        .unwrap_or_default()
}

fn leaf(path: &str) -> String {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|leaf| !leaf.is_empty())
        .unwrap_or("/")
        .to_owned()
}

fn with_section(record: &Json, section: Option<&str>) -> Json {
    let mut fields: Vec<(String, Json)> = record
        .as_object()
        .map(|fields| fields.to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|(key, _)| key != "section")
        .collect();
    if let Some(section) = section {
        fields.push(("section".into(), Json::Str(section.into())));
    }
    Json::Obj(fields)
}

fn places_patch(fields: Vec<(&str, Json)>) -> Json {
    Json::Obj(vec![(
        "places".into(),
        Json::Obj(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()),
    )])
}

fn strings(values: &[String]) -> Json {
    Json::Arr(values.iter().map(|v| Json::Str(v.clone())).collect())
}

impl Shell {
    pub(crate) fn section_choice(
        &mut self,
        action: &str,
        entry: &RailEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            "ffHidePlace" => {
                let mut hidden = hidden_places(&self.launch.settings.data);
                if !hidden.contains(&entry.path) {
                    hidden.push(entry.path.clone());
                }
                self.change_settings(hidden_patch(&hidden), window, cx);
            }
            "ffNewSection" => {
                let entry = entry.clone();
                self.ask_section_name("New section", "Create", None, window, cx, move |shell, name, window, cx| {
                    shell.file_into_section(&entry, Some(name), window, cx);
                });
            }
            "ffRenameSection" => {
                let Some(old) = section_of(entry) else { return };
                self.ask_section_name("Rename section", "Rename", Some(old.clone()), window, cx, move |shell, name, window, cx| {
                    shell.rename_section(&old, &name, window, cx);
                });
            }
            "ffDeleteSection" => {
                if let Some(name) = section_of(entry) {
                    self.delete_section(&name, window, cx);
                }
            }
            other => {
                if let Some(name) = other.strip_prefix("ffSection:") {
                    let name = (!name.is_empty()).then(|| name.to_owned());
                    self.file_into_section(entry, name, window, cx);
                }
            }
        }
    }

    /// Puts the row's folder under `section` (None: back under Favorites); a built-in place moves out of Places.
    pub(crate) fn file_into_section(
        &mut self,
        entry: &RailEntry,
        section: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let data = self.launch.settings.data.clone();
        let mut records = favourites(&data);
        match entry.favourite_index.filter(|index| *index < records.len()) {
            Some(index) => records[index] = with_section(&records[index], section.as_deref()),
            None => {
                let mut fields = vec![
                    ("path".to_owned(), Json::Str(entry.path.clone())),
                    ("label".to_owned(), Json::Str(leaf(&entry.path))),
                ];
                if let Some(section) = &section {
                    fields.push(("section".to_owned(), Json::Str(section.clone())));
                }
                records.push(Json::Obj(fields));
            }
        }
        let mut names = section_names(&data);
        if let Some(section) = &section {
            if !names.contains(section) {
                names.push(section.clone());
            }
        }
        let mut fields = vec![("favourites", Json::Arr(records)), ("sections", strings(&names))];
        if entry.kind == Kind::Home && entry.favourite_index.is_none() {
            let mut hidden = hidden_places(&data);
            if !hidden.contains(&entry.path) {
                hidden.push(entry.path.clone());
            }
            fields.push(("hiddenPlaces", strings(&hidden)));
        }
        self.change_settings(places_patch(fields), window, cx);
    }

    pub(crate) fn rename_section(
        &mut self,
        old: &str,
        new: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let data = self.launch.settings.data.clone();
        let records: Vec<Json> = favourites(&data)
            .iter()
            .map(|record| {
                if record_section(record) == Some(old) {
                    with_section(record, Some(new))
                } else {
                    record.clone()
                }
            })
            .collect();
        let mut names: Vec<String> = section_names(&data)
            .into_iter()
            .map(|name| if name == old { new.to_owned() } else { name })
            .collect();
        names.dedup();
        self.change_settings(
            places_patch(vec![("favourites", Json::Arr(records)), ("sections", strings(&names))]),
            window,
            cx,
        );
    }

    /// Removes the section and the shortcuts filed under it; the folders themselves are untouched.
    pub(crate) fn delete_section(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let data = self.launch.settings.data.clone();
        let records: Vec<Json> = favourites(&data)
            .into_iter()
            .filter(|record| record_section(record) != Some(name))
            .collect();
        let names: Vec<String> = section_names(&data).into_iter().filter(|n| n != name).collect();
        self.change_settings(
            places_patch(vec![("favourites", Json::Arr(records)), ("sections", strings(&names))]),
            window,
            cx,
        );
    }

    /// Asks for a section name on the shared input card, then hands the trimmed answer to `then`.
    pub(crate) fn ask_section_name(
        &mut self,
        title: &str,
        submit: &str,
        initial: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Shell, String, &mut Window, &mut Context<Shell>) + 'static,
    ) {
        let descriptor = ActionInput {
            key: "filefinder-section".into(),
            title: title.into(),
            label: "Section name".into(),
            placeholder: initial.clone().unwrap_or_else(|| "Work".into()),
            submit: submit.into(),
            max_chars: 40,
        };
        let Some(answer) = self.plugin_text_input(&descriptor, window, cx) else {
            return;
        };
        if let (Some(initial), Some(open)) = (initial, self.plugins.input.as_mut()) {
            open.value = initial;
            self.sync_dialog_editor();
        }
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Some(name)) = answer.recv().await else {
                return;
            };
            let name = name.trim().to_owned();
            if name.is_empty() {
                return;
            }
            let _ = this.update_in(cx, |shell, window, cx| then(shell, name, window, cx));
        })
        .detach();
    }
}
