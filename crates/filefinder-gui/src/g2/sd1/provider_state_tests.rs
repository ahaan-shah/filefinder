// The provider snapshot reads the focused pane's mounted sender through the live IPC endpoint.
use super::*;
use filefinder::{ipc::wire::Request, jsondoc::Json};

pub(super) fn state(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Json {
    let reply = shell.update_in(cx, |shell, window, cx| {
        let (answer, receive) = std::sync::mpsc::sync_channel(1);
        shell.ipc(
            crate::ipc::server::Event::Call {
                request: Request::Call {
                    target: "filefinder".into(),
                    function: "providerState".into(),
                    arguments: vec![],
                },
                answer,
            },
            window,
            cx,
        );
        receive.try_recv().unwrap().reply
    });
    assert_eq!(reply.code, 0, "{reply:?}");
    filefinder::jsondoc::parse(&reply.stdout).unwrap()
}

#[gpui::test]
fn followup_provider_state_reports_selection_identity_and_idle_services(cx: &mut TestAppContext) {
    let (backend, _lines) = Backend::test_lines();
    let (shell, cx) = cx.add_window_view(|_, cx| {
        let mut shell = shell_with(backend, cx);
        let host = shell.panes[0].as_mut().unwrap();
        host.selected = vec![0, 99999];
        let mut rows = host.pane.held.rows.clone();
        rows[0].name = "a.txt".into();
        host.pane.held = Rc::new(crate::list::pane::Held {
            rows,
            ..*host.pane.held
        });
        shell
    });
    let value = state(&shell, cx);
    assert_eq!(
        value.get("formatsRequests").and_then(Json::as_f64),
        Some(0.)
    );
    assert_eq!(value.get("refreshing").and_then(Json::as_bool), Some(false));
    assert_eq!(
        value.get("pendingActivation").and_then(Json::as_bool),
        Some(false)
    );
    assert_eq!(
        value.get("cursorPath").and_then(Json::as_str),
        Some("/files/a.txt")
    );
    let paths = value.get("selectedPaths").unwrap().as_array().unwrap();
    assert_eq!(paths[0].as_str(), Some("/files/a.txt"));
    assert_eq!(paths[1], Json::Null);
}

#[gpui::test]
fn followup_provider_state_tracks_formats_and_keeps_panes_separate(cx: &mut TestAppContext) {
    let (backend, mut lines) = Backend::test_lines();
    let (other, _right_lines) = Backend::test_lines();
    let (shell, cx) = cx.add_window_view(|_, cx| {
        let mut shell = shell_with(backend, cx);
        shell.panes[1] = Some(right(&shell, other));
        shell
    });
    shell.update_in(cx, |shell, window, cx| {
        shell.open_menu(0, Some(0), (10., 10.), window, cx)
    });
    let asked = with(&drain(&mut lines), "\"c\":\"formats\"");
    let id = filefinder::json::field_usize(&asked[0], "id").unwrap() as u64;
    let waiting = state(&shell, cx);
    assert_eq!(
        waiting.get("formatsRequests").and_then(Json::as_f64),
        Some(1.)
    );
    assert_eq!(
        waiting.get("refreshing").and_then(Json::as_bool),
        Some(true)
    );
    feed(&shell, cx, 0, &facts(id + 99));
    assert_eq!(
        state(&shell, cx).get("refreshing").and_then(Json::as_bool),
        Some(true)
    );
    feed(&shell, cx, 0, &facts(id));
    let answered = state(&shell, cx);
    assert_eq!(
        answered.get("refreshing").and_then(Json::as_bool),
        Some(false)
    );
    assert!(answered.get("facts").unwrap().get("localsend").is_some());
    shell.update_in(cx, |shell, _, _| shell.focus_side = 1);
    let other = state(&shell, cx);
    assert_eq!(
        other.get("formatsRequests").and_then(Json::as_f64),
        Some(0.)
    );
    assert!(other.get("facts").unwrap().get("localsend").is_none());
    shell.update_in(cx, |shell, _, _| shell.focus_side = 0);
    shell.update_in(cx, |shell, window, cx| {
        shell.open_menu(0, Some(0), (10., 10.), window, cx)
    });
    assert_eq!(
        state(&shell, cx)
            .get("formatsRequests")
            .and_then(Json::as_f64),
        Some(2.)
    );
}

#[gpui::test]
fn followup_provider_state_counts_other_formats_and_distinguishes_menu_focus(
    cx: &mut TestAppContext,
) {
    let (backend, _lines) = Backend::test_lines();
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let shell = shell_with(backend, cx);
        window.focus(&shell.focus, cx);
        shell
    });
    shell.update_in(cx, |shell, _, _| {
        shell.panes[0]
            .as_ref()
            .unwrap()
            .backend
            .as_ref()
            .unwrap()
            .line(r#"{"c":"formats","id":42}"#.into())
            .unwrap();
    });
    let list = state(&shell, cx);
    assert_eq!(list.get("formatsRequests").and_then(Json::as_f64), Some(1.));
    assert_eq!(list.get("listFocus").and_then(Json::as_bool), Some(true));
    assert_eq!(list.get("menuFocus").and_then(Json::as_bool), Some(false));
    shell.update_in(cx, |shell, window, cx| {
        shell.open_menu(0, Some(0), (10., 10.), window, cx)
    });
    let waiting = state(&shell, cx);
    assert_eq!(
        waiting.get("listFocus").and_then(Json::as_bool),
        Some(false)
    );
    assert_eq!(
        waiting.get("menuFocus").and_then(Json::as_bool),
        Some(false)
    );
    let id = shell.read_with(cx, |shell, _| shell.menu.captured.as_ref().unwrap().id);
    feed(
        &shell,
        cx,
        0,
        &format!(r#"{{"t":"menuaction","id":{id},"op":"snapshot","ok":true,"kinds":[32768]}}"#),
    );
    feed(
        &shell,
        cx,
        0,
        &format!(
            r#"{{"t":"menuaction","id":{id},"op":"applications","ok":true,"applications":[]}}"#
        ),
    );
    let menu = state(&shell, cx);
    assert_eq!(menu.get("formatsRequests").and_then(Json::as_f64), Some(2.));
    assert_eq!(menu.get("listFocus").and_then(Json::as_bool), Some(false));
    assert_eq!(menu.get("menuFocus").and_then(Json::as_bool), Some(true));
}

