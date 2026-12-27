//! The window's shared motion: popups that fade in and out, and controls whose states flow into each other.
use crate::{
    glide::Glide,
    reveal::{Frame, Reveal},
};
use gpui::{div, prelude::*, AnyElement, AnyView, App, Hsla, Rgba, Window};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

/// Whether motion lands at once: under reduced motion, and in unit tests, which read a frame as it rests.
pub(crate) fn still(cx: &App) -> bool {
    cfg!(test) || cx.reduce_motion()
}

/// One ink on its way to another; the ends are the inks themselves.
pub(crate) fn mix(from: Hsla, to: Hsla, share: f32) -> Hsla {
    if share <= 0. {
        return from;
    }
    if share >= 1. {
        return to;
    }
    let (a, b) = (Rgba::from(from), Rgba::from(to));
    let alpha = a.a + (b.a - a.a) * share;
    // Weighted by alpha, so a clear ink lends no colour of its own.
    let blend = |x: f32, y: f32| {
        if alpha <= 0. {
            0.
        } else {
            (x * a.a * (1. - share) + y * b.a * share) / alpha
        }
    };
    Rgba {
        r: blend(a.r, b.r),
        g: blend(a.g, b.g),
        b: blend(a.b, b.b),
        a: alpha,
    }
    .into()
}

/// A whole-window layer at this frame of its fade; one on its way out takes no pointer for its controls.
pub(crate) fn veil(layer: impl IntoElement, frame: Frame, leaving: bool) -> AnyElement {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .opacity(frame.opacity)
        .child(layer)
        .when(leaving, |veil| {
            veil.child(div().absolute().top_0().left_0().size_full().occlude())
        })
        .into_any_element()
}

/// Samples a fade for this frame and asks for the next one while it runs.
pub(crate) fn sample(reveal: &mut Reveal, shown: bool, window: &mut Window, cx: &App) -> Frame {
    let frame = reveal.sample(shown, cx.background_executor().now(), still(cx));
    if frame.animating {
        window.request_animation_frame();
    }
    frame
}

/// A view that fades in where it opens and keeps drawing while it fades out.
#[derive(Default)]
pub(crate) struct Fader {
    reveal: Reveal,
    last: Option<AnyView>,
}

impl Fader {
    pub fn layer(
        &mut self,
        view: Option<AnyView>,
        window: &mut Window,
        cx: &App,
    ) -> Option<(AnyElement, Frame)> {
        let shown = view.is_some();
        let frame = sample(&mut self.reveal, shown, window, cx);
        if shown {
            self.last = view;
        } else if !frame.visible {
            self.last = None;
        }
        let view = self.last.clone()?;
        Some((veil(view, frame, !shown), frame))
    }
}

/// The named values one view eases: a switch's knob, a pill's fill, a hover's wash.
#[derive(Default)]
pub(crate) struct Phases {
    glides: RefCell<HashMap<String, Glide>>,
    hovered: RefCell<Option<String>>,
    moving: Cell<bool>,
}

impl Phases {
    /// Where `key` stands on its way to `to`; the first target is taken at once.
    pub fn at(&self, key: &str, to: f32, ms: f32, cx: &App) -> f32 {
        let now = cx.background_executor().now();
        let mut glides = self.glides.borrow_mut();
        if !glides.contains_key(key) {
            glides.insert(key.to_owned(), Glide::default());
        }
        let glide = glides.get_mut(key).expect("just inserted");
        glide.aim(to, now, ms, still(cx));
        let (at, moving) = glide.at(now, ms);
        if moving {
            self.moving.set(true);
        }
        at
    }

    /// Sets `key` at `from`, so the next `at` flows from there.
    pub fn start(&self, key: &str, from: f32, cx: &App) {
        let mut glide = Glide::default();
        glide.aim(from, cx.background_executor().now(), 1., true);
        self.glides.borrow_mut().insert(key.to_owned(), glide);
    }

    /// The pointer came over `key` or left it; answers whether that changed anything.
    pub fn point(&self, key: &str, over: bool) -> bool {
        let mut hovered = self.hovered.borrow_mut();
        let on = hovered.as_deref() == Some(key);
        if on == over {
            return false;
        }
        *hovered = over.then(|| key.to_owned());
        true
    }

    /// How far the pointer's wash on `key` has come in, 0 to 1.
    pub fn hover(&self, key: &str, cx: &App) -> f32 {
        let over = self.hovered.borrow().as_deref() == Some(key);
        self.at(
            &format!("hover:{key}"),
            if over { 1. } else { 0. },
            crate::glide::GLOW_MS,
            cx,
        )
        .clamp(0., 1.)
    }

    /// Something the view eases by itself still moves.
    pub fn stir(&self) {
        self.moving.set(true);
    }

    /// Asks for another frame while anything sampled this frame still moves.
    pub fn settle(&self, window: &mut Window) {
        if self.moving.take() {
            window.request_animation_frame();
        }
    }
}

/// A pill switch at `share` of the way from off through partly on to on; `stops` are each state's track and knob.
pub(crate) fn switch(height: f32, share: f32, stops: [(Hsla, Hsla); 3]) -> gpui::Div {
    use gpui::px;
    let share = share.clamp(0., 1.);
    let width = height * 1.8;
    let knob = height - 6.;
    let [off, some, on] = stops;
    let (from, to, part) = if share < 0.5 {
        (off, some, share * 2.)
    } else {
        (some, on, share * 2. - 1.)
    };
    div()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .relative()
        .rounded(px(height / 2.))
        .bg(mix(from.0, to.0, part))
        .child(
            div()
                .absolute()
                .top(px(3.))
                .left(px(3. + (width - knob - 6.) * share))
                .size(px(knob))
                .rounded(px(knob / 2.))
                .bg(mix(from.1, to.1, part)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mix_ends_on_its_own_inks_and_a_clear_ink_lends_no_colour() {
        let (red, blue) = (gpui::red(), gpui::blue());
        assert_eq!(mix(red, blue, 0.), red);
        assert_eq!(mix(red, blue, 1.), blue);
        let half = Rgba::from(mix(red.opacity(0.), blue, 0.5));
        assert!(half.b > 0.99 && half.r < 0.01 && (half.a - 0.5).abs() < 0.01);
    }
}
