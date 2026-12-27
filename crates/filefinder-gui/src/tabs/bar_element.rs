//! The custom strip painter and its accessible tab-list root.
use super::*;
use crate::tabs::accessibility::Painted;

impl Element for StripElement {
    type RequestLayoutState = ();
    type PrepaintState = (Palette, Hitbox, Painted);

    // A stable identity keeps the tab list's accessible node across frames.
    fn id(&self) -> Option<ElementId> {
        Some("tab-strip".into())
    }
    fn a11y_role(&self) -> Option<gpui::Role> {
        Some(gpui::Role::TabList)
    }
    fn a11y_synthetic_children(
        &mut self,
        (_, _, painted): &mut Self::PrepaintState,
        builder: &mut gpui::A11ySubtreeBuilder,
    ) {
        if let Some(controls) = &self.controls {
            controls.children(&self.frame, painted, builder);
        }
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            size: size(relative(1.).into(), relative(1.).into()),
            ..Style::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let theme = crate::window::glass::producers::chrome_theme(window, cx);
        self.labels.borrow_mut().prepare(&self.frame, window);
        // Every tab and New tab take the pointing hand, as the shipped strip's HoverHandlers did.
        let reach = px(self.frame.tab_width) * self.frame.labels.len() as f32 + px(HIT_MIN);
        let pointer = Bounds::new(
            point(bounds.origin.x + px(PAD_X), bounds.origin.y),
            size(reach, px(TAB_HEIGHT)),
        );
        (
            Palette::inherited(&window.text_style(), theme),
            window.insert_hitbox(pointer, HitboxBehavior::Normal),
            Painted::new(bounds, window.scale_factor()),
        )
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        (palette, pointer, painted): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(controls) = &self.controls {
            controls.actions(painted, window);
        }
        if let (Some(frames), Some(draw)) = (&self.feedback, window.current_draw_id()) {
            let frames = frames.borrow();
            frames.staged.set(Some(crate::tabs::held::Painted {
                draw,
                version: frames.version,
                holding: frames.holding,
                complete: !self.frame.labels.is_empty(),
            }));
        }
        window.set_cursor_style(CursorStyle::PointingHand, pointer);
        let palette = *palette;
        let frame = &self.frame;
        let plate = self.labels.borrow_mut().plate.place(
            frame.slots.get(frame.current).map(|slot| *slot as f32),
            f32::MAX,
            cx.background_executor().now(),
            crate::motion::still(cx),
        );
        if plate.is_some_and(|plate| plate.moving) {
            window.request_animation_frame();
        }
        let labels = self.labels.borrow();
        let (left, top) = (bounds.origin.x, bounds.origin.y);
        let width = px(frame.tab_width);
        let count = frame.labels.len();
        crate::window::glass::tab_ground(bounds, None, window, cx);
        window.paint_layer(bounds, |window| {
            for (index, label) in labels.drawn.iter().enumerate().take(count) {
                let slot = frame.slots[index];
                let x = left + px(PAD_X) + width * slot as f32;
                let current = index == frame.current;
                let fade = if frame.ghost == Some(index) {
                    GHOST
                } else {
                    1.
                };
                // Every tab is a pill; the current one wears the list's own highlight.
                let tab = pill(point(x, top), width);
                let radius = tab.size.height / 2.;
                // The highlight slides over the others' plain ground, which gives way under it.
                let covered = plate.map_or(0., |plate| {
                    (1. - (plate.at - slot as f32).abs()).clamp(0., 1.) * plate.alpha
                });
                if covered < 1. {
                    let ground = palette.foreground.opacity(crate::list::TRACK * (1. - covered));
                    window.paint_quad(fill(tab, ground.opacity(fade)).corner_radii(radius));
                }
                if let Some(plate) = plate.filter(|_| current) {
                    let at = left + px(PAD_X) + width * plate.at;
                    let wash = palette
                        .accent
                        .opacity(crate::list::SELECT_WASH * plate.alpha * fade);
                    window.paint_quad(fill(pill(point(at, top), width), wash).corner_radii(radius));
                }
                if frame.focus == Some(index) {
                    frame_box(window, tab, palette.foreground);
                }
                let run = &labels.entries[*label].2;
                let line = run.line();
                let baseline = window.pixel_snap(
                    top + (px(TAB_HEIGHT) - line.ascent - line.descent) / 2. + line.ascent,
                );
                let ink = palette.caption(current);
                let _ = window.paint_glyph_run(
                    point(x + px(LABEL_X), baseline),
                    run,
                    ink.opacity(fade),
                );
                let mark_ink = palette.mark(current || frame.close_hover == Some(index));
                let mark = Bounds::new(
                    point(
                        x + width - px(HIT_MIN + PILL_GAP) + px((HIT_MIN - MARK) / 2.),
                        top + px((TAB_HEIGHT - MARK) / 2.),
                    ),
                    size(px(MARK), px(MARK)),
                );
                let _ = window.paint_svg(
                    mark,
                    "filefinder-mark:x".into(),
                    Some(X_MARK),
                    TransformationMatrix::unit(),
                    mark_ink.opacity(fade),
                    cx,
                );
            }
            let plus_x = left + px(PAD_X) + width * count as f32;
            let focused = frame.focus == Some(count);
            if focused {
                let inside = pill(point(plus_x, top), px(HIT_MIN));
                frame_box(window, inside, palette.foreground);
            }
            let plus = Bounds::new(
                point(
                    plus_x + px((HIT_MIN - MARK) / 2.),
                    top + px((TAB_HEIGHT - MARK) / 2.),
                ),
                size(px(MARK), px(MARK)),
            );
            let ink = palette.mark(focused);
            let _ = window.paint_svg(
                plus,
                "filefinder-mark:plus".into(),
                Some(PLUS_MARK),
                TransformationMatrix::unit(),
                ink,
                cx,
            );
            // The accent bar borders the ghost's leading edge through the strip's height.
            if let Some(line) = frame.line {
                let at = left + px(PAD_X) + width * line as f32 - px(1.);
                window.paint_quad(fill(
                    Bounds::new(point(at, top), size(px(2.), px(TAB_HEIGHT))),
                    palette.accent,
                ).corner_radii(px(1.)));
            }
        });
    }
}

/// One tab's pill inside its slot: a gap either side, so neighbours never touch.
fn pill(at: gpui::Point<Pixels>, width: Pixels) -> Bounds<Pixels> {
    Bounds::new(
        point(at.x + px(PILL_GAP), at.y),
        size((width - px(2. * PILL_GAP)).max(px(0.)), px(TAB_HEIGHT)),
    )
}
