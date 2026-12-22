//! Plugin switches, disabled or failed rows and the gated-off menu.
use super::*;

#[test]
fn a_row_needs_its_tool_its_plugin_and_its_menu_switch() {
    let (mut send, _, _) = opened();
    for role in Role::ALL {
        assert!(send.row_on(role));
        send.menu_opened(&Facts::default(), Some(&states()), &[]);
        assert!(!send.row_on(role), "nothing to send with");
        for break_it in [
            (|state: &mut ProviderState| state.enabled = false) as fn(&mut ProviderState),
            |state| state.failed = true,
        ] {
            let mut states = states();
            states.iter_mut().for_each(break_it);
            send.menu_opened(&facts(), Some(&states), &[]);
            assert!(!send.row_on(role) && send.send_to(role).is_none());
        }
        send.menu_opened(&facts(), Some(&states()), &[role.menu_id().to_string()]);
        assert!(!send.row_on(role), "the Settings Menus switch hides the same row");
        send.menu_opened(&facts(), None, &[]);
        assert!(send.row_on(role), "before the plugins are listed, a row follows its tool alone");
    }
}

#[test]
fn a_switched_off_row_forgets_its_devices_and_asks_and_sends_nothing() {
    let (mut send, wire, i18n) = opened();
    send.row_opened(&wire, Role::LocalSend, 0);
    send.line(&peers(1, false, &[("ab", "Clean Lemon")], ""), &i18n, 0);
    let mut off = states();
    off.iter_mut().for_each(|state| state.enabled = false);
    send.states_changed(Some(&off), &[]);
    assert!(send.peers_for(Role::LocalSend).is_empty());
    assert!(!send.row_opened(&wire, Role::LocalSend, 60_000));
    let said = send.send(&wire, Role::LocalSend, "ab", &["/a".to_string()], &i18n);
    assert_eq!(said, [Action::Say("That menu is out of date. Reopen it.".into(), true)]);
    assert_eq!(wire.lines.borrow().len(), 1, "only the first look was written");
}
