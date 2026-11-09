//! The network service rows as the shared rail draws them.
use super::*;

/// The rows the rail draws for the listing's shares; fstype and release identity stay on the join's own rows.
pub fn section(rows: &[RailEntry], shown: bool) -> Vec<RailSection> {
    if !shown || rows.is_empty() {
        return Vec::new();
    }
    vec![RailSection {
        heading: Heading::Key("places.heading.network"),
        rows: rows
            .iter()
            .map(|row| rail::RailEntry {
                group: Group::Network,
                kind: match row.kind {
                    filefinder::ui_logic_pl1::Kind::Cloud => Kind::Cloud,
                    _ => Kind::Share,
                },
                label: row.label.clone(),
                label_key: "",
                path: row.path.clone(),
                uri: row.uri.clone(),
                mounted: Some(row.mounted),
                releasable: filefinder::ui_logic_pl1::eject::releasable(row),
                glyph: "server",
                ..rail::RailEntry::default()
            })
            .collect(),
    }]
}
