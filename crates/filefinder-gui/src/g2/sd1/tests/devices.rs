//! Looking for devices, picking one, and how a send ends.
use super::*;

const PATH: &str = "/home/gm/a file.txt";

fn paths() -> Vec<String> {
    vec![PATH.to_string()]
}

#[test]
fn nothing_is_looked_for_until_a_row_is_opened_and_then_only_for_that_row() {
    let (mut send, wire, _) = opened();
    assert!(wire.lines.borrow().is_empty(), "a menu open asks the network nothing");
    let looking = Some(Text::Key("send.providers.looking"));
    assert_eq!(send.send_to(Role::LocalSend).unwrap().note, looking);
    assert!(send.row_opened(&wire, Role::Taildrop, 0));
    assert_eq!(
        *wire.lines.borrow(),
        [r#"{"c":"localsend","op":"peers","via":"taildrop","id":1}"#]
    );
    assert!(send.looking(Role::Taildrop) && !send.looking(Role::LocalSend));
    assert!(!send.row_opened(&wire, Role::Taildrop, 0), "one look at a time");
}

#[test]
fn devices_join_the_end_as_they_answer_and_keep_their_place() {
    let (mut send, wire, i18n) = opened();
    send.row_opened(&wire, Role::LocalSend, 0);
    send.line(&peers(9, false, &[("x", "Ghost")], ""), &i18n, 0);
    assert!(labels(&send, Role::LocalSend).is_empty(), "an answer to another look");
    send.line(&peers(1, true, &[("bb", "Plum")], ""), &i18n, 10);
    send.line(&peers(1, true, &[("a", "Apple"), ("bb", "Plum")], ""), &i18n, 20);
    assert_eq!(labels(&send, Role::LocalSend), ["Plum", "Apple"]);
    assert!(send.send_to(Role::LocalSend).unwrap().note.is_some(), "still looking");
    send.line(&peers(1, false, &[("a", "Apple"), ("bb", "Plum")], ""), &i18n, 30);
    assert_eq!(labels(&send, Role::LocalSend), ["Plum", "Apple"]);
    assert_eq!(send.send_to(Role::LocalSend).unwrap().note, None);
    assert!(!send.row_opened(&wire, Role::LocalSend, 1000), "the list is still warm");
    assert!(send.row_opened(&wire, Role::LocalSend, 20_000));
    assert_eq!(labels(&send, Role::LocalSend).len(), 2, "the old list stays up while it is read again");
    send.line(&peers(2, false, &[("a", "Apple")], ""), &i18n, 20_100);
    assert_eq!(labels(&send, Role::LocalSend), ["Apple"], "a device that left is gone once the look ends");
}

#[test]
fn two_devices_of_one_name_show_where_each_is() {
    let (mut send, wire, i18n) = opened();
    send.row_opened(&wire, Role::LocalSend, 0);
    send.line(&peers(1, false, &[("a", "Plum"), ("bb", "Plum")], ""), &i18n, 0);
    assert_eq!(labels(&send, Role::LocalSend), ["Plum (10.0.0.1)", "Plum (10.0.0.2)"]);
}

#[test]
fn an_empty_look_says_why() {
    let (mut send, wire, i18n) = opened();
    send.row_opened(&wire, Role::Taildrop, 0);
    send.line(&peers(1, false, &[], "phone is offline"), &i18n, 0);
    assert_eq!(
        send.send_to(Role::Taildrop).unwrap().note,
        Some(Text::Data("Phone is offline".into()))
    );
    send.row_opened(&wire, Role::LocalSend, 0);
    send.line(&peers(2, false, &[], ""), &i18n, 0);
    assert_eq!(
        send.send_to(Role::LocalSend).unwrap().note,
        Some(Text::Key("send.providers.none_near"))
    );
}

#[test]
fn a_send_goes_to_the_device_by_id_and_ends_once() {
    let (mut send, wire, i18n) = opened();
    send.row_opened(&wire, Role::LocalSend, 0);
    send.line(&peers(1, false, &[("ab", "Clean Lemon")], ""), &i18n, 0);
    let said = send.send(&wire, Role::LocalSend, "ab", &paths(), &i18n);
    let words = "Sending a file.txt to Clean Lemon with LocalSend";
    assert_eq!(said, [Action::Say(words.into(), false)]);
    assert_eq!(
        wire.lines.borrow()[1],
        r#"{"c":"localsend","op":"send","via":"localsend","peer":"ab","name":"Clean Lemon","paths":["/home/gm/a file.txt"],"id":2}"#
    );
    assert_eq!(send.live_sends(), 1);
    let done = r#"{"t":"localsendsent","id":2,"ok":true,"reason":""}"#;
    let said = send.line(done, &i18n, 0);
    assert_eq!(said, [Action::Say("LocalSend finished the transfer.".into(), false)]);
    assert_eq!(send.live_sends(), 0, "a finished send keeps no paths");
    assert!(send.line(done, &i18n, 0).is_empty());
}

#[test]
fn a_failed_taildrop_send_speaks_for_itself() {
    let (mut send, wire, i18n) = opened();
    send.row_opened(&wire, Role::Taildrop, 0);
    send.line(&peers(1, false, &[("n", "phone")], ""), &i18n, 0);
    send.send(&wire, Role::Taildrop, "n", &paths(), &i18n);
    let said = send.line(
        r#"{"t":"localsendsent","via":"taildrop","id":2,"ok":false,"reason":"phone is offline."}"#,
        &i18n,
        0,
    );
    assert_eq!(said, [Action::Say("Taildrop \u{b7} phone is offline.".into(), true)]);
}

#[test]
fn nothing_leaves_for_a_device_the_row_does_not_offer() {
    let (mut send, wire, i18n) = opened();
    send.row_opened(&wire, Role::LocalSend, 0);
    send.line(&peers(1, false, &[("ab", "Clean Lemon")], ""), &i18n, 0);
    let stale = [Action::Say("That menu is out of date. Reopen it.".into(), true)];
    for (role, peer) in [(Role::LocalSend, ""), (Role::LocalSend, "zz"), (Role::Taildrop, "ab")] {
        assert_eq!(send.send(&wire, role, peer, &paths(), &i18n), stale);
    }
    let nothing = [Action::Say("There is nothing to send.".into(), true)];
    assert_eq!(send.send(&wire, Role::LocalSend, "ab", &[], &i18n), nothing);
    assert_eq!(wire.lines.borrow().len(), 1, "only the look was written");
}

#[test]
fn a_dead_backend_ends_looks_and_sends_quietly() {
    let (mut send, wire, i18n) = opened();
    send.row_opened(&wire, Role::LocalSend, 0);
    send.line(&peers(1, false, &[("ab", "Clean Lemon")], ""), &i18n, 0);
    send.send(&wire, Role::LocalSend, "ab", &paths(), &i18n);
    *wire.dead.borrow_mut() = true;
    assert!(send.send(&wire, Role::LocalSend, "ab", &paths(), &i18n).is_empty());
    send.backend_dead();
    assert!(!send.looking(Role::LocalSend));
    assert_eq!(send.live_sends(), 0);
}
