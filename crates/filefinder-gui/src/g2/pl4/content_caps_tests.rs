//! Rail headings read as their catalog writes them, in every language.
use super::{build, heading_text};
use crate::row::fit_tests::catalog;
use filefinder::ui_logic_pl4::{
    order::{Heading, RailSection},
    tagtheme::TagTheme,
};

#[test]
fn i50_fit_rail_heading_caps() {
    for (language, key, heading) in [
        ("tr", "places.heading.tags", "Etiketler"),
        (
            "el",
            "places.heading.places",
            "Τοποθεσίες",
        ),
        ("en", "places.heading.places", "Places"),
    ] {
        let catalog = catalog(language);
        assert_eq!(
            heading_text(&catalog, &Heading::Key(key)).to_string(),
            heading,
            "{language}"
        );
    }
    let german = catalog("de");
    assert_eq!(
        heading_text(&german, &Heading::Plugin("Gr\u{f6}\u{df}e".into())).to_string(),
        "Größe"
    );
    assert!(heading_text(&german, &Heading::None).is_empty());
}

#[test]
fn i50_fit_rail_heading_caseless() {
    let key = "places.heading.places";
    let sections = [RailSection {
        heading: Heading::Key(key),
        rows: Vec::new(),
    }];
    for language in ["ja", "zh-CN", "ko", "ar", "fa", "he", "ur", "th"] {
        let catalog = catalog(language);
        assert_eq!(
            heading_text(&catalog, &Heading::Key(key)).to_string(),
            catalog.tr(key),
            "{language}"
        );
        // A Latin plugin title keeps its own case too.
        assert_eq!(
            heading_text(&catalog, &Heading::Plugin("Photos".into())).to_string(),
            "Photos",
            "{language}"
        );
        // No capitals, so no tracking either.
        assert!(
            build(&catalog, &sections, &TagTheme::default())[0].caseless,
            "{language}"
        );
    }
    assert!(!build(&catalog("de"), &sections, &TagTheme::default())[0].caseless);
}
