use super::*;
use crate::tui::render::{cards::tests::{at, role, screen, PALETTE}, frame_tests::{entry, model}};
use crate::tui::input::Key;

// The board's menu: opened on notes.txt with its facts answered, Taildrop up with two machines, Dropbox signed out.
pub(crate) fn opened() -> Model {
    let mut m = model();
    m.menu = true;
    m.menu_ready = true;
    m.menu_count = 1;
    m.menu_path = m.path.join("notes.txt");
    m.menu_view.paths = vec![m.menu_path.to_string_lossy().into_owned()];
    m.menu_view.row = 7;
    m.menu_view.formats = vec!["zip".into(), "tar.gz".into()];
    m.menu_view.apps = Some(vec![("org.gnome.TextEditor.desktop".into(), "Text Editor".into(), true)]);
    m
}
fn ids(m: &Model) -> Vec<String> {
    entries(m, &Map::load()).into_iter().map(|row| row.map_or_else(|| "-".into(), |row| row.id)).collect()
}
fn row<'a>(rows: &'a [Option<Entry>], id: &str) -> Option<&'a Entry> { rows.iter().flatten().find(|row| row.id == id) }
// Rows enough that the cursor can sit on the body's last row.
pub(super) fn long(m: &mut Model, count: usize) {
    for index in m.total..count { m.rows.insert(index, entry(&format!("file{index:02}.txt"), false, 10)); }
    m.total = count;
}

#[test]
fn plugin_rows_join_the_compress_group_and_each_group_takes_its_rule() {
    let theme = Theme::from_text(PALETTE);
    let mut m = opened();
    m.menu_view.actions = vec![("verify".into(), "Verify Checksum…".into())];
    let (rows, _, _) = screen(&m, &theme);
    assert_eq!(at(&rows, 16, 30, 19), format!(" {HASH} Verify Checksum…"));
    assert_eq!(ids(&m), ["open", "openwith", "print", "-", "compress", "action:verify", "-", "taildrop", "dropbox", "-", "toggleHidden", "openTrash"]);
    m.menu_view.hidden.clear();
    let rows = entries(&m, &Map::load());
    assert_eq!(ids(&m)[9..12], ["-", "delete", "-"], "Delete Permanently has a group of its own when Settings shows it");
    assert_eq!(row(&rows, "delete").unwrap().ink, Ink::Destructive);
    let (_, ink, _) = screen(&m, &theme);
    assert_eq!(ink[21][33].0, role(&theme.error));
    m.menu_view.hidden = vec!["open".into(), "toggleHidden".into(), "print".into(), "compress".into()];
    assert_eq!(ids(&m), ["open", "openwith", "-", "action:verify", "-", "taildrop", "dropbox", "-", "delete", "-", "toggleHidden", "openTrash"]);
}

#[test]
fn disabled_rows_never_act_and_steps_skip_them() {
    let map = Map::load();
    let (mut w, reader) = crate::tui::wire::echo_wire();
    let mut m = opened();
    m.menu_ready = false;
    let rows = entries(&m, &map);
    for id in ["open", "openwith", "print", "compress", "taildrop", "dropbox"] { assert!(!row(&rows, id).unwrap().enabled(), "{id} waits for the snapshot"); }
    crate::tui::actions::key(&mut m, &Key::named("Return", ""), &map, &mut w).unwrap();
    assert!(m.menu && crate::tui::action_key_tests::drain(&mut w).is_empty(), "Enter on a waiting row does nothing");
    crate::tui::actions::key(&mut m, &Key::named("Down", ""), &map, &mut w).unwrap();
    assert_eq!(ids(&m)[m.menu_cursor], "toggleHidden", "Down skips every waiting row and each rule");
    m.menu_ready = true;
    m.menu_cursor = ids(&m).iter().position(|id| id == "dropbox").unwrap();
    for key in [Key::named("Return", ""), Key::named("Right", "")] { crate::tui::actions::key(&mut m, &key, &map, &mut w).unwrap(); }
    let p = place(&m, &entries(&m, &map));
    let y = p.y + 1 + m.menu_cursor;
    crate::tui::actions::key(&mut m, &crate::tui::render::cards::tests::pointer(0, p.x + 5, y + 1, false), &map, &mut w).unwrap();
    assert!(m.menu && crate::tui::action_key_tests::drain(&mut w).is_empty(), "the signed-out Dropbox row cannot act");
    m.menu_cursor = 0;
    crate::tui::actions::key(&mut m, &crate::tui::render::cards::tests::pointer(0, p.x + 5, y + 1, true), &map, &mut w).unwrap();
    assert_eq!(m.menu_cursor, 0, "hovering an unavailable row leaves the cursor");
    crate::tui::actions::key(&mut m, &crate::tui::render::cards::tests::pointer(0, p.x + 5, p.y + 2, false), &map, &mut w).unwrap();
    let sent = crate::tui::action_key_tests::drain(&mut w);
    assert_eq!(crate::tui::render::cards::tests::sent(&sent, "menuaction", "validate").len(), 1, "a click on Open opens");
    assert!(!m.menu);
    crate::tui::wire::finish(w, reader);
}

#[test]
fn key_hints_are_off_by_default_and_name_plain_keys_when_on() {
    let map = Map::load();
    let mut m = opened();
    assert!(entries(&m, &map).iter().flatten().filter(|row| !row.chevron).all(|row| row.id == "dropbox" || row.trail.is_empty()));
    m.menu_view = View::new(&crate::jsondoc::parse(r#"{"keyHints":true,"menu":{"hidden":[]}}"#).unwrap());
    m.menu_view.formats = vec!["zip".into()];
    let rows = entries(&m, &map);
    for (id, hint) in [("open", "enter"), ("print", ""), ("delete", "shift-delete"), ("toggleHidden", ".")] {
        assert_eq!(row(&rows, id).unwrap().trail, hint, "{id}");
    }
    assert_eq!(row(&rows, "compress").unwrap().trail, "", "a submenu row keeps its chevron");
}

#[test]
fn menu_corners_round_while_hyprland_rounds() {
    let theme = Theme::from_text(PALETTE);
    let m = opened();
    m.rounded.store(true, std::sync::atomic::Ordering::Relaxed);
    let (rows, _, _) = screen(&m, &theme);
    assert_eq!((at(&rows, 10, 29, 1), at(&rows, 10, 55, 1), at(&rows, 22, 29, 1), at(&rows, 22, 55, 1)), ("╭".into(), "╮".into(), "╰".into(), "╯".into()));
}
