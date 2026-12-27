//! One value flowing to its target: the highlight between rows, a control's pill, a fade. Nothing runs while it rests.
use std::time::Instant;

/// How long a highlight takes from row to row, a control's pill to its place, and a highlight to appear or leave.
pub const HIGHLIGHT_MS: f32 = 240.;
pub const PILL_MS: f32 = 320.;
pub const GLOW_MS: f32 = 240.;

/// The spring's pace: at the end of its time less than half a percent of the way is left.
const PACE: f32 = 7.5;

/// A critically damped spring: it starts softly, never rings, and a new target takes over the speed it already has.
#[derive(Clone, Copy, Debug, Default)]
pub struct Glide {
    from: f32,
    to: f32,
    // Travel per millisecond when the motion began.
    speed: f32,
    since: Option<Instant>,
    set: bool,
}

impl Glide {
    fn state(&self, now: Instant, ms: f32) -> (f32, f32, bool) {
        let Some(since) = self.since else {
            return (self.to, 0., false);
        };
        let t = now.saturating_duration_since(since).as_secs_f32() * 1000.;
        if t >= ms {
            return (self.to, 0., false);
        }
        let pace = PACE / ms;
        let away = self.from - self.to;
        let pull = self.speed + pace * away;
        let decay = (-pace * t).exp();
        (
            self.to + (away + pull * t) * decay,
            (self.speed - pace * pull * t) * decay,
            true,
        )
    }

    /// Where the value stands now, and whether it still moves; the first target is taken at once.
    pub fn at(&self, now: Instant, ms: f32) -> (f32, bool) {
        let (at, _, moving) = self.state(now, ms);
        (at, moving)
    }

    /// Heads for `to` from wherever it is, so a held key keeps one smooth motion; `snap` lands at once.
    pub fn aim(&mut self, to: f32, now: Instant, ms: f32, snap: bool) {
        if snap || !self.set {
            *self = Self {
                from: to,
                to,
                speed: 0.,
                since: None,
                set: true,
            };
        } else if to != self.to {
            let (from, speed, _) = self.state(now, ms);
            *self = Self {
                from,
                to,
                speed,
                since: Some(now),
                set: true,
            };
        }
    }

    /// Moves the whole motion by `by`, for ground that shifted under it.
    pub fn shift(&mut self, by: f32) {
        self.from += by;
        self.to += by;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn is_set(&self) -> bool {
        self.set
    }
}

/// One highlight in a list of rows: it glides between them, and fades in where it appears and out where it leaves.
#[derive(Clone, Copy, Debug, Default)]
pub struct Light {
    at: Glide,
    glow: Glide,
}

/// A highlight as one frame draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    pub at: f32,
    pub alpha: f32,
    pub moving: bool,
}

impl Light {
    /// The highlight this frame for the row it belongs on; a jump of more than `reach` lands at once.
    pub fn place(&mut self, target: Option<f32>, reach: f32, now: Instant, still: bool) -> Option<Lit> {
        if !self.glow.is_set() {
            target?;
            self.glow.aim(0., now, GLOW_MS, true);
        }
        if let Some(to) = target {
            let dark = self.glow.at(now, GLOW_MS).0 <= 0.01;
            let far = (self.at.at(now, HIGHLIGHT_MS).0 - to).abs() > reach;
            self.at.aim(to, now, HIGHLIGHT_MS, still || dark || far);
        }
        self.glow
            .aim(if target.is_some() { 1. } else { 0. }, now, GLOW_MS, still);
        let (at, travels) = self.at.at(now, HIGHLIGHT_MS);
        let (alpha, fades) = self.glow.at(now, GLOW_MS);
        if target.is_none() && !fades {
            *self = Self::default();
            return None;
        }
        Some(Lit {
            at,
            alpha: alpha.clamp(0., 1.),
            moving: travels || fades,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_glide_eases_out_lands_exactly_and_turns_mid_way() {
        let start = Instant::now();
        let later = |ms| start + Duration::from_millis(ms);
        let mut glide = Glide::default();
        glide.aim(10., start, 100., false);
        assert_eq!(glide.at(start, 100.), (10., false), "the first target is no motion");
        glide.aim(20., start, 100., false);
        let (half, moving) = glide.at(later(50), 100.);
        assert!(moving && half > 15. && half < 20.);
        assert_eq!(glide.at(later(100), 100.), (20., false));
        glide.aim(0., later(50), 100., false);
        assert_eq!(glide.at(later(50), 100.).0, half, "a new target starts from where it is");
        glide.aim(5., later(60), 100., true);
        assert_eq!(glide.at(later(60), 100.), (5., false));
    }

    #[test]
    fn a_highlight_fades_in_where_it_appears_glides_between_rows_and_fades_out() {
        let start = Instant::now();
        let later = |ms| start + Duration::from_millis(ms);
        let mut light = Light::default();
        assert_eq!(light.place(None, 500., start, false), None);
        let first = light.place(Some(30.), 500., start, false).unwrap();
        assert_eq!((first.at, first.alpha, first.moving), (30., 0., true));
        let half = light.place(Some(30.), 500., later(80), false).unwrap();
        assert!(half.at == 30. && half.alpha > 0.4 && half.alpha < 1.);
        let rested = light.place(Some(30.), 500., later(400), false).unwrap();
        assert_eq!(rested, Lit { at: 30., alpha: 1., moving: false });
        light.place(Some(60.), 500., later(400), false);
        let between = light.place(Some(60.), 500., later(460), false).unwrap();
        assert!(between.at > 30. && between.at < 60. && between.alpha == 1.);
        light.place(None, 500., later(900), false);
        let leaving = light.place(None, 500., later(960), false).unwrap();
        assert!(leaving.at == 60. && leaving.alpha > 0. && leaving.alpha < 1.);
        assert_eq!(light.place(None, 500., later(1300), false), None);
        let still = light.place(Some(90.), 500., later(1300), true).unwrap();
        assert_eq!(still, Lit { at: 90., alpha: 1., moving: false });
    }

    #[test]
    fn a_turned_glide_keeps_its_speed_rather_than_stopping() {
        let start = Instant::now();
        let later = |ms| start + Duration::from_millis(ms);
        let mut glide = Glide::default();
        glide.aim(0., start, 200., false);
        glide.aim(100., start, 200., false);
        let turned = glide.at(later(40), 200.).0;
        glide.aim(200., later(40), 200., false);
        let step = glide.at(later(41), 200.).0 - turned;
        assert!(step > 0.5, "it moves on at once: {step}");
    }
}
