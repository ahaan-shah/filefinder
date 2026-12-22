//! A send row (Taildrop, LocalSend) always opens and never grows a state word: how the look for devices is going is said inside its flyout, so the menu keeps its size.
use super::{
    lines::{Env, Ink},
    menu::{Card, Face, Menu},
};
use crate::list::Typeface;
use filefinder::{
    i18n::{I18n, Paths},
    ui_logic_mn1::{
        build::{listing_entries, Context, Peer, SendTo, NOTE},
        entry::Text,
        fit::Rect,
        Brand,
    },
};
use gpui::{div, prelude::*, Context as GpuiContext, Render, TestAppContext, Window};

struct Host;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut GpuiContext<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn context(answering: bool) -> Context {
    let to = || {
        Some(if answering {
            SendTo {
                peers: vec![Peer {
                    id: "box".into(),
                    label: "Box".into(),
                }],
                note: None,
            }
        } else {
            SendTo {
                peers: Vec::new(),
                note: Some(Text::Key("send.providers.none_near")),
            }
        })
    };
    Context {
        row_mode: 0o100644,
        row_is_file: true,
        taildrop: to(),
        localsend: to(),
        ..Context::default()
    }
}

fn app_rows(card: &Card) -> Vec<(Option<Brand>, bool, bool, f32)> {
    card.entries
        .iter()
        .zip(&card.built.lines)
        .filter(|(entry, _)| entry.brand.is_some())
        .map(|(entry, line)| {
            (
                entry.brand,
                line.word.is_some(),
                line.ink == Ink::Errored,
                line.wanted,
            )
        })
        .collect()
}

#[gpui::test]
fn a_send_row_with_nobody_near_still_opens_and_the_menu_keeps_its_size(
    cx: &mut TestAppContext,
) {
    let catalog = I18n::load(Paths {
        omarchy: "/nonexistent".into(),
        language_file: "/nonexistent".into(),
        catalogs: vec![crate::test_catalogs::english_only()],
    });
    let typeface = Typeface::omarchy_default();
    let env = Env {
        catalog: &catalog,
        preset: "default",
        key_hints: true,
        typeface: &typeface,
        inset: 4.,
    };
    let work = Rect {
        x: 0.,
        y: 0.,
        w: 1100.,
        h: 700.,
    };
    let handle = cx.add_window(|_, _| Host);
    handle
        .update(cx, |_, window, _| {
            let open = |answering: bool| {
                let mut menu = Menu::default();
                let rows = listing_entries(&context(answering));
                menu.open(Face::File, rows, (40., 40.), work, "a", &env, window);
                menu
            };
            let (down, up) = (open(false), open(true));
            let (down, up) = (down.card.as_ref().unwrap(), up.card.as_ref().unwrap());
            let (gone, live) = (app_rows(down), app_rows(up));
            assert_eq!(gone.len(), 2, "Taildrop and LocalSend are drawn: {gone:?}");
            for row in &gone {
                assert!(!row.1, "{:?} draws no state word", row.0);
                assert!(!row.2, "{:?} is not an error", row.0);
            }
            assert_eq!(
                live.len(),
                gone.len(),
                "the answering menu draws the same app rows"
            );
            for (row, wide) in gone.iter().zip(&live) {
                assert_eq!(
                    row.3, wide.3,
                    "{:?} wants the width it has while it answers",
                    row.0
                );
            }
            for entry in down.entries.iter().filter(|e| e.brand.is_some()) {
                assert!(!entry.disabled, "the row opens");
                let inside = entry.submenu.as_ref().unwrap();
                assert_eq!(inside.len(), 1, "its flyout says nobody is near");
                assert!(inside[0].action == NOTE || inside[0].id == NOTE);
                assert!(inside[0].disabled);
            }
            assert_eq!(down.frame.w, up.frame.w, "the menu keeps its original size");
        })
        .unwrap();
}
