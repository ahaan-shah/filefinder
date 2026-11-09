//! Backends that outlive their closed window.
//!
//! A close request removes the window at once (one Super+C, no visible wait), while each backend
//! still finishes the work it accepted before quit. The process stays up until every such drain has
//! signalled, then quits if no window is left.
use gpui::{App, Global};

#[derive(Default)]
struct Lingering(usize);

impl Global for Lingering {}

/// Keeps the process alive until every receiver signals (or its backend thread ends).
pub fn hold(drains: Vec<async_channel::Receiver<()>>, cx: &mut App) {
    if drains.is_empty() {
        return;
    }
    cx.default_global::<Lingering>().0 += 1;
    cx.spawn(async move |cx| {
        for drain in drains {
            let _ = drain.recv().await;
        }
        let _ = cx.update(|cx| {
            let left = {
                let lingering = cx.default_global::<Lingering>();
                lingering.0 = lingering.0.saturating_sub(1);
                lingering.0
            };
            if left == 0 && cx.windows().is_empty() {
                cx.quit();
            }
        });
    })
    .detach();
}

/// True while a closed window's backends are still draining.
pub fn pending(cx: &App) -> bool {
    cx.try_global::<Lingering>().is_some_and(|lingering| lingering.0 > 0)
}
