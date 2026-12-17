//! Vector drawings from outside, read as SVG (an open format): the
//! clipboard of other drawing programs and `.svg` files. Groups are kept,
//! paths become shapes with their fill, outline, dashes and opacity.
//! Text, embedded images, filters and masks are left out.

use prism_core::Unit;
use prism_core::vector::{
    Anchor, Appearance, Cap, Gradient, Item, ItemId, Join, Paint, Pos, Scene, StrokeStyle,
};
use usvg::tiny_skia_path::{PathSegment, Point};
use usvg::{Node, Options, Tree};

/// The SVG document inside `text`, when it holds one: the text of a file,
/// or markup copied from a program that wraps it.
pub(crate) fn find_svg(text: &str) -> Option<&str> {
    let start = text.find("<svg")?;
    let end = text.rfind("</svg>").map_or(text.len(), |at| at + 6);
    (end > start).then(|| &text[start..end])
}

/// Items drawn by `svg`, centered in a drawing of `size` and, when bigger
/// than it, reduced to fit. `None` when the text is not a drawing or draws
/// nothing.
pub(crate) fn read(svg: &str, size: Pos) -> Option<Vec<Item>> {
    let tree = Tree::from_str(svg, &Options::default()).ok()?;
    let area = tree.root().abs_bounding_box();
    let (w, h) = (area.width(), area.height());
    if !(w.is_finite() && h.is_finite()) || (w <= 0.0 && h <= 0.0) {
        return None;
    }
    let scale = if w > size.x || h > size.y {
        (size.x / w.max(1e-3)).min(size.y / h.max(1e-3))
    } else {
        1.0
    };
    let (cx, cy) = (area.x() + w / 2.0, area.y() + h / 2.0);
    let place = Place {
        scale,
        dx: size.x / 2.0 - cx * scale,
        dy: size.y / 2.0 - cy * scale,
    };
    let mut scene = Scene::new("svg");
    let ids = children(&mut scene, tree.root().children(), &place);
    if ids.is_empty() {
        return None;
    }
    Some(
        ids.into_iter()
            .filter_map(|id| scene.find(id).cloned())
            .collect(),
    )
}

/// Where the drawing lands: a scale, then a move.
struct Place {
    scale: f32,
    dx: f32,
    dy: f32,
}

impl Place {
    fn point(&self, transform: usvg::Transform, p: Point) -> Pos {
        let x = transform.sx * p.x + transform.kx * p.y + transform.tx;
        let y = transform.ky * p.x + transform.sy * p.y + transform.ty;
        Pos::new(x * self.scale + self.dx, y * self.scale + self.dy)
    }
}

/// Adds the items of `nodes` at the top of `scene`; returns their ids.
fn children(scene: &mut Scene, nodes: &[Node], place: &Place) -> Vec<ItemId> {
    let mut ids = Vec::new();
    for node in nodes {
        match node {
            Node::Group(group) => {
                let inner = children(scene, group.children(), place);
                if inner.is_empty() {
                    continue;
                }
                let Ok(id) = scene.group(&inner) else {
                    continue;
                };
                if let Some(item) = scene.find_mut(id) {
                    if !group.id().is_empty() {
                        item.name = group.id().to_owned();
                    }
                    item.opacity = Unit::new(group.opacity().get());
                }
                ids.push(id);
            }
            Node::Path(path) => {
                if let Some(id) = shape(scene, path, place) {
                    ids.push(id);
                }
            }
            Node::Image(_) | Node::Text(_) => {}
        }
    }
    ids
}

/// One path as a shape, or as a group of shapes when it has several
/// sub-paths.
fn shape(scene: &mut Scene, path: &usvg::Path, place: &Place) -> Option<ItemId> {
    let transform = path.abs_transform();
    let parts = sub_paths(path.data(), |p| place.point(transform, p));
    let name = if path.id().is_empty() {
        "Tracé"
    } else {
        path.id()
    };
    let (fill, stroke) = paints(path);
    let mut style = StrokeStyle::default();
    if let Some(s) = path.stroke() {
        style = StrokeStyle {
            width: s.width().get() * place.scale * transform.sx.hypot(transform.ky),
            cap: match s.linecap() {
                usvg::LineCap::Butt => Cap::Butt,
                usvg::LineCap::Round => Cap::Round,
                usvg::LineCap::Square => Cap::Square,
            },
            join: match s.linejoin() {
                usvg::LineJoin::Round => Join::Round,
                usvg::LineJoin::Bevel => Join::Bevel,
                _ => Join::Miter,
            },
            dash: s
                .dasharray()
                .map(|d| d.iter().map(|v| v * place.scale).collect())
                .unwrap_or_default(),
        };
    }
    let mut ids = Vec::new();
    for (anchors, closed) in parts {
        let Ok(id) = scene.add_shape(None, name, anchors, closed) else {
            continue;
        };
        if let Some(item) = scene.find_mut(id) {
            item.appearance = Appearance::new(fill.clone(), stroke.clone());
            item.appearance.stroke_style = style.clone();
            item.visible = path.is_visible();
        }
        ids.push(id);
    }
    match ids.as_slice() {
        [] => None,
        [one] => Some(*one),
        many => {
            let id = scene.group(many).ok()?;
            if let Some(item) = scene.find_mut(id) {
                item.name = name.to_owned();
            }
            Some(id)
        }
    }
}

fn color(c: usvg::Color, alpha: f32) -> [f32; 4] {
    [
        f32::from(c.red) / 255.0,
        f32::from(c.green) / 255.0,
        f32::from(c.blue) / 255.0,
        alpha,
    ]
}

fn gradient(stops: &[usvg::Stop], opacity: f32, angle: f32) -> Paint {
    Paint::Gradient(Gradient {
        stops: stops
            .iter()
            .map(|s| {
                (
                    s.offset().get(),
                    color(s.color(), s.opacity().get() * opacity),
                )
            })
            .collect(),
        angle,
    })
}

fn paint(paint: &usvg::Paint, opacity: f32) -> Option<Paint> {
    match paint {
        usvg::Paint::Color(c) => Some(Paint::Solid {
            color: color(*c, opacity),
        }),
        usvg::Paint::LinearGradient(g) => {
            let angle = (g.y2() - g.y1()).atan2(g.x2() - g.x1()).to_degrees();
            Some(gradient(g.stops(), opacity, angle))
        }
        usvg::Paint::RadialGradient(g) => Some(gradient(g.stops(), opacity, 0.0)),
        usvg::Paint::Pattern(_) => None,
    }
}

/// Fill and outline paints of a path.
fn paints(path: &usvg::Path) -> (Option<Paint>, Option<Paint>) {
    (
        path.fill()
            .and_then(|f| paint(f.paint(), f.opacity().get())),
        path.stroke()
            .and_then(|s| paint(s.paint(), s.opacity().get())),
    )
}

/// The sub-paths of `data` as anchors, each with whether it is closed.
/// Quadratic curves are raised to cubic ones.
fn sub_paths(
    data: &usvg::tiny_skia_path::Path,
    map: impl Fn(Point) -> Pos,
) -> Vec<(Vec<Anchor>, bool)> {
    let mut done = Vec::new();
    let mut anchors: Vec<Anchor> = Vec::new();
    let flush = |anchors: &mut Vec<Anchor>, done: &mut Vec<(Vec<Anchor>, bool)>, closed: bool| {
        let mut list = std::mem::take(anchors);
        if closed
            && list.len() > 2
            && let (Some(first), Some(last)) = (list.first().copied(), list.last().copied())
            && (first.position.x - last.position.x).abs() < 1e-3
            && (first.position.y - last.position.y).abs() < 1e-3
        {
            list[0].handle_in = last.handle_in;
            list.pop();
        }
        if list.len() > 1 {
            done.push((list, closed));
        }
    };
    let last_position = |anchors: &Vec<Anchor>| anchors.last().map(|a| a.position);
    for segment in data.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                flush(&mut anchors, &mut done, false);
                anchors.push(Anchor::corner(map(p)));
            }
            PathSegment::LineTo(p) => anchors.push(Anchor::corner(map(p))),
            PathSegment::QuadTo(c, p) => {
                let (Some(from), control, to) = (last_position(&anchors), map(c), map(p)) else {
                    continue;
                };
                let lift = |a: Pos, b: Pos| {
                    Pos::new(a.x + (b.x - a.x) * 2.0 / 3.0, a.y + (b.y - a.y) * 2.0 / 3.0)
                };
                if let Some(last) = anchors.last_mut() {
                    last.handle_out = lift(from, control);
                }
                anchors.push(Anchor {
                    position: to,
                    handle_in: lift(to, control),
                    handle_out: to,
                    smooth: false,
                });
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let to = map(p);
                if let Some(last) = anchors.last_mut() {
                    last.handle_out = map(c1);
                }
                anchors.push(Anchor {
                    position: to,
                    handle_in: map(c2),
                    handle_out: to,
                    smooth: false,
                });
            }
            PathSegment::Close => flush(&mut anchors, &mut done, true),
        }
    }
    flush(&mut anchors, &mut done, false);
    done
}

/// `items` as an SVG document of `size`, for other programs to paste.
/// Fills, outlines, dashes, opacity and groups are written; gradients keep
/// their stops, and media fills are left out.
pub(crate) fn write(items: &[Item], size: Pos) -> String {
    use std::fmt::Write as _;
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{0}" height="{1}" viewBox="0 0 {0} {1}">"#,
        size.x, size.y
    );
    let mut defs = String::new();
    for item in items {
        write_item(&mut out, &mut defs, item);
    }
    if !defs.is_empty() {
        let _ = write!(out, "<defs>{defs}</defs>");
    }
    out.push_str("</svg>");
    out
}

fn hex(c: [f32; 4]) -> String {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(c[0]), byte(c[1]), byte(c[2]))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

fn paint_attr(paint: Option<&Paint>, name: &str, defs: &mut String, out: &mut String) {
    use std::fmt::Write as _;
    match paint {
        Some(Paint::Solid { color }) => {
            let _ = write!(out, r#" {name}="{}""#, hex(*color));
            if color[3] < 1.0 {
                let _ = write!(out, r#" {name}-opacity="{}""#, color[3]);
            }
        }
        Some(Paint::Gradient(g)) => {
            let id = format!("g{}-{name}", defs.len());
            let angle = g.angle.to_radians();
            let (cos, sin) = (angle.cos() / 2.0, angle.sin() / 2.0);
            let _ = write!(
                defs,
                r#"<linearGradient id="{id}" x1="{}" y1="{}" x2="{}" y2="{}">"#,
                0.5 - cos,
                0.5 - sin,
                0.5 + cos,
                0.5 + sin
            );
            for (at, c) in &g.stops {
                let _ = write!(
                    defs,
                    r#"<stop offset="{at}" stop-color="{}" stop-opacity="{}"/>"#,
                    hex(*c),
                    c[3]
                );
            }
            defs.push_str("</linearGradient>");
            let _ = write!(out, r#" {name}="url(#{id})""#);
        }
        _ => {
            let _ = write!(out, r#" {name}="none""#);
        }
    }
}

fn write_item(out: &mut String, defs: &mut String, item: &Item) {
    use prism_core::vector::ItemKind;
    use std::fmt::Write as _;
    let mut common = format!(r#" id="{}""#, escape(&item.name));
    if !item.visible {
        common.push_str(r#" display="none""#);
    }
    if item.opacity.get() < 1.0 {
        let _ = write!(common, r#" opacity="{}""#, item.opacity.get());
    }
    match &item.kind {
        ItemKind::Group { children, .. } => {
            let _ = write!(out, "<g{common}>");
            for child in children {
                write_item(out, defs, child);
            }
            out.push_str("</g>");
        }
        ItemKind::Shape { anchors, closed } => {
            let mut d = String::new();
            for (index, a) in anchors.iter().enumerate() {
                if index == 0 {
                    let _ = write!(d, "M{} {}", a.position.x, a.position.y);
                }
            }
            for [_, b, c, e] in prism_core::vector::segments(anchors, *closed) {
                let _ = write!(d, "C{} {} {} {} {} {}", b.x, b.y, c.x, c.y, e.x, e.y);
            }
            if *closed {
                d.push('Z');
            }
            let state = item.appearance.active_state();
            // One element per paint, fills then outlines, back to front.
            let layers: Vec<(Option<&Paint>, Option<&Paint>)> = state
                .fills
                .iter()
                .map(|f| (Some(f), None))
                .chain(state.strokes.iter().map(|s| (None, Some(s))))
                .collect();
            let layers = if layers.is_empty() {
                vec![(None, None)]
            } else {
                layers
            };
            let several = layers.len() > 1;
            if several {
                let _ = write!(out, "<g{common}>");
            }
            for (fill, stroke) in layers {
                let _ = write!(out, r#"<path d="{d}""#);
                if !several {
                    out.push_str(&common);
                }
                paint_attr(fill, "fill", defs, out);
                paint_attr(stroke, "stroke", defs, out);
                if stroke.is_some() {
                    let style = &item.appearance.stroke_style;
                    let _ = write!(out, r#" stroke-width="{}""#, style.width);
                    let cap = match style.cap {
                        Cap::Butt => "butt",
                        Cap::Round => "round",
                        Cap::Square => "square",
                    };
                    let join = match style.join {
                        Join::Miter => "miter",
                        Join::Round => "round",
                        Join::Bevel => "bevel",
                    };
                    let _ = write!(out, r#" stroke-linecap="{cap}" stroke-linejoin="{join}""#);
                    if !style.dash.is_empty() {
                        let list: Vec<String> = style.dash.iter().map(f32::to_string).collect();
                        let _ = write!(out, r#" stroke-dasharray="{}""#, list.join(" "));
                    }
                }
                out.push_str("/>");
            }
            if several {
                out.push_str("</g>");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use prism_core::vector::{ItemKind, Paint, Pos};

    use super::{find_svg, read, write};

    const SIZE: Pos = Pos {
        x: 1000.0,
        y: 500.0,
    };

    fn wrap(body: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">{body}</svg>"#)
    }

    #[test]
    fn svg_is_found_inside_other_markup() {
        assert!(find_svg("bonjour").is_none());
        let svg = wrap("");
        assert_eq!(
            find_svg(&format!("<meta><div>{svg}</div>")),
            Some(svg.as_str())
        );
    }

    #[test]
    fn a_path_becomes_a_shape_with_its_fill_and_lands_in_the_middle() {
        let items = read(
            &wrap(r##"<rect x="0" y="0" width="100" height="100" fill="#ff0000"/>"##),
            SIZE,
        )
        .unwrap();
        assert_eq!(items.len(), 1);
        let item = &items[0];
        assert_eq!(
            item.appearance.active_state().fill().cloned(),
            Some(Paint::Solid {
                color: [1.0, 0.0, 0.0, 1.0]
            })
        );
        let ItemKind::Shape { anchors, closed } = &item.kind else {
            panic!("a shape");
        };
        assert!(*closed);
        let xs: Vec<f32> = anchors.iter().map(|a| a.position.x).collect();
        let ys: Vec<f32> = anchors.iter().map(|a| a.position.y).collect();
        assert!((xs.iter().cloned().fold(f32::MAX, f32::min) - 450.0).abs() < 0.01);
        assert!((ys.iter().cloned().fold(f32::MAX, f32::min) - 200.0).abs() < 0.01);
    }

    #[test]
    fn groups_stay_groups_and_keep_their_name() {
        let items = read(
            &wrap(
                r#"<g id="logo" opacity="0.5"><rect width="10" height="10"/><circle cx="50" cy="50" r="5"/></g>"#,
            ),
            SIZE,
        )
        .unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "logo");
        assert_eq!(items[0].children().len(), 2);
        assert!((items[0].opacity.get() - 0.5).abs() < 1e-3);
    }

    #[test]
    fn a_curve_keeps_its_handles_and_a_stroke_its_style() {
        let items = read(
            &wrap(
                r##"<path d="M 0 0 C 0 50 50 50 50 0" fill="none" stroke="#00ff00" stroke-width="4" stroke-linecap="round" stroke-dasharray="6 2"/>"##,
            ),
            SIZE,
        )
        .unwrap();
        let item = &items[0];
        let ItemKind::Shape { anchors, closed } = &item.kind else {
            panic!("a shape");
        };
        assert!(!*closed);
        assert_eq!(anchors.len(), 2);
        assert_ne!(anchors[0].handle_out, anchors[0].position);
        assert_ne!(anchors[1].handle_in, anchors[1].position);
        assert_eq!(item.appearance.active_state().fill().cloned(), None);
        let style = &item.appearance.stroke_style;
        assert!((style.width - 4.0).abs() < 1e-3);
        assert_eq!(style.cap, prism_core::vector::Cap::Round);
        assert_eq!(style.dash, vec![6.0, 2.0]);
    }

    #[test]
    fn a_drawing_bigger_than_the_scene_is_reduced_to_fit() {
        let items = read(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4000" height="2000"><rect width="4000" height="2000"/></svg>"#,
            SIZE,
        )
        .unwrap();
        let ItemKind::Shape { anchors, .. } = &items[0].kind else {
            panic!("a shape");
        };
        let max_x = anchors
            .iter()
            .map(|a| a.position.x)
            .fold(f32::MIN, f32::max);
        assert!((max_x - 1000.0).abs() < 0.01);
    }

    #[test]
    fn what_is_not_a_drawing_gives_nothing() {
        assert!(read("<svg", SIZE).is_none());
        assert!(read(&wrap(""), SIZE).is_none());
    }

    #[test]
    fn what_is_written_reads_back_with_its_groups_and_colors() {
        let source = wrap(
            r##"<g id="duo"><rect width="10" height="10" fill="#336699"/><path d="M 20 20 L 40 40" stroke="#ff8000" stroke-width="3"/></g>"##,
        );
        let items = read(&source, SIZE).unwrap();
        let text = write(&items, SIZE);
        let again = read(&text, SIZE).unwrap();
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].name, "duo");
        assert_eq!(again[0].children().len(), 2);
        assert_eq!(
            again[0].children()[0]
                .appearance
                .active_state()
                .fill()
                .cloned(),
            items[0].children()[0]
                .appearance
                .active_state()
                .fill()
                .cloned()
        );
    }

    #[test]
    fn a_shape_with_several_paints_is_written_as_one_path_per_paint_back_to_front() {
        let mut items = read(
            &wrap(r##"<rect width="10" height="10" fill="#ff0000"/>"##),
            SIZE,
        )
        .unwrap();
        let blue = Paint::Solid {
            color: [0.0, 0.0, 1.0, 1.0],
        };
        let state = items[0].appearance.active_state_mut();
        state.fills.push(blue.clone());
        state.strokes.push(blue);
        let text = write(&items, SIZE);
        assert_eq!(text.matches("<path").count(), 3, "{text}");
        assert!(text.contains("<g"), "the paints of one shape stay together");
        let red = text.find("#ff0000").or_else(|| text.find("rgb(255,0,0)"));
        let blue = text.rfind("#0000ff").or_else(|| text.rfind("rgb(0,0,255)"));
        assert!(red < blue, "the back paint comes first: {text}");
    }
}
