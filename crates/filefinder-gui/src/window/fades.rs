//! The window's cards fade in over their scrim and out again: a closed card is kept, without its controls, until it is gone.
use crate::{motion, reveal::Reveal, state::Shell};
use gpui::{AnyElement, App, Context, Entity, Window};

/// Each card's fade, and the card a close left behind for it.
#[derive(Default)]
pub(crate) struct Fades {
    pub bulk: Fade<super::rename::bulk::Open>,
    pub plugin_input: Fade<crate::g2::plugins::input::Open>,
    pub properties: Fade<super::properties::Open>,
    pub run: Fade<super::run_card::Open>,
    pub open_with: Fade<super::open_with::Open>,
    pub archive: Fade<crate::g2::op2::cards::Card>,
    /// A left card is being drawn, so the text entry stays with whatever holds it now.
    pub leaving: bool,
}

pub(crate) struct Fade<T> {
    reveal: Reveal,
    pub left: Option<T>,
}

impl<T> Default for Fade<T> {
    fn default() -> Self {
        Self {
            reveal: Reveal::default(),
            left: None,
        }
    }
}

impl<T> Fade<T> {
    /// This frame of the fade; the card left behind goes once nothing of it shows, or when a new one takes its place.
    pub fn step(&mut self, shown: bool, window: &mut Window, cx: &App) -> crate::reveal::Frame {
        let frame = motion::sample(&mut self.reveal, shown, window, cx);
        if shown || !frame.visible {
            self.left = None;
        }
        frame
    }
}

type Layer = fn(&mut Shell, &mut Window, &mut Context<Shell>) -> Option<AnyElement>;

/// A card's layer at this frame of its fade: the open card, else the one that is leaving.
pub(crate) fn card<T>(
    shell: &Entity<Shell>,
    slot: fn(&mut Shell) -> &mut Option<T>,
    fade: fn(&mut Shell) -> &mut Fade<T>,
    layer: Layer,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    shell.update(cx, |shell, cx| {
        let shown = slot(shell).is_some();
        let frame = fade(shell).step(shown, window, cx);
        if shown {
            return layer(shell, window, cx).map(|layer| motion::veil(layer, frame, false));
        }
        // The card stands in its own place only while it draws, so no key or press ever finds it.
        *slot(shell) = Some(fade(shell).left.take()?);
        shell.fades.leaving = true;
        let drawn = layer(shell, window, cx);
        shell.fades.leaving = false;
        let left = slot(shell).take();
        fade(shell).left = left;
        drawn.map(|layer| motion::veil(layer, frame, true))
    })
}
