//! The one thing a background update asks for: a restart, as a pill above the footer's right end.
use crate::{list::Palette, palette::Theme, state::Shell, update};
use gpui::{
    deferred, div, prelude::*, px, AnyElement, Context, MouseButton, SharedString, Window,
};

// Clear of the footer's disk facts, and of a window's rounded corner.
const ABOVE_FOOTER: f32 = 38.;
const FROM_EDGE: f32 = 14.;

impl Shell {
    pub(crate) fn update_layer(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let version = update::ready(cx)?;
        let catalog = &self.locale.catalog;
        let theme = cx.try_global::<Theme>().copied().unwrap_or_default();
        let palette = Palette::inherited(&window.text_style(), theme);
        let caption = self.active_typeface().caption;
        let pill = div()
            .id("update-restart")
            .debug_selector(|| "update-restart".into())
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .py(px(6.))
            .rounded(px(9.))
            .bg(palette.background)
            .border_1()
            .border_color(palette.accent_frame)
            .shadow_md()
            .text_size(caption)
            .text_color(palette.foreground)
            .cursor_pointer()
            .child(SharedString::from(catalog.tr_args("update.ready", &[&version])))
            .child(
                div()
                    .text_color(palette.accent)
                    .child(SharedString::from(catalog.tr("update.restart"))),
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|shell, _, _, cx| {
                shell.restart_for_update(cx);
            }));
        Some(
            deferred(
                div()
                    .absolute()
                    .bottom(px(ABOVE_FOOTER))
                    .right(px(FROM_EDGE))
                    .child(pill),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    /// Opens the installed version in this window's folder and quits; false when nothing waits.
    pub(crate) fn restart_for_update(&mut self, cx: &mut Context<Self>) -> bool {
        if update::ready(cx).is_none() {
            return false;
        }
        let folder = self.panes[self.focus_side]
            .as_ref()
            .map(|host| host.path.clone())
            .unwrap_or_default();
        if let Err(error) = update::relaunch(&folder) {
            eprintln!("filefinder: restart failed: {error}");
            return false;
        }
        cx.quit();
        true
    }
}
