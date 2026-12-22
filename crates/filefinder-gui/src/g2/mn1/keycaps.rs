//! The active keyboard group's keycaps: one snapshot per group change, read by the key sheet and every menu's key hints.
use crate::locale_geometry::isolate_ltr;
use filefinder::keys::display::KeycapSnapshot;
use std::cell::RefCell;

#[derive(Default)]
struct Active {
    name: Option<String>,
    snapshot: Option<KeycapSnapshot>,
    generation: u64,
    watch: Option<gpui::Subscription>,
}

thread_local! {
    static ACTIVE: RefCell<Active> = RefCell::default();
}

/// gpui names the effective XKB group by description and not index, so group 0 is a placeholder; an unknown group draws canonical legends.
pub fn sync(name: &str) -> Option<KeycapSnapshot> {
    ACTIVE.with_borrow_mut(|active| {
        if active.name.as_deref() != Some(name) {
            active.generation += 1;
            active.name = Some(name.to_owned());
            active.snapshot = KeycapSnapshot::from_group_name(name, 0, active.generation).ok();
        }
        active.snapshot
    })
}

/// The snapshot the last group change resolved, read while a menu is built and never while it paints.
pub fn current() -> Option<KeycapSnapshot> {
    ACTIVE.with_borrow(|active| active.snapshot)
}

/// Follow the active group from now on, so a switch re-resolves before the next menu or sheet is built.
pub fn watch(cx: &gpui::App) -> Option<KeycapSnapshot> {
    let snapshot = sync(cx.keyboard_layout().name());
    ACTIVE.with_borrow_mut(|active| {
        active.watch.get_or_insert_with(|| {
            cx.on_keyboard_layout_change(|cx| {
                sync(cx.keyboard_layout().name());
            })
        });
    });
    snapshot
}

/// Whether this thread follows the active group yet.
pub fn watching() -> bool {
    ACTIVE.with_borrow(|active| active.watch.is_some())
}

/// Hand a view the snapshot of each group switch while it lives, then draw it again.
pub fn follow<V: 'static>(
    cx: &mut gpui::Context<V>,
    apply: impl Fn(&mut V, Option<KeycapSnapshot>) + 'static,
) -> gpui::Subscription {
    let view = cx.entity().downgrade();
    cx.on_keyboard_layout_change(move |cx| {
        let snapshot = sync(cx.keyboard_layout().name());
        let _ = view.update(cx, |view, cx| {
            apply(view, snapshot);
            cx.notify();
        });
    })
}

/// Sample "ctrl-c / g g": a part the group cannot settle keeps its canonical legend, and RTL isolates each alternative left to right.
pub fn chord(canonical: &str, snapshot: Option<&KeycapSnapshot>, rtl: bool) -> String {
    let alternatives = canonical.split(" / ").map(|alternative| {
        let text = match snapshot {
            Some(snapshot) => alternative
                .split(' ')
                .map(|part| snapshot.label(part).unwrap_or(part))
                .collect::<Vec<_>>()
                .join(" "),
            None => alternative.to_owned(),
        };
        if rtl && !text.is_empty() {
            isolate_ltr(&text)
        } else {
            text
        }
    });
    alternatives.collect::<Vec<_>>().join(" / ")
}

/// The chord a menu or the key sheet draws: the group's own legends, written as `legend` writes them.
pub fn drawn(canonical: &str, snapshot: Option<&KeycapSnapshot>, rtl: bool) -> String {
    let text = legend(&chord(canonical, snapshot, false));
    if !rtl || text.is_empty() {
        return text;
    }
    let alternatives: Vec<_> = text.split(" / ").map(isolate_ltr).collect();
    alternatives.join(" / ")
}

/// A chord as a person writes it, "ctrl-shift-right" as "Ctrl+Shift+→"; a typed letter keeps its case, since G is not g.
pub fn legend(chord: &str) -> String {
    let word = |key: &str| -> String {
        match key {
            "left" => "←".into(),
            "right" => "→".into(),
            "up" => "↑".into(),
            "down" => "↓".into(),
            "pageup" => "PgUp".into(),
            "pagedown" => "PgDn".into(),
            "plus" => "+".into(),
            "minus" => "-".into(),
            _ if key.chars().nth(1).is_none() => key.into(),
            _ => {
                let mut letters = key.chars();
                letters
                    .next()
                    .map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
            }
        }
    };
    let press = |part: &str| {
        let mut rest = part;
        let mut drawn = String::new();
        while let Some((held, after)) = rest.split_once('-').filter(|(held, after)| {
            matches!(*held, "ctrl" | "shift" | "alt" | "super") && !after.is_empty()
        }) {
            drawn.push_str(&word(held));
            drawn.push('+');
            rest = after;
        }
        // With a modifier held, the letter is the key itself, printed as its cap is.
        if !drawn.is_empty() && rest.chars().nth(1).is_none() {
            rest.to_uppercase().chars().for_each(|cap| drawn.push(cap));
        } else {
            drawn.push_str(&word(rest));
        }
        drawn
    };
    chord
        .split(" / ")
        .map(|alternative| {
            alternative
                .split(' ')
                .map(press)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

#[cfg(test)]
mod legend_tests {
    use super::legend;

    #[test]
    fn a_chord_reads_as_its_keys_are_printed() {
        for (chord, drawn) in [
            ("ctrl-shift-right", "Ctrl+Shift+→"),
            ("j / down", "j / ↓"),
            ("ctrl-c / g g", "Ctrl+C / g g"),
            ("G / end", "G / End"),
            ("ctrl-shift-minus", "Ctrl+Shift+-"),
            ("-", "-"),
            ("f9 / ctrl-b", "F9 / Ctrl+B"),
            ("ctrl--", "Ctrl+-"),
            ("", ""),
        ] {
            assert_eq!(legend(chord), drawn);
        }
    }
}
