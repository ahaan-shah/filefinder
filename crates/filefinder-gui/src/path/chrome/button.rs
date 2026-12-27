//! The toolbar button owns pointer capture, its sized mark and its focus frame.
use super::{ChromeView, Sizes, ACTIONS, GLYPHS};
use crate::path::mark::{mark_ink, mark_sized};
use gpui::{canvas, div, prelude::*, px, Context, MouseButton};

impl ChromeView {
    pub(super) fn button(
        &self,
        sizes: Sizes,
        index: usize,
        enabled: bool,
        resting: gpui::Hsla,
        foreground: gpui::Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let frame = self.frame.clone();
        let glyph = GLYPHS[index];
        {
            let mut frame = frame.borrow_mut();
            frame.controls[index].visible = true;
            frame.controls[index].enabled = enabled;
        }
        let focused = self.frame.borrow().controls[index].focused && enabled;
        let ink = mark_ink(enabled, focused, resting, foreground);
        let hoverable = self.inputs.live;
        let (hovered, pressed) = {
            let frame = self.frame.borrow();
            (frame.controls[index].hovered, frame.controls[index].pressed)
        };
        let live = enabled && hoverable;
        let wash = match (enabled, hovered, pressed) {
            (true, _, true) => 0.16,
            (true, true, _) => 0.08,
            _ => 0.,
        };
        let wash = self
            .phases
            .at(&index.to_string(), wash, crate::glide::GLOW_MS, cx)
            .clamp(0., 1.);
        div()
            .id(("chrome-button", index))
            .w(px(sizes.slot))
            .h(px(sizes.band))
            .flex_none()
            .cursor_pointer()
            .relative()
            .flex()
            .justify_center()
            .track_focus(&self.focus[index])
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
                let mut frame = view.frame.borrow_mut();
                let control = &mut frame.controls[index];
                control.pointer_over = *hovered;
                control.hovered = control.pointer_over && view.inputs.live;
                let down = control.pointer_down && control.hovered && control.enabled;
                cx.notify();
                if control.pressed != down {
                    control.set_pressed(down, cx.background_executor().now(), cx.reduce_motion());
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                    if live && view.inputs.live {
                        let mut frame = view.frame.borrow_mut();
                        let control = &mut frame.controls[index];
                        control.pointer_down = true;
                        control.press_origin = Some(event.position);
                        control.press_at = Some(cx.background_executor().now());
                        control.set_pressed(
                            true,
                            cx.background_executor().now(),
                            cx.reduce_motion(),
                        );
                        drop(frame);
                        cx.notify();
                    }
                    cx.stop_propagation();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |view, event: &gpui::MouseUpEvent, _, cx| {
                    let mut frame = view.frame.borrow_mut();
                    let control = &mut frame.controls[index];
                    let activate = live
                        && view.inputs.live
                        && control.pointer_down
                        && super::super::tap::within_threshold(
                            control.press_origin,
                            event.position,
                        )
                        && super::super::tap::short_press(
                            control.press_at,
                            cx.background_executor().now(),
                        )
                        && control.pressed
                        && control
                            .bounds
                            .is_some_and(|bounds| bounds.contains(&event.position));
                    control.pointer_down = false;
                    control.set_pressed(false, cx.background_executor().now(), cx.reduce_motion());
                    drop(frame);
                    cx.notify();
                    if activate {
                        cx.emit(ACTIONS[index]);
                    }
                    cx.stop_propagation();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(move |view, _, _, cx| {
                    let mut frame = view.frame.borrow_mut();
                    let control = &mut frame.controls[index];
                    if control.pointer_down {
                        control.pointer_down = false;
                        control.set_pressed(
                            false,
                            cx.background_executor().now(),
                            cx.reduce_motion(),
                        );
                        cx.notify();
                    }
                }),
            )
            // Spotsie's round icon buttons: a soft disc behind the mark on hover, firmer while pressed.
            .when(wash > 0., |button| {
                let disc = (sizes.ring + 6.).min(sizes.band);
                button.child(
                    div()
                        .absolute()
                        .left(px(((sizes.slot - disc) / 2.).round()))
                        .top(px(((sizes.inner() - disc) / 2.).round()))
                        .size(px(disc))
                        .rounded(px(disc / 2.))
                        .bg(foreground.opacity(wash)),
                )
            })
            .child(
                div()
                    .h(px(sizes.inner()))
                    .flex()
                    .items_center()
                    .child(mark_sized(
                        glyph,
                        sizes.mark,
                        ink,
                        self.frame.clone(),
                        index,
                    )),
            )
            .child(
                canvas(
                    move |bounds, _, _| frame.borrow_mut().controls[index].bounds = Some(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .when(focused, |button| {
                button.child(
                    div()
                        .absolute()
                        .left(px(((sizes.slot - sizes.ring) / 2.).round()))
                        .top(px(((sizes.inner() - sizes.ring) / 2.).round()))
                        .size(px(sizes.ring))
                        .rounded(px(if sizes.slot >= sizes.band { sizes.ring / 2. } else { self.inputs.corner / 2. }))
                        .border_1()
                        .border_color(foreground),
                )
            })
    }
}
