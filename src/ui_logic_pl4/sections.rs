// filefinder's customisable sidebar: hidden built-in places and named sections of saved folders.
//
// Stored in ui.json:
//   places.hiddenPlaces: ["/home/me/Templates", ...]   built-in Places rows the user hid
//   places.sections:     ["Work", "Uni", ...]          custom section names, in sidebar order
//   places.favourites[i].section: "Work"               a saved folder's section; absent means Favorites
use super::order::{Heading, RailSection};
use super::rail::{Kind, RailEntry};
use crate::jsondoc::Json;

fn strings(state: &Json, key: &str) -> Vec<String> {
    state
        .get("places")
        .and_then(|places| places.get(key))
        .and_then(Json::as_array)
        .map(|list| list.iter().filter_map(Json::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

pub fn hidden_places(state: &Json) -> Vec<String> {
    strings(state, "hiddenPlaces")
}

/// Every section name: the stored order first, then any a record names that the order lacks.
pub fn section_names(state: &Json) -> Vec<String> {
    let mut names = strings(state, "sections");
    let records = state
        .get("places")
        .and_then(|places| places.get("favourites"))
        .and_then(Json::as_array)
        .map(<[Json]>::to_vec)
        .unwrap_or_default();
    for record in &records {
        if let Some(name) = record_section(record) {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
        }
    }
    names
}

pub fn record_section(record: &Json) -> Option<&str> {
    record
        .get("section")
        .and_then(Json::as_str)
        .filter(|name| !name.trim().is_empty())
}

fn entry_section(entry: &RailEntry) -> Option<String> {
    entry.original.as_ref().and_then(record_section).map(str::to_owned)
}

/// The rail's sections with hidden places dropped and saved folders split into their sections.
pub fn customize(sections: Vec<RailSection>, state: &Json) -> Vec<RailSection> {
    let hidden = hidden_places(state);
    let names = section_names(state);
    let mut out = Vec::with_capacity(sections.len() + names.len());
    for mut section in sections {
        let favourites = section.heading == Heading::Key("places.heading.favorites");
        section.rows.retain(|row| {
            !(row.kind == Kind::Home && hidden.iter().any(|path| *path == row.path))
        });
        if !favourites {
            out.push(section);
            continue;
        }
        let (plain, sorted): (Vec<_>, Vec<_>) = section
            .rows
            .into_iter()
            .partition(|row| entry_section(row).is_none());
        out.push(RailSection {
            heading: section.heading,
            rows: plain,
        });
        for name in &names {
            let rows: Vec<RailEntry> = sorted
                .iter()
                .filter(|row| entry_section(row).as_deref() == Some(name.as_str()))
                .cloned()
                .collect();
            out.push(RailSection {
                heading: Heading::Plugin(name.clone()),
                rows,
            });
        }
    }
    out
}

/// The section a rail row sits under, for its menu: a custom name, or None for Favorites and built-ins.
pub fn section_of(entry: &RailEntry) -> Option<String> {
    entry_section(entry)
}

/// A ui.json patch that sets places.sections.
pub fn sections_patch(names: &[String]) -> Json {
    places_patch("sections", names)
}

/// A ui.json patch that sets places.hiddenPlaces.
pub fn hidden_patch(paths: &[String]) -> Json {
    places_patch("hiddenPlaces", paths)
}

fn places_patch(key: &str, values: &[String]) -> Json {
    Json::Obj(vec![(
        "places".into(),
        Json::Obj(vec![(
            key.into(),
            Json::Arr(values.iter().map(|v| Json::Str(v.clone())).collect()),
        )]),
    )])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jsondoc::parse;

    fn entry(kind: Kind, path: &str, original: Option<Json>) -> RailEntry {
        RailEntry { kind, path: path.into(), original, ..RailEntry::default() }
    }

    #[test]
    fn hides_places_and_splits_sections() {
        let state = parse(
            r#"{"places":{"hiddenPlaces":["/h/Templates"],"sections":["Work","Empty"],
               "favourites":[{"label":"a","path":"/a","section":"Work"},{"label":"b","path":"/b"}]}}"#,
        )
        .unwrap();
        let records = state.get("places").unwrap().get("favourites").unwrap().as_array().unwrap().to_vec();
        let sections = vec![
            RailSection {
                heading: Heading::Key("places.heading.places"),
                rows: vec![entry(Kind::Home, "/h", None), entry(Kind::Home, "/h/Templates", None)],
            },
            RailSection {
                heading: Heading::Key("places.heading.favorites"),
                rows: vec![
                    entry(Kind::Favourite, "/a", Some(records[0].clone())),
                    entry(Kind::Favourite, "/b", Some(records[1].clone())),
                ],
            },
        ];
        let out = customize(sections, &state);
        assert_eq!(out[0].rows.len(), 1);
        assert_eq!(out[1].rows.len(), 1);
        assert_eq!(out[2].heading, Heading::Plugin("Work".into()));
        assert_eq!(out[2].rows[0].path, "/a");
        assert_eq!(out[3].heading, Heading::Plugin("Empty".into()));
        assert!(out[3].rows.is_empty());
    }
}
