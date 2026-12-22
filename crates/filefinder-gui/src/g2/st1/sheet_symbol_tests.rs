use super::sheet::{Sheet, Sources};
use super::tests::english;
use filefinder::keys::display::KeycapSnapshot;

#[test]
fn keymap_plus_sheet_draws_and_queries_board_labels() {
    for (action, typed, label) in [
        ("textSizeUp", "ctrl-shift-plus", "Ctrl+Shift++"),
        ("textSizeDown", "ctrl-shift-minus", "Ctrl+Shift+-"),
        ("zoomIn", "+", "+"),
        ("zoomOut", "-", "-"),
    ] {
        let mut sheet = Sheet::new("default", english(), Sources::default());
        sheet.set_keycaps(Some(KeycapSnapshot::new("us", None, None, 1).unwrap()));
        let row = sheet.rows.iter().find(|row| row.action == action).unwrap();
        assert_eq!(sheet.cap(&row.keys), label, "{action}");
        sheet.query_changed(typed.to_owned());
        let index = sheet
            .ranked
            .iter()
            .position(|row| row.action == action)
            .unwrap();
        assert_eq!(sheet.result_keys(index), label, "query {typed}");
        sheet.query_changed(label.to_owned());
        assert!(
            sheet.ranked.iter().any(|row| row.action == action),
            "a chord typed as drawn finds its row: {label}"
        );
    }
}
