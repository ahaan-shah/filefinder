use super::*;
use crate::g2::sd1::seams::Wire;
use filefinder::ui_logic_sd1::providers::{Facts, Role, Tool};

struct Pipe;
impl Wire for Pipe {
    fn send(&self, _: String) -> bool {
        true
    }
}

fn both() -> Facts {
    let tool = Tool {
        installed: true,
        ..Tool::default()
    };
    Facts {
        localsend: tool.clone(),
        taildrop: tool,
    }
}

// The backend answered that both ways of sending are here, and one look for LocalSend devices has ended.
fn ready_builtins(fixture: &Fixture, cx: &mut TestAppContext) {
    update(cx, fixture.handle, |shell, window, cx| {
        let states = shell.declared_provider_states();
        let sender = &mut shell.menu.providers.sides[0];
        sender.menu_opened(&both(), Some(&states), &[]);
        sender.row_opened(&Pipe, Role::LocalSend, 0);
        sender.line(r#"{"t":"localsendpeers","id":1,"looking":false,"peers":[{"id":"ab","name":"Receiver","address":"10.0.0.2"}],"reason":""}"#, &shell.locale.catalog, 0);
        shell.provider_refresh(window, cx);
    });
}

fn asked(fixture: &mut Fixture, op: &str) -> Vec<Json> {
    let mut lines = fixture.drain();
    lines.retain(|r| {
        r.get("c").and_then(Json::as_str) == Some("localsend")
            && r.get("op").and_then(Json::as_str) == Some(op)
    });
    lines
}

#[gpui::test]
fn plugin_menu_runtime_builtins_use_declared_targets_and_localsend_receives_the_marked_files(
    cx: &mut TestAppContext,
) {
    let root = scratch();
    let (plugin, runtime) = plugin("checksums", &root);
    let mut fixture = open(cx, root.clone(), plugin);
    fixture.menu(cx, 1, vec![0]);
    ready_builtins(&fixture, cx);
    let entries = fixture.entries(cx);
    for row in ["localsend", "taildrop"] {
        assert!(entries.iter().any(|r| r.id == row && !r.disabled), "{row}");
    }
    let validate = fixture.choose(cx, "localsend", "ab").unwrap();
    fixture.validated(cx, &validate, &[root.join("notes.txt")]);
    let sent = asked(&mut fixture, "send");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].get("peer").and_then(Json::as_str), Some("ab"));
    assert_eq!(
        sent[0].get("paths"),
        Some(&Json::Arr(vec![Json::Str(
            root.join("notes.txt").to_string_lossy().into()
        )]))
    );
    for (id, row) in [
        ("filefinder.localsend", "localsend"),
        ("filefinder.tailscale", "taildrop"),
    ] {
        fixture.menu(cx, 0, vec![0]);
        ready_builtins(&fixture, cx);
        update(cx, fixture.handle, |shell, window, cx| {
            shell
                .menu
                .plugin_runtime
                .plugins
                .iter_mut()
                .find(|p| p.manifest.id == id)
                .unwrap()
                .enabled = false;
            shell.plugin_provider_states();
            shell.provider_refresh(window, cx);
        });
        assert!(
            !fixture.entries(cx).iter().any(|r| r.id == row),
            "disabled {id} contributes no row"
        );
        assert!(fixture
            .entries(cx)
            .windows(2)
            .all(|pair| !pair[0].separator || !pair[1].separator));
        update(cx, fixture.handle, |shell, window, cx| {
            let plugin = shell
                .menu
                .plugin_runtime
                .plugins
                .iter_mut()
                .find(|p| p.manifest.id == id)
                .unwrap();
            plugin.enabled = true;
            plugin.failure = Some(manifest::Invalid::new("start", "failed"));
            shell.plugin_provider_states();
            shell.provider_refresh(window, cx);
        });
        assert!(
            !fixture.entries(cx).iter().any(|r| r.id == row),
            "failed {id} contributes no row"
        );
    }
    runtime.shutdown();
}

// Moves the pointer onto a row of the open menu, as the mouse does.
fn point_at(fixture: &Fixture, cx: &mut TestAppContext, action: &str) {
    update(cx, fixture.handle, |shell, window, cx| {
        let list = shell.panes[0].as_ref().unwrap().list.clone();
        let list = list.borrow();
        let env = shell.menu_env(&list.typeface);
        let mut menu = shell.menu.menu.borrow_mut();
        let card = menu.card.as_ref().unwrap();
        let row = card.entries.iter().position(|row| row.action == action);
        let x = card.frame.x + card.frame.w / 2.;
        let y = (0..card.frame.h as usize)
            .map(|down| card.frame.y + down as f32)
            .find(|y| card.row_at(x, *y) == row)
            .unwrap();
        let outcome = menu.hover(x, y, &env, window);
        drop(menu);
        drop(list);
        shell.menu_outcome(outcome, window, cx);
    });
}

// Moving down the menu past the send rows must put nothing on the network; stopping on one must.
#[gpui::test]
fn devices_are_looked_for_only_once_the_pointer_rests_on_a_send_row(cx: &mut TestAppContext) {
    let root = scratch();
    let (plugin, runtime) = plugin("checksums", &root);
    let mut fixture = open(cx, root, plugin);
    fixture.menu(cx, 0, vec![0]);
    update(cx, fixture.handle, |shell, window, cx| {
        let states = shell.declared_provider_states();
        shell.menu.providers.sides[0].menu_opened(&both(), Some(&states), &[]);
        shell.provider_refresh(window, cx);
    });
    assert!(asked(&mut fixture, "peers").is_empty(), "an open menu");
    point_at(&fixture, cx, "taildrop");
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(100));
    point_at(&fixture, cx, "localsend");
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    assert!(asked(&mut fixture, "peers").is_empty(), "passing over a row");
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    let looks = asked(&mut fixture, "peers");
    assert_eq!(looks.len(), 1, "resting on one row looks once");
    assert_eq!(looks[0].get("via").and_then(Json::as_str), Some("localsend"));
    runtime.shutdown();
}

#[gpui::test]
fn a_send_row_with_nobody_near_says_so_in_its_flyout_and_keeps_the_menu_s_width(
    cx: &mut TestAppContext,
) {
    let root = scratch();
    let (plugin, runtime) = plugin("checksums", &root);
    let mut fixture = open(cx, root, plugin);
    fixture.menu(cx, 0, vec![0]);
    ready_builtins(&fixture, cx);
    let widths = |fixture: &Fixture, cx: &mut TestAppContext| {
        update(cx, fixture.handle, |shell, _, _| {
            let menu = shell.menu.menu.borrow();
            let card = menu.card.as_ref().unwrap();
            card.entries
                .iter()
                .zip(&card.built.lines)
                .filter(|(row, _)| row.brand.is_some())
                .map(|(row, line)| (row.id.to_string(), line.wanted, line.word.is_some()))
                .collect::<Vec<_>>()
        })
    };
    let before = widths(&fixture, cx);
    assert_eq!(before.len(), 2, "the menu draws both send rows");
    update(cx, fixture.handle, |shell, window, cx| {
        let sender = &mut shell.menu.providers.sides[0];
        assert!(sender.row_opened(&Pipe, Role::LocalSend, 20_000));
        sender.line(
            r#"{"t":"localsendpeers","id":2,"looking":false,"peers":[],"reason":""}"#,
            &shell.locale.catalog,
            20_100,
        );
        shell.provider_refresh(window, cx);
    });
    assert_eq!(widths(&fixture, cx), before);
    let entries = fixture.entries(cx);
    let row = entries.iter().find(|r| r.id == "localsend").unwrap();
    let inside = row.submenu.as_ref().unwrap();
    assert!(!row.disabled, "the row still opens");
    assert_eq!(inside.len(), 1);
    assert!(inside[0].disabled, "the note cannot be picked");
    runtime.shutdown();
}
