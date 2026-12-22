//! What a provider refresh does to an open menu, and whether a choice still names a live row.
use super::entry::Entry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub cursor: usize,
    // The open flyout's parent row, None when the flyout closes.
    pub submenu_row: Option<usize>,
    pub submenu_cursor: usize,
}

// Action and peer identity survive a rebuild beneath the keyboard cursor.
pub fn refreshed_cursor(
    previous: &[Entry],
    next: &[Entry],
    cursor: usize,
    submenu_row: Option<usize>,
    submenu_cursor: usize,
) -> Cursor {
    let action = previous
        .get(cursor)
        .map(|entry| entry.action.as_ref())
        .filter(|a| !a.is_empty());
    let found = action.and_then(|action| next.iter().position(|entry| entry.action == action));
    let selected = found.unwrap_or_else(|| {
        let len = next.len() as isize;
        let mut at = (cursor as isize).min(len - 1).max(0);
        while at < len && at >= 0 && !next[at as usize].steppable() {
            at += 1;
        }
        if at == len {
            at -= 1;
            while at >= 0 && !next[at as usize].steppable() {
                at -= 1;
            }
        }
        at.max(0) as usize
    });
    let old = submenu_row.and_then(|row| previous.get(row));
    let sub_row = old.and_then(|old| next.iter().position(|entry| entry.action == old.action));
    let old_target = old
        .and_then(|old| old.submenu.as_ref())
        .and_then(|leaves| leaves.get(submenu_cursor));
    let target = match (sub_row.map(|row| &next[row]), old_target) {
        // The line under a list of devices is nobody's choice, so what replaces it takes the cursor.
        (Some(sub), Some(old_target)) if old_target.id == super::build::NOTE => {
            let leaves = sub.submenu.as_deref().unwrap_or(&[]);
            Some(leaves.iter().position(|leaf| !leaf.disabled).unwrap_or(0))
        }
        (Some(sub), Some(old_target)) if !sub.disabled => sub
            .submenu
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .position(|leaf| leaf.id == old_target.id && !leaf.disabled),
        _ => None,
    };
    Cursor {
        cursor: selected,
        submenu_row: target.and(sub_row),
        submenu_cursor: target.unwrap_or(0),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    // The selection the menu opened over has changed.
    Moved,
    Unavailable,
}

impl Refusal {
    pub fn key(self) -> &'static str {
        match self {
            Self::Moved => "menu.refusal.moved",
            Self::Unavailable => "menu.refusal.unavailable",
        }
    }
}

pub const EMPTY_CLIPBOARD: &str = "menu.refusal.empty_clipboard";

// A choice fires only if the rebuilt rows still offer it live, under the selection the menu opened over.
pub fn validate_choice(
    live: &[Entry],
    action: &str,
    sub_id: &str,
    identity_changed: bool,
) -> Result<(), Refusal> {
    if identity_changed {
        return Err(Refusal::Moved);
    }
    let offered = live
        .iter()
        .filter(|entry| entry.action == action && !entry.disabled)
        .any(|entry| {
            sub_id.is_empty()
                || entry
                    .submenu
                    .as_deref()
                    .unwrap_or(&[])
                    .iter()
                    .any(|leaf| leaf.id == sub_id && !leaf.disabled)
        });
    if offered {
        Ok(())
    } else {
        Err(Refusal::Unavailable)
    }
}
