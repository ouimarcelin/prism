//! Bézier geometry of shapes: anchors, handles, segments and bounds.

use kurbo::{CubicBez, ParamCurveExtrema, Point as KPoint};
use serde::{Deserialize, Serialize};

use super::VectorError;

/// A position in scene pixels, from the top left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pos {
    /// Pixels from the left.
    pub x: f32,
    /// Pixels from the top.
    pub y: f32,
}

impl Pos {
    /// A position at `x`, `y`.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    fn kurbo(self) -> KPoint {
        KPoint::new(f64::from(self.x), f64::from(self.y))
    }
}

/// An anchor point of a shape, with the two handles of its curve.
///
/// Handles are absolute positions. A handle equal to the anchor's position
/// is no handle: the segment on that side leaves straight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    /// Where the anchor sits.
    pub position: Pos,
    /// Handle of the segment arriving at the anchor.
    pub handle_in: Pos,
    /// Handle of the segment leaving the anchor.
    pub handle_out: Pos,
    /// Whether the two handles stay on one line through the anchor.
    pub smooth: bool,
}

impl Anchor {
    /// A corner point: no handles.
    pub const fn corner(position: Pos) -> Self {
        Self {
            position,
            handle_in: position,
            handle_out: position,
            smooth: false,
        }
    }

    /// A smooth point whose incoming handle mirrors `handle_out` through
    /// the anchor.
    pub fn smooth(position: Pos, handle_out: Pos) -> Self {
        let handle_in = Pos::new(
            2.0 * position.x - handle_out.x,
            2.0 * position.y - handle_out.y,
        );
        Self {
            position,
            handle_in,
            handle_out,
            smooth: true,
        }
    }

    fn is_finite(&self) -> bool {
        self.position.is_finite() && self.handle_in.is_finite() && self.handle_out.is_finite()
    }
}

/// A rectangle around a shape, in scene pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    /// Top left corner.
    pub min: Pos,
    /// Bottom right corner.
    pub max: Pos,
}

impl Bounds {
    /// The bounds of nothing: a point at the origin.
    pub const EMPTY: Self = Self {
        min: Pos::new(0.0, 0.0),
        max: Pos::new(0.0, 0.0),
    };

    /// The smallest rectangle holding both.
    pub fn union(self, other: Self) -> Self {
        Self {
            min: Pos::new(self.min.x.min(other.min.x), self.min.y.min(other.min.y)),
            max: Pos::new(self.max.x.max(other.max.x), self.max.y.max(other.max.y)),
        }
    }
}

fn check(anchors: &[Anchor]) -> Result<(), VectorError> {
    if anchors.len() < 2 {
        return Err(VectorError::TooFewAnchors);
    }
    if anchors.iter().any(|a| !a.is_finite()) {
        return Err(VectorError::NotFinite);
    }
    Ok(())
}

/// Cubic segments of a shape, as `[start, control 1, control 2, end]`: one
/// per pair of neighbouring anchors, plus the closing one when `closed`.
pub fn segments(anchors: &[Anchor], closed: bool) -> Vec<[Pos; 4]> {
    let pair =
        |from: &Anchor, to: &Anchor| [from.position, from.handle_out, to.handle_in, to.position];
    let mut out: Vec<[Pos; 4]> = anchors.windows(2).map(|w| pair(&w[0], &w[1])).collect();
    if closed && let (Some(last), Some(first)) = (anchors.last(), anchors.first()) {
        out.push(pair(last, first));
    }
    out
}

/// The smallest rectangle holding the whole curve, bulges included.
///
/// # Errors
///
/// [`VectorError::TooFewAnchors`] below two anchors,
/// [`VectorError::NotFinite`] when a coordinate is not a number.
pub fn bounds(anchors: &[Anchor], closed: bool) -> Result<Bounds, VectorError> {
    check(anchors)?;
    let mut result: Option<Bounds> = None;
    for [a, b, c, d] in segments(anchors, closed) {
        let rect = CubicBez::new(a.kurbo(), b.kurbo(), c.kurbo(), d.kurbo()).bounding_box();
        let found = Bounds {
            min: Pos::new(rect.x0 as f32, rect.y0 as f32),
            max: Pos::new(rect.x1 as f32, rect.y1 as f32),
        };
        result = Some(result.map_or(found, |r| r.union(found)));
    }
    result.ok_or(VectorError::TooFewAnchors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::VectorError;

    fn square() -> Vec<Anchor> {
        vec![
            Anchor::corner(Pos::new(0.0, 0.0)),
            Anchor::corner(Pos::new(10.0, 0.0)),
            Anchor::corner(Pos::new(10.0, 10.0)),
            Anchor::corner(Pos::new(0.0, 10.0)),
        ]
    }

    #[test]
    fn bounds_of_straight_square_is_the_square() {
        let b = bounds(&square(), true).unwrap();
        assert_eq!((b.min, b.max), (Pos::new(0.0, 0.0), Pos::new(10.0, 10.0)));
    }

    #[test]
    fn bounds_include_the_bulge_of_a_curve() {
        let anchors = vec![
            Anchor::smooth(Pos::new(0.0, 0.0), Pos::new(0.0, -20.0)),
            Anchor::smooth(Pos::new(10.0, 0.0), Pos::new(10.0, -20.0)),
        ];
        let b = bounds(&anchors, false).unwrap();
        assert!(b.min.y < -1.0, "the curve rises above its anchors: {b:?}");
        assert!(b.max.y > 1.0, "the curve dips below its anchors: {b:?}");
    }

    #[test]
    fn closed_path_has_one_more_segment_than_open() {
        let open = segments(&square(), false).len();
        let closed = segments(&square(), true).len();
        assert_eq!((open, closed), (3, 4));
    }

    #[test]
    fn symmetric_handle_mirrors_the_outgoing_one() {
        let a = Anchor::smooth(Pos::new(5.0, 5.0), Pos::new(8.0, 6.0));
        assert_eq!(a.handle_in, Pos::new(2.0, 4.0));
        assert!(a.smooth);
    }

    #[test]
    fn fewer_than_two_anchors_is_rejected() {
        assert_eq!(bounds(&[], false), Err(VectorError::TooFewAnchors));
        let one = [Anchor::corner(Pos::new(1.0, 1.0))];
        assert_eq!(bounds(&one, false), Err(VectorError::TooFewAnchors));
    }

    #[test]
    fn non_finite_coordinate_is_rejected() {
        let mut anchors = square();
        anchors[2].position.x = f32::NAN;
        assert_eq!(bounds(&anchors, true), Err(VectorError::NotFinite));
    }
}
