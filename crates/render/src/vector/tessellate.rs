//! Triangles of a shape: its fill and its outline.

use lyon::math::point;
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, LineCap, LineJoin, StrokeOptions,
    StrokeTessellator, StrokeVertex, VertexBuffers,
};
use prism_core::vector::{Anchor, Cap, Join, Pos, StrokeStyle, bounds, segments};

/// Largest distance, in scene pixels, between a curve and the straight
/// pieces that stand for it.
pub const TOLERANCE: f32 = 0.25;

/// Triangles in scene pixels: three indices per triangle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// Corners.
    pub vertices: Vec<[f32; 2]>,
    /// Corner numbers, three per triangle.
    pub indices: Vec<u32>,
}

/// Builds the lyon path of a shape; `None` when it is degenerate or holds a
/// coordinate that is not a number.
fn build_path(anchors: &[Anchor], closed: bool) -> Option<Path> {
    bounds(anchors, closed).ok()?;
    let at = |p: Pos| point(p.x, p.y);
    let mut builder = Path::builder();
    builder.begin(at(anchors.first()?.position));
    for [start, c1, c2, end] in segments(anchors, closed) {
        if c1 == start && c2 == end {
            builder.line_to(at(end));
        } else {
            builder.cubic_bezier_to(at(c1), at(c2), at(end));
        }
    }
    builder.end(closed);
    Some(builder.build())
}

fn collect(buffers: VertexBuffers<[f32; 2], u32>) -> Mesh {
    Mesh {
        vertices: buffers.vertices,
        indices: buffers.indices,
    }
}

/// Triangles covering the inside of a shape. An open shape is filled as if
/// closed. Empty for a degenerate shape.
pub fn fill_mesh(anchors: &[Anchor], closed: bool) -> Mesh {
    let Some(path) = build_path(anchors, closed) else {
        return Mesh::default();
    };
    let mut buffers: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
    let options = FillOptions::non_zero().with_tolerance(TOLERANCE);
    let result = FillTessellator::new().tessellate_path(
        &path,
        &options,
        &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| v.position().to_array()),
    );
    match result {
        Ok(_) => collect(buffers),
        Err(_) => Mesh::default(),
    }
}

/// Triangles covering the outline of a shape. Empty for a degenerate shape.
pub fn stroke_mesh(anchors: &[Anchor], closed: bool, style: &StrokeStyle) -> Mesh {
    let Some(path) = build_path(anchors, closed) else {
        return Mesh::default();
    };
    if !style.width.is_finite() || style.width <= 0.0 {
        return Mesh::default();
    }
    let cap = match style.cap {
        Cap::Butt => LineCap::Butt,
        Cap::Round => LineCap::Round,
        Cap::Square => LineCap::Square,
    };
    let join = match style.join {
        Join::Miter => LineJoin::Miter,
        Join::Round => LineJoin::Round,
        Join::Bevel => LineJoin::Bevel,
    };
    let options = StrokeOptions::default()
        .with_line_width(style.width)
        .with_line_cap(cap)
        .with_line_join(join)
        .with_tolerance(TOLERANCE);
    let mut buffers: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
    let result = StrokeTessellator::new().tessellate_path(
        &path,
        &options,
        &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| v.position().to_array()),
    );
    match result {
        Ok(_) => collect(buffers),
        Err(_) => Mesh::default(),
    }
}

#[cfg(test)]
mod tests {
    use prism_core::vector::{Anchor, Cap, Join, Pos, StrokeStyle};

    use super::*;

    fn area(mesh: &Mesh) -> f32 {
        mesh.indices
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize]);
                ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0
            })
            .sum()
    }

    fn square(side: f32) -> Vec<Anchor> {
        [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)]
            .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
            .to_vec()
    }

    fn circle(r: f32) -> Vec<Anchor> {
        // Handle length for a quarter circle: 4/3·tan(π/8)·r.
        let k = 0.552_284_8 * r;
        vec![
            Anchor::smooth(Pos::new(r, 0.0), Pos::new(r, k)),
            Anchor::smooth(Pos::new(0.0, r), Pos::new(-k, r)),
            Anchor::smooth(Pos::new(-r, 0.0), Pos::new(-r, -k)),
            Anchor::smooth(Pos::new(0.0, -r), Pos::new(k, -r)),
        ]
    }

    fn line(width: f32, cap: Cap) -> (Vec<Anchor>, StrokeStyle) {
        let anchors = vec![
            Anchor::corner(Pos::new(0.0, 0.0)),
            Anchor::corner(Pos::new(10.0, 0.0)),
        ];
        let style = StrokeStyle {
            width,
            cap,
            join: Join::Miter,
            dash: Vec::new(),
        };
        (anchors, style)
    }

    #[test]
    fn filled_square_covers_its_area() {
        let got = area(&fill_mesh(&square(10.0), true));
        assert!((got - 100.0).abs() < 0.01, "area {got}");
    }

    #[test]
    fn filled_curve_area_is_close_to_the_disc() {
        let got = area(&fill_mesh(&circle(10.0), true));
        assert!((300.0..316.0).contains(&got), "area {got}");
    }

    #[test]
    fn open_shape_fill_closes_implicitly() {
        let three = &square(10.0)[..3];
        let open = area(&fill_mesh(three, false));
        let closed = area(&fill_mesh(three, true));
        assert!((open - 50.0).abs() < 0.01 && (closed - open).abs() < 0.01);
    }

    #[test]
    fn stroke_of_a_line_has_the_area_of_a_rectangle() {
        let (anchors, style) = line(4.0, Cap::Butt);
        let got = area(&stroke_mesh(&anchors, false, &style));
        assert!((got - 40.0).abs() < 0.1, "area {got}");
    }

    #[test]
    fn round_caps_add_area() {
        let (anchors, style) = line(4.0, Cap::Round);
        assert!(area(&stroke_mesh(&anchors, false, &style)) > 40.5);
    }

    #[test]
    fn closed_stroke_has_no_gap() {
        let style = StrokeStyle {
            width: 2.0,
            ..StrokeStyle::default()
        };
        let got = area(&stroke_mesh(&square(10.0), true, &style));
        // 40 of perimeter, 2 wide, plus the four outer corner squares.
        assert!((got - 84.0).abs() < 4.2, "area {got}");
    }

    #[test]
    fn degenerate_shapes_give_empty_meshes() {
        let same = [
            Anchor::corner(Pos::new(1.0, 1.0)),
            Anchor::corner(Pos::new(1.0, 1.0)),
        ];
        let mut nan = square(10.0);
        nan[1].position.x = f32::NAN;
        let one = [Anchor::corner(Pos::new(1.0, 1.0))];
        let style = StrokeStyle::default();
        for shape in [&same[..], &nan[..], &one[..], &[][..]] {
            assert!(fill_mesh(shape, true).indices.is_empty());
            assert!(stroke_mesh(shape, true, &style).indices.is_empty());
        }
    }

    #[test]
    fn huge_coordinates_stay_bounded() {
        let mesh = fill_mesh(&circle(1.0e6), true);
        assert!(
            mesh.indices.len() / 3 < 100_000,
            "{} triangles",
            mesh.indices.len() / 3
        );
        assert!(!mesh.indices.is_empty());
    }
}
