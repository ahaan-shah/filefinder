// The interface font choice, stored as display.font; the GUI bundles each family (crates/filefinder-gui/assets/fonts).
use super::rows::{Kind, Row};
use super::Text;
use crate::jsondoc::Json;

pub const DEFAULT: &str = "Inter";
// The stored value for fontconfig's own monospace face.
pub const SYSTEM_MONO: &str = "system-mono";

// (stored value, label) in the order Settings lists them.
pub const CHOICES: &[(&str, &str)] = &[
    ("Inter", "Inter"),
    ("Geist", "Geist"),
    ("Onest", "Onest"),
    ("Plus Jakarta Sans", "Plus Jakarta Sans"),
    ("DM Sans", "DM Sans"),
    ("Figtree", "Figtree"),
    ("Outfit", "Outfit"),
    ("IBM Plex Sans", "IBM Plex Sans"),
    (SYSTEM_MONO, "System monospace"),
];

// The schema's word list, the same values as CHOICES.
pub const VALUES: &[&str] = crate::uischema::FONT_VALUES;

pub fn stored(data: &Json) -> &str {
    data.get("display")
        .and_then(|display| display.get("font"))
        .and_then(Json::as_str)
        .filter(|value| VALUES.contains(value))
        .unwrap_or(DEFAULT)
}

pub fn label(value: &str) -> &'static str {
    CHOICES.iter().find(|(v, _)| *v == value).map_or(DEFAULT, |(_, label)| label)
}

// The Font sub-page: one row per family, the stored one checked, then the way back to Display.
pub fn rows(data: &Json) -> Vec<Row> {
    let current = stored(data);
    let mut out = vec![Row::group("settings.group.font")];
    for (value, label) in CHOICES {
        out.push(Row {
            id: format!("font:{value}"),
            glyph: "type",
            on: *value == current,
            radio: true,
            ..Row::new(Kind::Check, Text::data(*label))
        });
    }
    out.push(Row::action("backDisplay", "settings.row.back_display", "", Text::Key("settings.row.back")));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_match_choices() {
        assert_eq!(VALUES, CHOICES.iter().map(|(v, _)| *v).collect::<Vec<_>>().as_slice());
    }
}
