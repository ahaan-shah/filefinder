//! Plugin switches, disabled or failed rows and the gated-off menu.
use super::*;

// r1-13: a plugin switch while the menu stays open re-derives the rows and asks the backend nothing.
#[test]
fn r1_13_a_plugin_switch_while_the_menu_stays_open_runs_nothing() {
    let mut send = ProviderSend::default();
    let wire = Fake::default();
    send.menu_opened(&wire, &facts(), Some(&states()), &[], 0);
    let lines_before = wire.lines.borrow().len();
    let mut off = states();
    off[0].enabled = false;
    send.states_changed(Some(&off), &[]);
    assert!(
        !send.row_on(Role::LocalSend),
        "the LocalSend row leaves at once"
    );
    assert_eq!(
        wire.lines.borrow().len(),
        lines_before,
        "a switch asks the backend nothing"
    );
}
#[test]
fn disabled_or_failed_plugins_lose_their_rows_in_menus_and_settings() {
    let mut send = ProviderSend::default();
    let wire = Fake::default();
    send.menu_opened(&wire, &facts(), None, &[], 0);
    assert!(
        send.row_on(Role::LocalSend),
        "before the st2 join rows follow installed alone"
    );
    let mut off = states();
    off[0].enabled = false;
    send.menu_opened(&wire, &facts(), Some(&off), &[], 0);
    assert!(!send.row_on(Role::LocalSend));
    let mut failed = states();
    failed[0].failed = true;
    send.menu_opened(&wire, &facts(), Some(&failed), &[], 0);
    assert!(!send.row_on(Role::LocalSend));
    send.menu_opened(
        &wire,
        &facts(),
        Some(&states()),
        &[Role::LocalSend.menu_id().to_string()],
        0,
    );
    assert!(
        !send.row_on(Role::LocalSend),
        "the Settings Menus switch hides the same row"
    );
}

#[test]
fn a_gated_off_row_does_zero_work_on_menu_open() {
    let mut send = ProviderSend::default();
    let wire = Fake::default();
    let mut off = states();
    for state in &mut off {
        state.enabled = false;
    }
    let actions = send.menu_opened(&wire, &facts(), Some(&off), &[], 0);
    assert!(wire.lines.borrow().is_empty());
    assert!(actions.is_empty());
    assert!(!send.localsend_checking());
}

// r2-1: a disabled LocalSend plugin writes no line to the backend and says the stale-menu sentence.
#[test]
fn r2_c_a_disabled_localsend_plugin_writes_nothing_to_the_backend() {
    let (mut send, wire, i18n) = (ProviderSend::default(), Fake::default(), english());
    let mut off = states();
    off[0].enabled = false;
    send.menu_opened(&wire, &facts(), Some(&off), &[], 0);
    assert!(wire.lines.borrow().is_empty());
    let actions = send.send_localsend(&wire, "Clean Lemon", &["/home/gm/a.txt".to_string()], &i18n);
    assert!(
        wire.lines.borrow().is_empty(),
        "a disabled LocalSend plugin queued {:?}",
        wire.lines.borrow()
    );
    assert_eq!(
        actions,
        vec![Action::Say(
            "That menu is out of date. Reopen it.".into(),
            true
        )]
    );
}

// r3-3: a LocalSend row switched off at menu open forgets its earlier peers too.
#[test]
fn r3_d_a_disabled_localsend_open_forgets_its_peers() {
    let (mut send, wire, i18n) = (ProviderSend::default(), Fake::default(), english());
    send.menu_opened(&wire, &facts(), Some(&states()), &[], 0);
    send.line(
        r#"{"t":"localsendpeers","id":1,"peers":[{"name":"Clean Lemon","address":"192.168.21.23"}],"reason":""}"#,
        &i18n,
        0,
    );
    assert_eq!(send.peers_for(Role::LocalSend).len(), 1);
    let mut off = states();
    off[0].enabled = false;
    send.menu_opened(&wire, &facts(), Some(&off), &[], 1000);
    assert!(
        send.peers_for(Role::LocalSend).is_empty(),
        "a disabled LocalSend open kept the last open's peers"
    );
}
