//! Where the panes of the control window go: the band of macros on top;
//! under it the output, the layer and the right column (generators above
//! effects); at the bottom the layers and the parameters. The right column
//! has the same width in both rows.

use egui::{Rect, pos2};

use crate::preferences::Layout;

/// Height the band of macros never goes under, in points: a knob and its
/// label.
pub(crate) const MACROS_MIN: f32 = 84.0;

/// The seven panes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rects {
    pub(crate) macros: Rect,
    pub(crate) output: Rect,
    pub(crate) layer: Rect,
    pub(crate) generator: Rect,
    pub(crate) effect: Rect,
    pub(crate) layers: Rect,
    pub(crate) parameter: Rect,
}

/// A share in `0.0..=1.0`; `fallback` when it is not a number.
fn share(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback
    }
}

/// `value` kept in `low..=high`, `low` winning when the window is too small
/// for both.
fn bounded(value: f32, low: f32, high: f32) -> f32 {
    value.clamp(low, high.max(low))
}

/// The panes of `area` for `layout`. Each is at least `min` points wide
/// and high (the macros at least [`MACROS_MIN`] high, the generators and
/// the effects each half of `min` high) while the window is big enough;
/// smaller, the panes share it.
pub(crate) fn arrange(area: Rect, layout: &Layout, min: f32) -> Rects {
    let (width, height) = (area.width().max(0.0), area.height().max(0.0));
    let macros_low = MACROS_MIN.min(height / 3.0);
    let macros_height = bounded(
        height * share(layout.macros, 0.12),
        macros_low,
        height - 2.0 * min,
    );
    let rest = height - macros_height;
    let top_low = min.min(rest / 2.0);
    let top_height = bounded(rest * share(layout.top, 0.5), top_low, rest - min);
    let generators_low = (min / 2.0).min(top_height / 2.0);
    let generators_height = bounded(
        top_height * share(layout.generators, 0.5),
        generators_low,
        top_height - min / 2.0,
    );
    let shares = layout.widths.map(|value| share(value, 1.0 / 3.0));
    let sum = shares.iter().sum::<f32>().max(1e-3);
    let column_low = min.min(width / 3.0);
    let first = bounded(
        width * shares[0] / sum,
        column_low,
        width - 2.0 * column_low,
    );
    let second = bounded(
        first + width * shares[1] / sum,
        first + column_low,
        width - column_low,
    );
    let (left, right) = (area.left(), area.right());
    let (xa, xb) = (left + first, left + second);
    let y1 = area.top() + macros_height;
    let y2 = y1 + top_height;
    let yg = y1 + generators_height;
    let bottom = area.bottom();
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    Rects {
        macros: rect(left, area.top(), right, y1),
        output: rect(left, y1, xa, y2),
        layer: rect(xa, y1, xb, y2),
        generator: rect(xb, y1, right, yg),
        effect: rect(xb, yg, right, y2),
        layers: rect(left, y2, xb, bottom),
        parameter: rect(xb, y2, right, bottom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(rects: &Rects) -> [Rect; 7] {
        [
            rects.macros,
            rects.output,
            rects.layer,
            rects.generator,
            rects.effect,
            rects.layers,
            rects.parameter,
        ]
    }

    fn area(width: f32, height: f32) -> Rect {
        Rect::from_min_max(pos2(10.0, 20.0), pos2(10.0 + width, 20.0 + height))
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        let width = a.right().min(b.right()) - a.left().max(b.left());
        let height = a.bottom().min(b.bottom()) - a.top().max(b.top());
        width > 1e-3 && height > 1e-3
    }

    #[test]
    fn rects_tile_the_area() {
        let area = area(1600.0, 900.0);
        let rects = arrange(area, &Layout::default(), 120.0);
        let panes = all(&rects);
        let total: f32 = panes.iter().map(|rect| rect.area()).sum();
        assert!((total - area.area()).abs() < 1.0, "{total}");
        for (index, a) in panes.iter().enumerate() {
            assert!(area.contains_rect(a.expand(-1e-3)), "{a:?}");
            for b in &panes[index + 1..] {
                assert!(!overlap(*a, *b), "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn the_right_column_has_the_same_width_in_both_rows() {
        let rects = arrange(area(1600.0, 900.0), &Layout::default(), 120.0);
        assert_eq!(rects.layer.right(), rects.generator.left());
        assert_eq!(rects.layers.right(), rects.parameter.left());
        assert_eq!(rects.generator.left(), rects.parameter.left());
        assert_eq!(rects.generator.left(), rects.effect.left());
        assert_eq!(rects.generator.bottom(), rects.effect.top());
    }

    #[test]
    fn the_macros_are_on_top_and_the_layers_at_the_bottom() {
        let area = area(1600.0, 900.0);
        let rects = arrange(area, &Layout::default(), 120.0);
        assert_eq!(rects.macros.top(), area.top());
        assert_eq!(rects.macros.width(), area.width());
        assert_eq!(rects.layers.bottom(), area.bottom());
        assert_eq!(rects.parameter.bottom(), area.bottom());
        assert_eq!(rects.output.bottom(), rects.layers.top());
    }

    #[test]
    fn panes_never_shrink_below_their_minimum() {
        for share in [0.0, 1.0, -3.0, 40.0, f32::NAN] {
            let layout = Layout {
                macros: share,
                top: share,
                widths: [share, 1.0 - share, share],
                generators: share,
            };
            let rects = arrange(area(900.0, 700.0), &layout, 120.0);
            for rect in [rects.output, rects.layer, rects.layers, rects.parameter] {
                assert!(rect.width() >= 120.0 - 1e-3, "{share}: {rect:?}");
                assert!(rect.height() >= 120.0 - 1e-3, "{share}: {rect:?}");
            }
            assert!(rects.macros.height() >= MACROS_MIN - 1e-3, "{share}");
            for rect in [rects.generator, rects.effect] {
                assert!(rect.height() >= 60.0 - 1e-3, "{share}: {rect:?}");
                assert!(rect.width() >= 120.0 - 1e-3, "{share}: {rect:?}");
            }
        }
    }

    #[test]
    fn a_tiny_window_still_gives_ordered_rectangles() {
        let rects = arrange(area(200.0, 150.0), &Layout::default(), 120.0);
        for rect in all(&rects) {
            assert!(rect.width() >= 0.0 && rect.height() >= 0.0, "{rect:?}");
            assert!(rect.min.is_finite() && rect.max.is_finite());
        }
    }
}
