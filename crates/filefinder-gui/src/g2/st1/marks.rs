//! The small drawing pieces every Settings and sheet row shares: a mark, a spaced capital heading, a washed run.
use super::{
    geometry::{Scale, CHECK},
    glyphs,
    seams::Ink,
};
use filefinder::ui_logic_st1::rows::Master;
use gpui::{
    canvas, div, prelude::*, px, App, ClickEvent, Div, FontWeight, HighlightStyle, Hsla,
    MouseButton, SharedString, StyledText, TransformationMatrix, Window,
};
use std::{ops::Range, rc::Rc};

#[cfg(test)]
#[path = "rtl_keycap_match_tests.rs"]
mod rtl_keycap_match_tests;

/// A mark from the boards' path data, drawn as an alpha mask in one ink; a name no board draws keeps its slot empty.
pub fn mark(name: &str, size: f32, ink: Hsla) -> Div {
    let slot = div().flex_none().size(px(size));
    let Some((key, data)) = glyphs::svg(name) else {
        return slot;
    };
    slot.child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                #[cfg(test)]
                let observed = key.clone();
                let _painted = window.paint_svg(
                    bounds,
                    key,
                    Some(data),
                    TransformationMatrix::unit(),
                    ink,
                    cx,
                );
                #[cfg(test)]
                if _painted.is_ok() {
                    super::about_logo_gap64_tests::record(&observed, data, bounds, ink);
                }
            },
        )
        .size_full(),
    )
}

/// Letter spacing GPUI's text lacks: each character in its own box with the gap after it; joining scripts stay one run.
pub fn spaced(text: &str, spacing: f32) -> Div {
    washed(text, None, false, Hsla::default(), spacing)
}

fn spaceable(letter: char) -> bool {
    letter.is_ascii()
        || matches!(letter as u32, 0x00C0..=0x024F | 0x0370..=0x03FF | 0x0400..=0x04FF | 0x1E00..=0x1FFF)
}

/// A label with its typed run (in characters) washed in accent, or bold with no wash inside the highlighted row.
pub fn washed(
    label: &str,
    run: Option<(usize, usize)>,
    lifted: bool,
    wash: Hsla,
    spacing: f32,
) -> Div {
    let (start, end) = run.map_or((0, 0), |(start, length)| (start, start + length));
    let dress = move |piece: Div, inside: bool| match (inside, lifted) {
        (false, _) => piece,
        (true, true) => piece.font_weight(FontWeight::BOLD),
        (true, false) => piece.bg(wash),
    };
    if spacing > 0. && label.chars().all(spaceable) {
        return div()
            .flex()
            .children(label.chars().enumerate().map(|(index, letter)| {
                dress(
                    div()
                        .mr(px(spacing))
                        .child(SharedString::from(letter.to_string())),
                    index >= start && index < end,
                )
            }));
    }
    if run.is_none() {
        return div().child(SharedString::from(label.to_owned()));
    }
    // One shaped line, so a mirrored window moves the label whole and never reorders its pieces.
    div().whitespace_nowrap().child(
        StyledText::new(label.to_owned())
            .with_highlights([highlight(label, start, end, lifted, wash)]),
    )
}

/// The typed run's byte range and its style: bold on the highlighted row, else the accent wash.
fn highlight(
    label: &str,
    start: usize,
    end: usize,
    lifted: bool,
    wash: Hsla,
) -> (Range<usize>, HighlightStyle) {
    let at = |chars: usize| {
        label
            .char_indices()
            .nth(chars)
            .map_or(label.len(), |(byte, _)| byte)
    };
    let style = if lifted {
        HighlightStyle {
            font_weight: Some(FontWeight::BOLD),
            ..HighlightStyle::default()
        }
    } else {
        HighlightStyle {
            background_color: Some(wash),
            ..HighlightStyle::default()
        }
    };
    (at(start)..at(end), style)
}

/// An overlay's ground: sinks hover, presses and the wheel, and a left or right pointer click closes; a keyboard click never does.
pub fn ground<E: StatefulInteractiveElement>(
    element: E,
    close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> E {
    let close = Rc::new(close);
    let aux = Rc::clone(&close);
    element
        .occlude()
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .on_click(move |event, window, cx| {
            if !event.is_keyboard() {
                close(event, window, cx);
            }
        })
        .on_aux_click(move |event, window, cx| {
            if event.is_right_click() {
                aux(event, window, cx);
            }
        })
}

/// A card on that ground keeps its own presses and wheel, so only the ground around it closes.
pub fn card<E: InteractiveElement>(element: E) -> E {
    element
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
}

/// A pill toggle switch, as Spotsie's and Magpie's settings draw one: accent track with the knob right when on,
/// a muted track with the knob left when off, and the knob centred for a group that is partly on.
pub fn check(state: Master, ink: &Ink, _corner: f32, s: Scale) -> Div {
    let height = s.of(CHECK) + 2.;
    let width = height * 1.8;
    let knob = height - 6.;
    let (track, left) = match state {
        Master::All => (ink.accent, width - knob - 3.),
        Master::Some => (ink.accent.opacity(0.55), (width - knob) / 2.),
        _ => (ink.muted_frame.opacity(0.45), 3.),
    };
    div()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .relative()
        .rounded(px(height / 2.))
        .bg(track)
        .child(
            div()
                .absolute()
                .top(px(3.))
                .left(px(left))
                .size(px(knob))
                .rounded(px(knob / 2.))
                .bg(if matches!(state, Master::All | Master::Some) {
                    ink.surface
                } else {
                    ink.foreground.opacity(0.85)
                }),
        )
}
