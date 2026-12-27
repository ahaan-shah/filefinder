//! Rail row grounds and marks painted from the monochrome atlas and theme roles.
use super::*;

pub(super) fn paint_ground(
    row: &LaidRow,
    model: &RowsModel,
    palette: &Palette,
    window: &mut Window,
) {
    if is_cue(model, row.index) {
        paint_cue(row, palette, window);
        return;
    }
    if model.menu_open {
        return;
    }
    if highlighted(model) != Some(row.index) && model.lit == Some(row.index) {
        paint_here(row, palette, window);
    }
}

/// One highlight in the window: it stands here only while the sidebar holds the keyboard, else with the files.
fn highlighted(model: &RowsModel) -> Option<usize> {
    match (model.focused, model.pointer_focus) {
        (false, _) => None,
        (true, true) => model.lit,
        (true, false) => model.cursor,
    }
}

/// The pointer's plate and the cursor's under every row, each gliding from row to row and fading at its ends.
pub(super) fn paint_lights(
    laid: &Laid,
    model: &RowsModel,
    grounds: &Palette,
    window: &mut Window,
    cx: &mut App,
) {
    let still = crate::motion::still(cx)
        || cx
            .try_global::<crate::palette::Theme>()
            .is_none_or(|theme| theme.ground.is_none());
    let now = cx.background_executor().now();
    // The list cursor's own plate; the row behind a focused eject mark steps back to the softer one.
    let wash = if model.mark_focused {
        crate::list::CURSOR_WASH
    } else {
        crate::list::SELECT_WASH
    };
    let mut moving = false;
    let mut lights = model.lights.borrow_mut();
    for ((light, kept), (wanted, ink)) in lights.iter_mut().zip([
        (model.hovered, grounds.foreground.opacity(crate::list::HOVER)),
        (highlighted(model), grounds.accent.opacity(wash)),
    ]) {
        let row = wanted
            .filter(|index| !model.menu_open && !is_cue(model, *index))
            .and_then(|index| laid.row(index));
        if let Some(row) = row {
            *kept = row.rect;
        }
        // Rows scroll under a fixed rail, so the plate travels in the content's own measure.
        let top = row.map(|row| row.rect.y + model.scroll);
        let Some(lit) = light.place(top, f32::MAX, now, still) else {
            continue;
        };
        moving |= lit.moving;
        let held = row.is_some_and(|row| {
            model
                .reorder
                .is_some_and(|held| held.start_y.is_some() && held.row == row.index)
        });
        let rect = Rect::new(kept.x, lit.at - model.scroll, kept.width, kept.height);
        let share = if held { crate::g2::pv1::look::DISABLED } else { 1. };
        window.paint_quad(pill(rect, ink.opacity(lit.alpha * share)));
    }
    if moving {
        window.request_animation_frame();
    }
}

/// The open folder's place keeps a small bar at its left end: where you are, not where the keys go.
fn paint_here(row: &LaidRow, palette: &Palette, window: &mut Window) {
    const BAR: (f32, f32) = (3., 14.);
    window.paint_quad(
        fill(
            Bounds::new(
                point(
                    px(row.rect.x + PLATE_INSET),
                    px(row.rect.y + (row.rect.height - BAR.1) / 2.),
                ),
                size(px(BAR.0), px(BAR.1)),
            ),
            palette.accent,
        )
        .corner_radii(px(BAR.0 / 2.)),
    );
}

/// How far a sidebar row's plate sits in from the rail's sides, and how round it is.
const PLATE_INSET: f32 = 6.;
const PLATE_RADIUS: f32 = 16.;

fn pill(rect: Rect, ink: gpui::Hsla) -> gpui::PaintQuad {
    let plate = plate_of(rect);
    let radius = (plate.size.height / 2.).min(px(PLATE_RADIUS));
    fill(plate, ink).corner_radii(radius)
}

fn plate_of(rect: Rect) -> Bounds<Pixels> {
    Bounds::new(
        point(px(rect.x + PLATE_INSET), px(rect.y + 1.)),
        size(
            px((rect.width - 2. * PLATE_INSET).max(0.)),
            px((rect.height - 2.).max(0.)),
        ),
    )
}

pub(super) fn paint_mark(
    row: &LaidRow,
    palette: &Palette,
    _digit: Option<&text::Prepared>,
    metrics: &RailMetrics,
    window: &mut Window,
    cx: &mut App,
) {
    let x = row.rect.x + metrics.pad;
    let y = row.rect.y + (metrics.row - metrics.icon) / 2.;
    match &row.mark {
        RowMark::Tag(tag) => {
            let box_ = Bounds::new(
                point(
                    px(x + (metrics.icon - metrics.tag) / 2.),
                    px(y + (metrics.icon - metrics.tag) / 2.),
                ),
                size(px(metrics.tag), px(metrics.tag)),
            );
            // GM's tags ruling: always the tag's own solid colour, never the text ink or a digit.
            let mut colour = tag.fill.unwrap_or(palette.tags[tag.index]);
            colour.a = 1.;
            window.paint_quad(fill(box_, colour).corner_radii(px(metrics.tag / 2.)));
        }
        RowMark::Square(square) => {
            use filefinder::ui_logic_pl4::rail::Square;
            let colour = match square {
                Square::On => palette.executable,
                Square::Off => palette.muted_frame,
                Square::None => palette.foreground,
            };
            window.paint_quad(fill(
                Bounds::new(
                    point(
                        px(x + (metrics.icon - metrics.dot) / 2.),
                        px(y + (metrics.icon - metrics.dot) / 2.),
                    ),
                    size(px(metrics.dot), px(metrics.dot)),
                ),
                colour,
            )
            .corner_radii(px(metrics.dot / 2.)));
        }
        RowMark::None => {
            if let Some((key, data)) = glyph::svg(row.glyph) {
                let _ = window.paint_svg(
                    Bounds::new(
                        point(px(x), px(y)),
                        size(
                            px(metrics.icon * if row.glyph == "dropbox" { 1.18 } else { 1. }),
                            px(metrics.icon),
                        ),
                    ),
                    key,
                    Some(data),
                    TransformationMatrix::unit(),
                    palette.foreground,
                    cx,
                );
            }
        }
    }
}

/// SidebarRow.qml ejectMark: muted at rest, foreground under the keyboard cursor or the pointer.
pub(super) fn paint_eject(
    row: &LaidRow,
    model: &RowsModel,
    palette: &Palette,
    hairline: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let keyboard = model.focused && !model.pointer_focus && model.cursor == Some(row.index);
    // The keyboard frame stands on the mark's own hit box, in the foreground.
    if let Some(hit) = row.eject_hit().filter(|_| keyboard && model.mark_focused) {
        window.paint_quad(gpui::quad(
            box_of(hit),
            px(0.),
            gpui::transparent_black(),
            px(hairline),
            palette.foreground,
            gpui::BorderStyle::Solid,
        ));
    }
    let ink = if keyboard || model.mark_hovered == Some(row.index) {
        palette.foreground
    } else {
        palette.muted_frame
    };
    let side = row.indicator_rect.height;
    if let Some((key, data)) = super::glyph::svg("eject") {
        let _ = window.paint_svg(
            Bounds::new(
                point(
                    px(row.indicator_rect.x + (row.indicator_rect.width - side) / 2.),
                    px(row.indicator_rect.y),
                ),
                size(px(side), px(side)),
            ),
            key,
            Some(data),
            gpui::TransformationMatrix::unit(),
            ink,
            cx,
        );
    }
}

/// The row a held drag would land on (RailDrop.qml's cue).
pub(super) fn is_cue(model: &RowsModel, index: usize) -> bool {
    model
        .drop_target
        .as_ref()
        .is_some_and(|(target, _)| *target == index)
}

/// The trailing caption's ink: the drop cue's label in the accent, any other detail muted (SidebarRow.qml detailText).
pub(super) fn detail_ink(model: &RowsModel, index: usize, palette: &Palette) -> gpui::Hsla {
    if is_cue(model, index) {
        palette.accent
    } else {
        palette.caption(false)
    }
}

/// drag-cut-move: the drop target takes the cursor's accent wash and edge, one destination lit at a time.
pub(super) fn paint_cue(row: &LaidRow, palette: &Palette, window: &mut Window) {
    let ink = palette.accent.opacity(crate::list::CURSOR_WASH);
    window.paint_quad(pill(row.rect, ink));
}

/// Theme.accentEdge, the reorder bar's thickness in hairlines.
pub(super) const ACCENT_EDGE: f32 = 3.;

/// Buttons.js DISABLED_OPACITY over every ink a rail row draws.
pub(super) fn ghost(palette: Palette) -> Palette {
    let fade = |mut ink: gpui::Hsla| {
        ink.a *= crate::g2::pv1::look::DISABLED;
        ink
    };
    Palette {
        foreground: fade(palette.foreground),
        error: fade(palette.error),
        metadata: fade(palette.metadata),
        muted: fade(palette.muted),
        muted_frame: fade(palette.muted_frame),
        executable: fade(palette.executable),
        accent: fade(palette.accent),
        accent_frame: fade(palette.accent_frame),
        ..palette
    }
}
