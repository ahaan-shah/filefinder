//! A folder in the preview pane: its first names, asked of the backend as a peek, which never walks a dead mount in this process.
use super::*;
use crate::{
    columns::peeks::{PeekRow, Peeked},
    g2::pv1::{bar, glyph::Glyph},
    list::Palette,
};
use filefinder::json::escape;
use gpui::{div, prelude::*, px, IntoElement};

/// The names one preview asks for. No other client asks for this many, so the count tells this pane's answer from theirs.
const NAMES: usize = 197;
const LINE: f32 = 26.;

/// What the folder answered: its first names, or the refusal that kept them back.
#[derive(Clone, Debug)]
pub(crate) struct Inside {
    rows: Rc<[PeekRow]>,
    total: usize,
    denied: bool,
}

impl Inside {
    pub(crate) fn total(&self) -> Option<usize> {
        (!self.denied).then_some(self.total)
    }
}

pub(super) fn ask(path: &str, hidden: bool) -> String {
    format!(
        r#"{{"c":"peek","path":"{}","first":{NAMES},"hidden":{hidden},"hiddenLast":false}}"#,
        escape(path)
    )
}

impl SelectionPreview {
    /// A peek answer for the waiting folder; the line still goes on to whoever else asked for one.
    pub(crate) fn peeked(&mut self, document: &Json, cx: &mut Context<Self>) {
        let Some(frame) = self.pending.as_mut().filter(|f| f.kind == Kind::Folder) else {
            return;
        };
        let Some(Ok(reply)) = Peeked::from_json(document) else {
            return;
        };
        if reply.first != NAMES || reply.hidden != self.hidden || reply.path != frame.subject.path()
        {
            return;
        }
        frame.inside = Some(Inside {
            total: reply.total.max(reply.rows.len()),
            denied: reply.denied.is_some(),
            rows: reply.rows,
        });
        cx.notify();
    }

    pub(super) fn folder_view(&self, inside: &Inside, height: f32, roles: &Palette) -> gpui::Div {
        let note = |text: String| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(roles.muted)
                .child(text)
        };
        if inside.denied {
            return note(self.catalog.tr("pane.locked"));
        }
        if inside.rows.is_empty() {
            return note(self.catalog.tr("folder.empty"));
        }
        let line = (LINE * f32::from(self.face.base) / 14.).round();
        let pad = 8.;
        let fits = (((height - 2. * pad) / line).floor() as usize).max(1);
        let shown = if inside.total > fits {
            fits.saturating_sub(1).max(1)
        } else {
            inside.total
        }
        .min(inside.rows.len());
        let mark = (line * 0.62).round();
        let row = || {
            div()
                .h(px(line))
                .w_full()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(6.))
        };
        let rest = inside.total - shown;
        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(pad))
            .children(inside.rows.iter().take(shown).map(|entry| {
                let ink = if entry.dir {
                    roles.accent
                } else {
                    roles.metadata
                };
                row()
                    .child(bar::mark(Glyph::kind(&entry.icon, 0), mark, ink))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(entry.name.clone()),
                    )
                    .into_any_element()
            }))
            .children((rest > 0).then(|| {
                row()
                    .text_color(roles.muted)
                    .child(self.catalog.trn("preview.more", rest as i64))
            }))
    }
}
