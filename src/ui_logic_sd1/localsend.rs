//! What sending over LocalSend or Taildrop says, and how long a list of devices stays fresh.
use super::providers::Role;
use crate::i18n::I18n;

// A look costs a second or two of network, so a list stays warm this long between openings of its row.
pub const WARM_MS: u64 = 15000;

fn key(role: Role, localsend: &'static str, taildrop: &'static str) -> &'static str {
    match role {
        Role::LocalSend => localsend,
        Role::Taildrop => taildrop,
    }
}

// One file names the file and the device; several are counted, grouped past three figures.
pub fn sending(i18n: &I18n, role: Role, peer: &str, paths: &[String]) -> String {
    let what = match paths {
        [only] => only.rsplit('/').next().unwrap_or(only).to_string(),
        _ => i18n.trn("items.count", paths.len() as i64),
    };
    i18n.tr_args(key(role, "send.providers.sending", "send.providers.taildrop_sending"), &[&what, peer])
}

// The backend's sentence about a send that failed is said as it stands, under the name of what was sending.
pub fn verdict(i18n: &I18n, role: Role, ok: bool, reason: &str) -> String {
    if ok {
        return i18n.tr(key(role, "send.providers.finished", "send.providers.taildrop_finished"));
    }
    if reason.is_empty() {
        return i18n.tr(key(role, "send.providers.unfinished", "send.providers.taildrop_unfinished"));
    }
    i18n.tr_args(key(role, "send.providers.reason", "send.providers.taildrop_reason"), &[reason])
}

// Whether an opened row asks again: never while a look is out, and not while the last answer is still warm.
pub fn should_look(asking: bool, answered_at_ms: Option<u64>, now_ms: u64) -> bool {
    !asking && answered_at_ms.map_or(true, |at| now_ms.saturating_sub(at) >= WARM_MS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Paths;
    use std::path::PathBuf;

    fn english() -> I18n {
        let none = PathBuf::from("/nonexistent/filefinder-sd1");
        I18n::load(Paths { omarchy: none.clone(), language_file: none, catalogs: Vec::new() })
    }

    #[test]
    fn one_file_names_the_file_and_several_are_counted_grouped() {
        let i18n = english();
        let peer = "Clean Lemon";
        let one = ["/home/gm/a file.txt".to_string()];
        assert_eq!(sending(&i18n, Role::LocalSend, peer, &one), "Sending a file.txt to Clean Lemon with LocalSend");
        assert_eq!(sending(&i18n, Role::Taildrop, "phone", &one), "Sending a file.txt to phone.");
        let crowd: Vec<String> = (0..1204).map(|i| format!("/home/gm/f{i}.txt")).collect();
        assert_eq!(sending(&i18n, Role::LocalSend, peer, &crowd), "Sending 1,204 items to Clean Lemon with LocalSend");
    }

    #[test]
    fn a_finished_and_a_refused_send_each_say_their_sentence() {
        let i18n = english();
        assert_eq!(verdict(&i18n, Role::LocalSend, true, ""), "LocalSend finished the transfer.");
        assert_eq!(verdict(&i18n, Role::Taildrop, true, ""), "Taildrop finished the transfer.");
        assert_eq!(
            verdict(&i18n, Role::LocalSend, false, "Clean Lemon declined the files."),
            "LocalSend \u{b7} Clean Lemon declined the files."
        );
        assert_eq!(verdict(&i18n, Role::Taildrop, false, "phone is offline."), "Taildrop \u{b7} phone is offline.");
        assert_eq!(verdict(&i18n, Role::Taildrop, false, ""), "Taildrop could not finish the transfer.");
    }

    #[test]
    fn a_look_runs_once_then_rests_for_fifteen_seconds() {
        assert!(should_look(false, None, 0));
        assert!(!should_look(true, None, 0));
        assert!(!should_look(false, Some(1000), 1000 + WARM_MS - 1));
        assert!(should_look(false, Some(1000), 1000 + WARM_MS));
    }
}
