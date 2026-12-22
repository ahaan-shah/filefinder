use super::{Shell, FALLBACK_HEADER_HEIGHT};
use crate::window::{composition::Geometry, startup::View};
use gpui::Window;

/// Breathing room, in logical pixels, between the window edge and every region.
pub(crate) const WINDOW_INSET: f32 = 10.;

pub(crate) fn soft(cx: &gpui::App) -> bool {
    cx.try_global::<crate::palette::Theme>()
        .is_some_and(|theme| theme.ground.is_some())
}

impl Shell {
    pub(crate) fn sync_soft(&mut self, cx: &gpui::App) {
        self.soft = soft(cx);
    }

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
        let width = (f32::from(viewport.width) - 2. * inset).max(0.);
        let height = (f32::from(viewport.height) - 2. * inset).max(0.);
        let header = self.font_key.as_ref().map_or(FALLBACK_HEADER_HEIGHT, |_| {
            crate::list::Metrics::for_typeface(&self.active_typeface()).header
        });
        let settings = &self.launch.settings;
        let (tabs, min) = (self.has_tabs(), self.dual_min());
        let mut geometry = if self.soft {
            let preview = crate::window::selection_preview::host::settings(&settings.data).column;
            Geometry::soft(width, height, settings, view, tabs, header, min, preview)
        } else {
            Geometry::with_header_min(width, height, settings, view, tabs, header, min)
        };
        geometry.raise_status(self.surfaces[0].detail_height);
        if view != View::Dual && (self.slots.covers[0].is_some() || self.flash_covers(0)) {
            geometry.cover_single();
        }
        geometry.offset(inset, inset);
        geometry
    }
}
