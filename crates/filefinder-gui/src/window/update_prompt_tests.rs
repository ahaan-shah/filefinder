//! The background update's only question: a Restart pill once a newer version is installed, and nothing before.
use super::{frame, marks, open, shell};
use crate::{backend::Backend, update::Update};
use gpui::AppContext;

#[gpui::test]
fn the_restart_pill_shows_only_once_an_update_is_installed(cx: &mut gpui::TestAppContext) {
    let (backend, _requests) = Backend::test_lines();
    let handle = open(cx, backend);
    frame(cx, handle);
    assert!(
        marks(cx, handle, "update-restart").is_none(),
        "no update waits, so nothing asks for a restart"
    );
    shell(cx, handle, |shell, _, cx| {
        // Nothing waits, so the action refuses rather than quitting the window.
        assert!(!shell.restart_for_update(cx));
        cx.set_global(Update {
            ready: Some("9.9.9".into()),
        });
    });
    frame(cx, handle);
    let pill = marks(cx, handle, "update-restart").expect("an installed update asks for a restart");
    let window = cx
        .update_window(handle.into(), |_, window, _| window.viewport_size())
        .expect("the window is open");
    assert!(
        pill.right() <= window.width && pill.bottom() <= window.height,
        "the pill sits inside the window: {pill:?} in {window:?}"
    );
    assert!(
        pill.size.width > gpui::px(40.) && pill.size.height > gpui::px(10.),
        "the pill has room for its words: {pill:?}"
    );
}
