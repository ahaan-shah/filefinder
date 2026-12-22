//! One value easing to its target: the highlight between rows, the view switch's pill. Nothing runs while it rests.
use std::time::Instant;

/// The desktop shell's own times: a highlight from option to option, and a control's pill.
pub const HIGHLIGHT_MS: f32 = 150.;
pub const PILL_MS: f32 = 180.;

#[derive(Clone, Copy, Debug, Default)]
pub struct Glide {
    from: f32,
    to: f32,
    since: Option<Instant>,
    set: bool,
}

impl Glide {
    /// Where the value stands now, and whether it still moves; the first target is taken at once.
    pub fn at(&self, now: Instant, ms: f32) -> (f32, bool) {
        let Some(since) = self.since else {
            return (self.to, false);
        };
        let t = now.saturating_duration_since(since).as_secs_f32() * 1000. / ms;
        if t >= 1. {
            return (self.to, false);
        }
        let left = 1. - t;
        (self.to + (self.from - self.to) * left * left * left, true)
    }

    /// Heads for `to` from wherever it is, so a held key keeps one smooth motion; `snap` lands at once.
    pub fn aim(&mut self, to: f32, now: Instant, ms: f32, snap: bool) {
        if snap || !self.set {
            *self = Self {
                from: to,
                to,
                since: None,
                set: true,
            };
        } else if to != self.to {
            *self = Self {
                from: self.at(now, ms).0,
                to,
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
}
