use super::*;
use filefinder::ui_logic_st1::{
    about,
    rows::Row,
    update, Text,
};

// The About rows for a build whose owner query answered owner, with the updater's answer for an unowned build.
fn drawn(owner: &str) -> Vec<Row> {
    let mut facts = about::Facts {
        version: "0.4.0".into(),
        handler: "kitty-open.desktop".into(),
        update: update::answered(&update::idle(), "unchecked unowned - -\n", 0),
        ..about::Facts::default()
    };
    apply(&mut facts, owner, &about::PackageFacts::default());
    about::rows(&facts, true, "English", Vec::new())
}

fn row<'a>(rows: &'a [Row], label: &'static str) -> &'a Row {
    rows.iter()
        .find(|row| row.label == Text::Key(label))
        .expect(label)
}

#[test]
fn settings_about_unowned_build_names_its_source_and_package() {
    let rows = drawn("");
    assert_eq!(
        row(&rows, "settings.about.installed_from").value,
        Text::Key("settings.about.source_unowned")
    );
    assert_eq!(
        row(&rows, "settings.about.package").value,
        Text::Key("settings.about.not_owned")
    );
}

#[test]
fn settings_about_owned_build_with_failed_query_names_source_and_unknown_package() {
    let rows = drawn("filefinder-bin");
    assert_eq!(
        row(&rows, "settings.about.installed_from").value,
        Text::Key("settings.about.source_local")
    );
    assert_eq!(
        row(&rows, "settings.about.package").value,
        Text::Key("settings.about.not_reported")
    );
}
