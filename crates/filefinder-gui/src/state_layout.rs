use super::{Shell, FALLBACK_HEADER_HEIGHT};
use crate::window::{composition::Geometry, startup::View};
use gpui::Window;

/// Breathing room, in logical pixels, between the window edge and every region.
pub(crate) const WINDOW_INSET: f32 = 12.;

impl Shell {
    pub(crate) fn has_tabs(&self) -> bool {
        // TabBar.qml open is tabCount > 1 in every view; in Dual the strip spans both panes for the focused one.
        self.tab_strip_visible()
    }

    pub(crate) fn geometry(&self, window: &Window) -> Geometry {
        self.geometry_for(self.view, window)
    }

    pub(crate) fn geometry_for(&self, view: View, window: &Window) -> Geometry {
        let viewport = self.seam.viewport().unwrap_or(window.viewport_size());
        // The whole layout sits WINDOW_INSET in from every window edge; capture seams keep the full size.
        let inset = if self.seam.viewport().is_some() { 0. } else { WINDOW_INSET };
        let mut geometry = Geometry::with_header_min(
            (f32::from(viewport.width) - 2. * inset).max(0.),
            (f32::from(viewport.height) - 2. * inset).max(0.),
            &self.launch.settings,
            view,
            self.has_tabs(),
            self.font_key.as_ref().map_or(FALLBACK_HEADER_HEIGHT, |_| {
                crate::list::Metrics::for_typeface(&self.active_typeface()).header
            }),
            self.dual_min(),
        );
        let detail = self.surfaces[0].detail_height;
        geometry.status.y = (geometry.status.y - detail).max(0.);
        geometry.status.height += detail;
        geometry.rail.height = (geometry.rail.height - detail).max(0.);
        for pane in &mut geometry.panes {
            pane.height = (pane.height - detail).max(0.);
        }
        if view != View::Dual && (self.slots.covers[0].is_some() || self.flash_covers(0)) {
            geometry.cover_single();
        }
        geometry.offset(inset, inset);
        geometry
    }
}
