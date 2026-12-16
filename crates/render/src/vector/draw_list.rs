//! The triangles of a scene, coloured, in drawing order.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use prism_core::vector::{Gradient, Item, ItemId, ItemKind, Paint, Scene, StrokeStyle};

use super::tessellate::{Mesh, fill_mesh, stroke_mesh};

/// A corner of a triangle, in scene pixels, with its premultiplied colour.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    /// Position in scene pixels.
    pub position: [f32; 2],
    /// Red, green, blue and alpha, with colour already multiplied by alpha.
    pub color: [f32; 4],
}

/// Everything to draw for one frame: triangles from back to front.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draw {
    /// Corners.
    pub vertices: Vec<Vertex>,
    /// Corner numbers, three per triangle.
    pub indices: Vec<u32>,
}

struct Entry {
    key: u64,
    fill: Mesh,
    stroke: Mesh,
}

/// Triangles of the shapes already tessellated, kept from one frame to the
/// next: a shape is tessellated again only when its points change.
#[derive(Default)]
pub struct MeshCache {
    entries: HashMap<ItemId, Entry>,
    tessellations: usize,
}

impl MeshCache {
    /// How many times a shape has been tessellated since the cache was made.
    pub fn tessellations(&self) -> usize {
        self.tessellations
    }

    fn meshes(&mut self, item: &Item) -> Option<(&Mesh, &Mesh)> {
        let ItemKind::Shape { anchors, closed } = &item.kind else {
            return None;
        };
        let key = shape_key(anchors, *closed, &item.appearance.stroke_style);
        let stale = self.entries.get(&item.id).is_none_or(|e| e.key != key);
        if stale {
            self.tessellations += 1;
            self.entries.insert(
                item.id,
                Entry {
                    key,
                    fill: fill_mesh(anchors, *closed),
                    stroke: stroke_mesh(anchors, *closed, &item.appearance.stroke_style),
                },
            );
        }
        self.entries.get(&item.id).map(|e| (&e.fill, &e.stroke))
    }
}

fn shape_key(anchors: &[prism_core::vector::Anchor], closed: bool, style: &StrokeStyle) -> u64 {
    let mut hasher = DefaultHasher::new();
    closed.hash(&mut hasher);
    for a in anchors {
        for v in [
            a.position.x,
            a.position.y,
            a.handle_in.x,
            a.handle_in.y,
            a.handle_out.x,
            a.handle_out.y,
        ] {
            v.to_bits().hash(&mut hasher);
        }
    }
    style.width.to_bits().hash(&mut hasher);
    std::mem::discriminant(&style.cap).hash(&mut hasher);
    std::mem::discriminant(&style.join).hash(&mut hasher);
    hasher.finish()
}

type Affine = [f32; 6];

/// `parent` after `child`: the child's placement, then the parent's.
fn compose(p: &Affine, c: &Affine) -> Affine {
    [
        p[0] * c[0] + p[2] * c[1],
        p[1] * c[0] + p[3] * c[1],
        p[0] * c[2] + p[2] * c[3],
        p[1] * c[2] + p[3] * c[3],
        p[0] * c[4] + p[2] * c[5] + p[4],
        p[1] * c[4] + p[3] * c[5] + p[5],
    ]
}

fn apply(t: &Affine, p: [f32; 2]) -> [f32; 2] {
    [
        t[0] * p[0] + t[2] * p[1] + t[4],
        t[1] * p[0] + t[3] * p[1] + t[5],
    ]
}

const IDENTITY: Affine = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// A paint, ready to colour the corners of a mesh.
enum Colouring<'a> {
    Solid([f32; 4]),
    Ramp(&'a Gradient),
}

fn colouring(paint: &Paint) -> Option<Colouring<'_>> {
    match paint {
        Paint::Solid { color } => Some(Colouring::Solid(*color)),
        Paint::Gradient(gradient) => Some(Colouring::Ramp(gradient)),
        // Animated sources are drawn from stage 6 on.
        Paint::Source { .. } => None,
    }
}

fn ramp_at(gradient: &Gradient, t: f32) -> [f32; 4] {
    let mut stops: Vec<&(f32, [f32; 4])> = gradient.stops.iter().collect();
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
        return [0.0; 4];
    };
    if t <= first.0 {
        return first.1;
    }
    if t >= last.0 {
        return last.1;
    }
    for pair in stops.windows(2) {
        let ((at0, c0), (at1, c1)) = (pair[0], pair[1]);
        if t >= *at0 && t <= *at1 {
            let k = if at1 > at0 {
                (t - at0) / (at1 - at0)
            } else {
                0.0
            };
            return std::array::from_fn(|i| c0[i] + (c1[i] - c0[i]) * k);
        }
    }
    last.1
}

fn push(
    out: &mut Draw,
    mesh: &Mesh,
    paint: &Colouring<'_>,
    opacity: f32,
    transform: &Affine,
    area: ([f32; 2], [f32; 2]),
) {
    if mesh.indices.is_empty() {
        return;
    }
    let base = out.vertices.len() as u32;
    for local in &mesh.vertices {
        let straight = match paint {
            Colouring::Solid(color) => *color,
            Colouring::Ramp(gradient) => {
                let (angle_sin, angle_cos) = gradient.angle.to_radians().sin_cos();
                let along = |p: [f32; 2]| p[0] * angle_cos + p[1] * angle_sin;
                let ([x0, y0], [x1, y1]) = area;
                let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(along);
                let low = corners.iter().copied().fold(f32::MAX, f32::min);
                let high = corners.iter().copied().fold(f32::MIN, f32::max);
                let t = if high > low {
                    (along(*local) - low) / (high - low)
                } else {
                    0.0
                };
                ramp_at(gradient, t)
            }
        };
        let alpha = straight[3] * opacity;
        out.vertices.push(Vertex {
            position: apply(transform, *local),
            color: [
                straight[0] * alpha,
                straight[1] * alpha,
                straight[2] * alpha,
                alpha,
            ],
        });
    }
    out.indices.extend(mesh.indices.iter().map(|i| base + i));
}

fn walk(items: &[Item], parent: &Affine, opacity: f32, cache: &mut MeshCache, out: &mut Draw) {
    for item in items {
        if !item.visible {
            continue;
        }
        let transform = compose(parent, &item.transform);
        let opacity = opacity * item.opacity.get();
        if opacity <= 0.0 {
            continue;
        }
        match &item.kind {
            ItemKind::Group { children, .. } => walk(children, &transform, opacity, cache, out),
            ItemKind::Shape { anchors, closed } => {
                let area = prism_core::vector::bounds(anchors, *closed)
                    .map(|b| ([b.min.x, b.min.y], [b.max.x, b.max.y]))
                    .unwrap_or_default();
                let state = item.appearance.active_state();
                let Some((fill, stroke)) = cache.meshes(item) else {
                    continue;
                };
                if let Some(paint) = state.fill.as_ref().and_then(colouring) {
                    push(out, fill, &paint, opacity, &transform, area);
                }
                if let Some(paint) = state.stroke.as_ref().and_then(colouring) {
                    push(out, stroke, &paint, opacity, &transform, area);
                }
            }
        }
    }
}

/// Triangles of every visible shape of `scene`, from back to front, each
/// with the colour of its active state.
pub fn draw_list(scene: &Scene, cache: &mut MeshCache) -> Draw {
    let mut out = Draw::default();
    walk(scene.items(), &IDENTITY, 1.0, cache, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use prism_core::vector::{Anchor, Gradient, ItemId, Paint, Pos, Scene};
    use prism_core::{MediaSource, Unit};

    use super::*;

    fn square(x: f32) -> Vec<Anchor> {
        [(x, 0.0), (x + 10.0, 0.0), (x + 10.0, 10.0), (x, 10.0)]
            .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
            .to_vec()
    }

    fn red() -> Option<Paint> {
        Some(Paint::Solid {
            color: [1.0, 0.0, 0.0, 1.0],
        })
    }

    fn filled(scene: &mut Scene, x: f32) -> ItemId {
        let id = scene.add_shape(None, "s", square(x), true).unwrap();
        scene.find_mut(id).unwrap().appearance = prism_core::vector::Appearance::new(red(), None);
        id
    }

    fn draw(scene: &Scene) -> Draw {
        draw_list(scene, &mut MeshCache::default())
    }

    #[test]
    fn solid_fill_gives_premultiplied_vertices() {
        let mut scene = Scene::new("s");
        let id = filled(&mut scene, 0.0);
        scene.find_mut(id).unwrap().opacity = Unit::new(0.5);
        let out = draw(&scene);
        assert!(!out.vertices.is_empty());
        assert!(out.vertices.iter().all(|v| v.color == [0.5, 0.0, 0.0, 0.5]));
    }

    #[test]
    fn back_to_front_order_is_kept() {
        let mut scene = Scene::new("s");
        filled(&mut scene, 0.0);
        filled(&mut scene, 100.0);
        let xs = |d: &Draw| -> Vec<f32> {
            d.indices
                .iter()
                .map(|&i| d.vertices[i as usize].position[0])
                .collect()
        };
        let out = xs(&draw(&scene));
        assert!(out[0] < 50.0 && out[out.len() - 1] > 50.0, "{out:?}");
        let first = scene.items()[0].id;
        scene
            .move_item(first, prism_core::vector::Placement::Front)
            .unwrap();
        let out = xs(&draw(&scene));
        assert!(out[0] > 50.0 && out[out.len() - 1] < 50.0, "{out:?}");
    }

    #[test]
    fn invisible_items_and_their_children_are_skipped() {
        let mut scene = Scene::new("s");
        let a = filled(&mut scene, 0.0);
        let b = filled(&mut scene, 20.0);
        let group = scene.group(&[a, b]).unwrap();
        scene.find_mut(group).unwrap().visible = false;
        assert!(draw(&scene).indices.is_empty());
        scene.find_mut(group).unwrap().visible = true;
        scene.find_mut(a).unwrap().visible = false;
        assert!(!draw(&scene).indices.is_empty());
        scene.find_mut(b).unwrap().opacity = Unit::ZERO;
        assert!(draw(&scene).indices.is_empty());
    }

    #[test]
    fn group_opacity_multiplies_children() {
        let mut scene = Scene::new("s");
        let a = filled(&mut scene, 0.0);
        scene.find_mut(a).unwrap().opacity = Unit::new(0.5);
        let group = scene.group(&[a]).unwrap();
        scene.find_mut(group).unwrap().opacity = Unit::new(0.5);
        let out = draw(&scene);
        assert!(
            out.vertices
                .iter()
                .all(|v| v.color == [0.25, 0.0, 0.0, 0.25])
        );
    }

    #[test]
    fn transform_is_applied_and_composed() {
        let mut scene = Scene::new("s");
        let a = filled(&mut scene, 0.0);
        scene.find_mut(a).unwrap().transform = [1.0, 0.0, 0.0, 1.0, 5.0, 0.0];
        let group = scene.group(&[a]).unwrap();
        scene.find_mut(group).unwrap().transform = [2.0, 0.0, 0.0, 2.0, 100.0, 0.0];
        let out = draw(&scene);
        let xs: Vec<f32> = out.vertices.iter().map(|v| v.position[0]).collect();
        let min = xs.iter().copied().fold(f32::MAX, f32::min);
        let max = xs.iter().copied().fold(f32::MIN, f32::max);
        // Child moves to 5..15, then the group scales by 2 and moves by 100.
        assert!(
            (min - 110.0).abs() < 1e-3 && (max - 130.0).abs() < 1e-3,
            "{min} {max}"
        );
    }

    #[test]
    fn source_fills_draw_nothing_yet() {
        let mut scene = Scene::new("s");
        let id = scene.add_shape(None, "s", square(0.0), true).unwrap();
        scene.find_mut(id).unwrap().appearance = prism_core::vector::Appearance::new(
            Some(Paint::Source {
                source: MediaSource::File {
                    path: "a.mov".into(),
                },
            }),
            None,
        );
        assert!(draw(&scene).indices.is_empty());
    }

    #[test]
    fn two_stop_gradient_interpolates_across_the_shape() {
        let mut scene = Scene::new("s");
        let id = scene.add_shape(None, "s", square(0.0), true).unwrap();
        scene.find_mut(id).unwrap().appearance = prism_core::vector::Appearance::new(
            Some(Paint::Gradient(Gradient {
                stops: vec![(0.0, [0.0, 0.0, 0.0, 1.0]), (1.0, [1.0, 1.0, 1.0, 1.0])],
                angle: 0.0,
            })),
            None,
        );
        let out = draw(&scene);
        for v in &out.vertices {
            let expected = v.position[0] / 10.0;
            assert!((v.color[0] - expected).abs() < 1e-4, "{v:?}");
        }
    }

    #[test]
    fn stroke_follows_fill_for_the_same_item() {
        let mut scene = Scene::new("s");
        let id = scene.add_shape(None, "s", square(0.0), true).unwrap();
        scene.find_mut(id).unwrap().appearance = prism_core::vector::Appearance::new(
            red(),
            Some(Paint::Solid {
                color: [1.0, 1.0, 1.0, 1.0],
            }),
        );
        let out = draw(&scene);
        let first_stroke = out
            .indices
            .iter()
            .position(|&i| out.vertices[i as usize].color == [1.0, 1.0, 1.0, 1.0])
            .unwrap();
        assert!(
            out.indices[..first_stroke]
                .iter()
                .all(|&i| out.vertices[i as usize].color == [1.0, 0.0, 0.0, 1.0])
        );
        assert!(first_stroke > 0);
    }

    #[test]
    fn unchanged_shapes_are_not_tessellated_again() {
        let mut scene = Scene::new("s");
        let a = filled(&mut scene, 0.0);
        filled(&mut scene, 50.0);
        let mut cache = MeshCache::default();
        draw_list(&scene, &mut cache);
        let after_first = cache.tessellations();
        assert_eq!(after_first, 2);
        draw_list(&scene, &mut cache);
        assert_eq!(cache.tessellations(), after_first);
        if let prism_core::vector::ItemKind::Shape { anchors, .. } =
            &mut scene.find_mut(a).unwrap().kind
        {
            anchors[2].position.x += 1.0;
        }
        draw_list(&scene, &mut cache);
        assert_eq!(cache.tessellations(), after_first + 1);
    }

    #[test]
    fn empty_scene_gives_an_empty_draw() {
        let out = draw(&Scene::new("s"));
        assert!(out.vertices.is_empty() && out.indices.is_empty());
    }
}
