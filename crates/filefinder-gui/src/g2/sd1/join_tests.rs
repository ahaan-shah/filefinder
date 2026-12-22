//! The provider join through the live window: two pane backends with overlapping request ids.
use crate::{
    backend::{Backend, Event as BackendEvent},
    g2::{
        mn1::join::{Captured, Chosen},
        sd1::seams::Wire,
    },
    state::{tests::shell_with, Shell},
    window::pane::PaneHost,
};
use filefinder::protocol::{Reply, RowFacts};
use filefinder::ui_logic_sd1::providers::Role;
use gpui::{Entity, TestAppContext, VisualTestContext};
use std::{cell::Cell, rc::Rc};

#[path = "provider_state_tests.rs"]
mod state_tests;

fn right(shell: &Shell, backend: Backend) -> PaneHost {
    let mut host = PaneHost::new("/right".into(), None, 620., &shell.locale);
    host.backend = Some(backend);
    host.pane
        .receive(Reply::Listed {
            path: "/right".into(),
            total: 8,
        })
        .unwrap();
    host.pane
        .receive(Reply::Rows {
            start: 0,
            rows: vec![RowFacts::default(); 8],
            listing: 2,
        })
        .unwrap();
    host
}

fn drain(receive: &mut impl FnMut() -> Option<String>) -> Vec<String> {
    std::iter::from_fn(receive).collect()
}

fn with(lines: &[String], needle: &str) -> Vec<String> {
    lines
        .iter()
        .filter(|line| line.contains(needle))
        .cloned()
        .collect()
}

fn facts(id: u64) -> String {
    format!(
        r#"{{"t":"formats","id":{id},"archive":[],"providers":{{"localsend":{{"installed":true,"command":"","reason":""}},"taildrop":{{"installed":false,"command":"","reason":"Tailscale is not installed."}}}}}}"#
    )
}

fn peers(id: u64, name: &str) -> String {
    format!(
        r#"{{"t":"localsendpeers","via":"localsend","id":{id},"looking":false,"peers":[{{"id":"id of {name}","name":"{name}","address":"10.0.0.2"}}],"reason":""}}"#
    )
}

fn feed(shell: &Entity<Shell>, cx: &mut VisualTestContext, side: usize, line: &str) {
    shell.update_in(cx, |shell, window, cx| {
        shell.receive(side, BackendEvent::Producer(line.into()), window, cx)
    });
}

// Opens the file menu on one side and answers its facts ask; returns the menu's capture.
fn open(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    side: usize,
    receive: &mut impl FnMut() -> Option<String>,
) -> Captured {
    shell.update_in(cx, |shell, window, cx| {
        shell.follow_plugins(window, cx);
        let host = shell.plugins.host.clone().unwrap();
        host.update(cx, |host, _| {
            if host.plugins.is_empty() {
                host.plugins = filefinder::ui_logic_st2::builtin::manifests()
                    .into_iter()
                    .map(|(manifest, enabled)| filefinder::ui_logic_st2::wire::Plugin {
                        manifest,
                        enabled,
                        source: filefinder::ui_logic_st2::wire::Source::Builtin,
                        failure: None,
                        mark_path: String::new(),
                        settings: Vec::new(),
                    })
                    .collect();
            }
        });
        shell.open_menu(side, Some(0), (10., 10.), window, cx)
    });
    let asked = with(&drain(receive), "\"c\":\"formats\"");
    assert_eq!(
        asked.len(),
        1,
        "a file menu asks its own backend for the providers facts once"
    );
    let id = filefinder::json::field_usize(&asked[0], "id").unwrap() as u64;
    let captured = shell
        .read_with(cx, |shell, _| shell.menu.captured.clone())
        .expect("menu captured");
    assert_eq!((captured.side, captured.id), (side, id));
    // A facts answer for another menu is not this one's and starts nothing.
    feed(shell, cx, side, &facts(id + 99));
    assert!(
        with(&drain(receive), "\"c\":\"localsend\"").is_empty(),
        "a stale facts reply started discovery"
    );
    feed(shell, cx, side, &facts(id));
    assert!(
        with(&drain(receive), "\"op\":\"peers\"").is_empty(),
        "an open menu alone looks for no device"
    );
    captured
}

struct Pane<'a>(Option<&'a Backend>);
impl Wire for Pane<'_> {
    fn send(&self, line: String) -> bool {
        self.0.is_some_and(|backend| backend.line(line).is_ok())
    }
}

// The pause over the row has passed: that side's backend is asked for its LocalSend devices.
fn look(shell: &Entity<Shell>, cx: &mut VisualTestContext, side: usize) -> bool {
    shell.update_in(cx, |shell, _, _| {
        let pane = Pane(shell.panes[side].as_ref().and_then(|host| host.backend.as_ref()));
        shell.menu.providers.sides[side].row_opened(&pane, Role::LocalSend, 0)
    })
}

const LOOK: &str = r#"{"c":"localsend","op":"peers","via":"localsend","id":1}"#;

fn peer_names(shell: &Entity<Shell>, cx: &mut VisualTestContext, side: usize) -> Vec<String> {
    shell.read_with(cx, |shell, _| {
        shell.menu.providers.sides[side]
            .peers_for(Role::LocalSend)
            .iter()
            .map(|peer| peer.label.clone())
            .collect()
    })
}

#[gpui::test]
fn m9_integ_two_provider_backends_cannot_consume_each_others_reply(cx: &mut TestAppContext) {
    let (left, mut left_lines) = Backend::test_lines();
    let (other, mut right_lines) = Backend::test_lines();
    let (shell, cx) = cx.add_window_view(|_, cx| {
        let mut shell = shell_with(left, cx);
        shell.panes[1] = Some(right(&shell, other));
        shell
    });
    let first = open(&shell, cx, 0, &mut left_lines);
    assert!(look(&shell, cx, 0));
    assert_eq!(with(&drain(&mut left_lines), "\"op\":\"peers\""), [LOOK]);
    open(&shell, cx, 1, &mut right_lines);
    assert!(look(&shell, cx, 1));
    // Each backend numbers its own requests, so both looks carry id 1.
    assert_eq!(with(&drain(&mut right_lines), "\"op\":\"peers\""), [LOOK]);
    assert!(
        drain(&mut left_lines)
            .iter()
            .all(|line| !line.contains("localsend")),
        "side 1's ask reached side 0"
    );

    feed(&shell, cx, 1, &peers(1, "Phone B"));
    assert_eq!(peer_names(&shell, cx, 1), vec!["Phone B".to_string()]);
    assert!(
        peer_names(&shell, cx, 0).is_empty(),
        "side 1's reply landed in side 0's sender"
    );
    assert!(shell.read_with(cx, |shell, _| shell.menu.providers.sides[0]
        .looking(Role::LocalSend)));
    feed(&shell, cx, 0, &peers(1, "Phone A"));
    assert_eq!(peer_names(&shell, cx, 0), vec!["Phone A".to_string()]);
    assert_eq!(peer_names(&shell, cx, 1), vec!["Phone B".to_string()]);
    // A replayed answer after the ask closed changes nothing.
    feed(&shell, cx, 0, &peers(1, "Ghost"));
    assert_eq!(peer_names(&shell, cx, 0), vec!["Phone A".to_string()]);

    // The checked LocalSend row on side 0 writes its send on side 0's pipe only.
    let claimed = Rc::new(Cell::new(false));
    let chosen = Chosen {
        captured: Captured {
            ready: true,
            ..first
        },
        action: "localsend".into(),
        leaf: "id of Phone A".into(),
        paths: vec!["/files/a.txt".into()],
        claimed: Rc::clone(&claimed),
    };
    shell.update_in(cx, |_, _, cx| cx.emit(chosen));
    cx.run_until_parked();
    assert!(claimed.get(), "the provider join claims its row");
    let sent = with(&drain(&mut left_lines), "\"op\":\"send\"");
    assert_eq!(
        sent,
        [r#"{"c":"localsend","op":"send","via":"localsend","peer":"id of Phone A","name":"Phone A","paths":["/files/a.txt"],"id":2}"#]
    );
    assert!(with(&drain(&mut right_lines), "\"op\":\"send\"").is_empty());
    let live = |shell: &Entity<Shell>, cx: &mut VisualTestContext, side: usize| {
        shell.read_with(cx, |shell, _| shell.menu.providers.sides[side].live_sends())
    };
    assert_eq!(live(&shell, cx, 0), 1);
    // Side 1's verdict for the same id never ends side 0's send.
    feed(
        &shell,
        cx,
        1,
        r#"{"t":"localsendsent","id":2,"ok":true,"reason":""}"#,
    );
    assert_eq!(
        live(&shell, cx, 0),
        1,
        "side 1's verdict ended side 0's send"
    );
    // Side 1's backend dying loses nothing on side 0.
    shell.update_in(cx, |shell, window, cx| {
        shell.receive(1, BackendEvent::Drained, window, cx)
    });
    assert_eq!(live(&shell, cx, 0), 1);
    feed(
        &shell,
        cx,
        0,
        r#"{"t":"localsendsent","id":2,"ok":true,"reason":""}"#,
    );
    assert_eq!(live(&shell, cx, 0), 0, "the matching verdict ends the send");
    feed(
        &shell,
        cx,
        0,
        r#"{"t":"localsendsent","id":2,"ok":false,"reason":"late"}"#,
    );
    assert_eq!(live(&shell, cx, 0), 0);
}

#[gpui::test]
fn provider_rows_reach_the_menu_only_while_installed_and_their_plugin_is_on(
    cx: &mut TestAppContext,
) {
    let (left, mut lines) = Backend::test_lines();
    let (shell, cx) = cx.add_window_view(|_, cx| shell_with(left, cx));
    open(&shell, cx, 0, &mut lines);
    look(&shell, cx, 0);
    feed(&shell, cx, 0, &peers(1, "Phone A"));
    let context = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| {
            let mut context = filefinder::ui_logic_mn1::build::Context::default();
            shell.provider_context(0, "/files", &mut context);
            context
        })
    };
    let shown = context(&shell, cx);
    let localsend = shown.localsend.expect("LocalSend is on");
    assert_eq!((localsend.peers.len(), localsend.note), (1, None));
    assert!(shown.taildrop.is_none(), "Tailscale is not on this machine");
    // The st2 switch off in ui.json hides the row at the next open.
    shell.update_in(cx, |shell, _, _| {
        shell.launch.settings.data =
            filefinder::jsondoc::parse(r#"{"plugins":{"filefinder.localsend":{"enabled":false}}}"#).unwrap();
    });
    open(&shell, cx, 0, &mut lines);
    assert!(context(&shell, cx).localsend.is_none());
    assert!(!look(&shell, cx, 0), "a hidden row looks for nothing");
}
