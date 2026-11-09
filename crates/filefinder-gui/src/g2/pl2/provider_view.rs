//! The dialog's frame and body heights.
use super::{drawing::HEIGHT, view::NetworkView};

impl NetworkView {
    pub(super) fn frame_height(&self, height: f32) -> f32 {
        (HEIGHT + self.status_growth()).min((height - 16.).max(0.))
    }
    pub(super) fn body_height(&self, height: f32) -> f32 {
        self.frame_height(height).max(0.)
    }
}
