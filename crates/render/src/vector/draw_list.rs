//! The triangles of a scene, coloured, in drawing order.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use std::ops::Range;

use prism_core::vector::{Gradient, Item, ItemId, ItemKind, Paint, Scene, Stack, StrokeStyle};
use prism_core::{BlendMode, MediaSource};

use super::tessellate::{Mesh, fill_mesh, stroke_mesh};

/// A corner of a triangle, in scene pixels, with its premultiplied colour.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    /// Position in scene pixels.
    pub position: [f32; 2],
    /// Where the image of an animated paint is read, `0.0..=1.0` across
    /// the area the paint covers; unused by the other paints.
    pub uv: [f32; 2],
    /// Red, green, blue and alpha, with colour already multiplied by alpha.
    pub color: [f32; 4],
}

/// A run of triangles drawn with the same image.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    /// The animated source whose image colours the triangles, as an
    /// index into [`Draw::sources`]; `None` for plain colours.
    pub source: Option<usize>,
    /// How they combine with what is already drawn.
    pub blend: BlendMode,
    /// Which of [`Draw::indices`] they use.
    pub indices: Range<u32>,
}

/// Everything to draw for one frame: triangles from back to front.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draw {
    /// Corners.
    pub vertices: Vec<Vertex>,
    /// Corner numbers, three per triangle.
    pub indices: Vec<u32>,
    /// The triangles in drawing order, grouped by the image they need.
    pub batches: Vec<Batch>,
    /// The animated sources of the batches, in order of first use.
    pub sources: Vec<MediaSource>,
}

impl Draw {
    /// Puts the triangles of `other` after those of this draw, so they
    /// are drawn over them.
    pub fn append(&mut self, other: Draw) {
        let base = self.vertices.len() as u32;
        let at = self.indices.len() as u32;
        let first_source = self.sources.len();
        self.vertices.extend(other.vertices);
        self.indices
            .extend(other.indices.into_iter().map(|i| i + base));
        self.batches
            .extend(other.batches.into_iter().map(|b| Batch {
                source: b.source.map(|s| s + first_source),
                blend: b.blend,
                indices: b.indices.start + at..b.indices.end + at,
            }));
        self.sources.extend(other.sources);
    }

    /// Moves every triangle by `(dx, dy)` scene pixels. Where an animated
    /// paint is read does not move: it follows the corners' own `uv`.
    pub fn translate(&mut self, dx: f32, dy: f32) {
        for vertex in &mut self.vertices {
            vertex.position[0] += dx;
            vertex.position[1] += dy;
        }
    }

    /// Multiplies the opacity of every triangle by `opacity` (colours are
    /// premultiplied).
    pub fn fade(&mut self, opacity: f32) {
        if opacity < 1.0 {
            for vertex in &mut self.vertices {
                vertex.color = vertex.color.map(|c| c * opacity);
            }
        }
    }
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
    /// The image of the source with this index in [`Draw::sources`].
    Image(usize),
}

fn colouring<'a>(paint: &'a Paint, sources: &mut Vec<MediaSource>) -> Colouring<'a> {
    match paint {
        Paint::Solid { color } => Colouring::Solid(*color),
        Paint::Gradient(gradient) => Colouring::Ramp(gradient),
        Paint::Source { source } => {
            let index = sources.iter().position(|s| s == source).unwrap_or_else(|| {
                sources.push(source.clone());
                sources.len() - 1
            });
            Colouring::Image(index)
        }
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
    blend: BlendMode,
    transform: &Affine,
    area: ([f32; 2], [f32; 2]),
) {
    if mesh.indices.is_empty() {
        return;
    }
    let base = out.vertices.len() as u32;
    let first_index = out.indices.len() as u32;
    for local in &mesh.vertices {
        let ([x0, y0], [x1, y1]) = area;
        let mut uv = [0.0; 2];
        let straight = match paint {
            Colouring::Solid(color) => *color,
            Colouring::Ramp(gradient) => {
                let (angle_sin, angle_cos) = gradient.angle.to_radians().sin_cos();
                let along = |p: [f32; 2]| p[0] * angle_cos + p[1] * angle_sin;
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
            Colouring::Image(_) => {
                let across = |v: f32, low: f32, high: f32| {
                    if high > low {
                        (v - low) / (high - low)
                    } else {
                        0.0
                    }
                };
                uv = [across(local[0], x0, x1), across(local[1], y0, y1)];
                // The image brings its own colour: the vertex only carries
                // the opacity.
                [1.0; 4]
            }
        };
        let alpha = straight[3] * opacity;
        out.vertices.push(Vertex {
            position: apply(transform, *local),
            uv,
            color: [
                straight[0] * alpha,
                straight[1] * alpha,
                straight[2] * alpha,
                alpha,
            ],
        });
    }
    out.indices.extend(mesh.indices.iter().map(|i| base + i));
    let end = out.indices.len() as u32;
    let source = match paint {
        Colouring::Image(index) => Some(*index),
        _ => None,
    };
    // Triangles that blend are drawn in several passes, so each shape is its
    // own batch: what is drawn after it sees it whole.
    match out.batches.last_mut() {
        Some(last)
            if last.source == source && last.blend == blend && blend == BlendMode::Normal =>
        {
            last.indices.end = end;
        }
        _ => out.batches.push(Batch {
            source,
            blend,
            indices: first_index..end,
        }),
    }
}

/// What a group paints its members with, in place of their own paint.
#[derive(Clone)]
struct Inherited {
    fills: Vec<Paint>,
    strokes: Vec<Paint>,
    /// Where the paint is spread: the bounds of the group.
    area: ([f32; 2], [f32; 2]),
}

/// An item changing state: the state it leaves and how far the change has
/// gone, from `0.0` (still the old one) to `1.0` (done).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StateFade {
    /// The item.
    pub item: ItemId,
    /// Index of the state being left.
    pub from: usize,
    /// Progress of the change.
    pub progress: f32,
}

struct Walk<'a> {
    scene: &'a Scene,
    fades: &'a [StateFade],
}

#[allow(clippy::too_many_arguments)]
fn walk(
    ctx: &Walk<'_>,
    items: &[Item],
    parent: &Affine,
    opacity: f32,
    blend: BlendMode,
    inherited: Option<&Inherited>,
    cache: &mut MeshCache,
    out: &mut Draw,
) {
    for item in items {
        if !item.visible {
            continue;
        }
        // A group's mode is the one of its members, unless they have their own.
        let blend = if item.blend_mode == BlendMode::Normal {
            blend
        } else {
            item.blend_mode
        };
        let transform = compose(parent, &item.transform);
        let opacity = opacity * item.opacity.get();
        if opacity <= 0.0 {
            continue;
        }
        let states = item.appearance.states();
        let active = item.appearance.active();
        // While an item changes state, the old one is drawn in full and
        // the new one over it, as faded in as the change has gone.
        let fade = ctx
            .fades
            .iter()
            .find(|f| f.item == item.id && f.from != active && f.from < states.len())
            .filter(|f| f.progress < 1.0);
        let mut passes = Vec::with_capacity(2);
        if let Some(fade) = fade {
            passes.push((fade.from, 1.0));
            passes.push((active, fade.progress.clamp(0.0, 1.0)));
        } else {
            passes.push((active, 1.0));
        }
        for (index, weight) in passes {
            let opacity = opacity * weight;
            if opacity <= 0.0 {
                continue;
            }
            let state = &states[index];
            match &item.kind {
                ItemKind::Group { children, .. } => {
                    // A group that paints replaces the paint of its
                    // members, spread over the group as a whole.
                    let own_fills: Vec<Paint> = state.visible(Stack::Fills).cloned().collect();
                    let own_strokes: Vec<Paint> = state.visible(Stack::Strokes).cloned().collect();
                    let own =
                        (!own_fills.is_empty() || !own_strokes.is_empty()).then(|| Inherited {
                            fills: if own_fills.is_empty() {
                                inherited.map(|i| i.fills.clone()).unwrap_or_default()
                            } else {
                                own_fills
                            },
                            strokes: if own_strokes.is_empty() {
                                inherited.map(|i| i.strokes.clone()).unwrap_or_default()
                            } else {
                                own_strokes
                            },
                            area: ctx
                                .scene
                                .bounds_of(item.id)
                                .map(|b| ([b.min.x, b.min.y], [b.max.x, b.max.y]))
                                .unwrap_or_default(),
                        });
                    let passed = own.as_ref().or(inherited);
                    walk(
                        ctx, children, &transform, opacity, blend, passed, cache, out,
                    );
                }
                ItemKind::Shape { anchors, closed } => {
                    let own_area = prism_core::vector::bounds(anchors, *closed)
                        .map(|b| ([b.min.x, b.min.y], [b.max.x, b.max.y]))
                        .unwrap_or_default();
                    let Some((fill, stroke)) = cache.meshes(item) else {
                        continue;
                    };
                    // A group's paint replaces its members', one stack at a
                    // time; every paint of the stack is drawn, back first.
                    let shown_fills: Vec<&Paint> = state.visible(Stack::Fills).collect();
                    let shown_strokes: Vec<&Paint> = state.visible(Stack::Strokes).collect();
                    let (fills, fill_area): (Vec<&Paint>, _) =
                        match inherited.filter(|i| !i.fills.is_empty()) {
                            Some(i) => (i.fills.iter().collect(), i.area),
                            None => (shown_fills, own_area),
                        };
                    let (strokes, stroke_area): (Vec<&Paint>, _) =
                        match inherited.filter(|i| !i.strokes.is_empty()) {
                            Some(i) => (i.strokes.iter().collect(), i.area),
                            None => (shown_strokes, own_area),
                        };
                    for paint in fills {
                        let paint = colouring(paint, &mut out.sources);
                        push(out, fill, &paint, opacity, blend, &transform, fill_area);
                    }
                    for paint in strokes {
                        let paint = colouring(paint, &mut out.sources);
                        push(out, stroke, &paint, opacity, blend, &transform, stroke_area);
                    }
                }
            }
        }
    }
}

/// Triangles of every visible shape of `scene`, from back to front, each
/// with the colour of its active state.
pub fn draw_list(scene: &Scene, cache: &mut MeshCache) -> Draw {
    draw_list_fading(scene, cache, &[])
}

/// [`draw_list`], with the items of `fades` changing state.
pub fn draw_list_fading(scene: &Scene, cache: &mut MeshCache, fades: &[StateFade]) -> Draw {
    let mut out = Draw::default();
    let ctx = Walk { scene, fades };
    walk(
        &ctx,
        scene.items(),
        &IDENTITY,
        1.0,
        BlendMode::Normal,
        None,
        cache,
        &mut out,
    );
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
    fn every_fill_and_stroke_of_the_stack_is_drawn_back_first() {
        let mut scene = Scene::new("s");
        let id = filled(&mut scene, 0.0);
        let blue = Paint::Solid {
            color: [0.0, 0.0, 1.0, 1.0],
        };
        let state = scene.find_mut(id).unwrap().appearance.active_state_mut();
        state.fills.push(blue.clone());
        state.strokes.push(blue);
        let out = draw(&scene);
        let first = out.vertices[out.indices[0] as usize].color;
        let last = out.vertices[*out.indices.last().unwrap() as usize].color;
        assert_eq!(first, [1.0, 0.0, 0.0, 1.0], "the back fill is drawn first");
        assert_eq!(last, [0.0, 0.0, 1.0, 1.0], "the front stroke is drawn last");
        let reds = out
            .vertices
            .iter()
            .filter(|v| v.color == [1.0, 0.0, 0.0, 1.0])
            .count();
        let blues = out
            .vertices
            .iter()
            .filter(|v| v.color == [0.0, 0.0, 1.0, 1.0])
            .count();
        assert!(
            reds > 0 && blues > reds,
            "a fill and a stroke in blue came after the red fill"
        );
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

    fn camera(name: &str) -> MediaSource {
        MediaSource::Camera {
            id: name.to_owned(),
            name: name.to_owned(),
        }
    }

    fn painted(source: MediaSource) -> Option<Paint> {
        Some(Paint::Source { source })
    }

    #[test]
    fn a_source_fill_reads_its_image_across_the_bounds_of_the_shape() {
        let mut scene = Scene::new("s");
        let id = scene.add_shape(None, "s", square(20.0), true).unwrap();
        scene.find_mut(id).unwrap().appearance =
            prism_core::vector::Appearance::new(painted(camera("a")), None);
        scene.find_mut(id).unwrap().opacity = Unit::new(0.5);
        let out = draw(&scene);
        assert_eq!(out.sources, vec![camera("a")]);
        assert_eq!(out.batches.len(), 1);
        assert_eq!(out.batches[0].source, Some(0));
        assert_eq!(out.batches[0].indices, 0..out.indices.len() as u32);
        for v in &out.vertices {
            let expected = [(v.position[0] - 20.0) / 10.0, v.position[1] / 10.0];
            assert!((v.uv[0] - expected[0]).abs() < 1e-4, "{v:?}");
            assert!((v.uv[1] - expected[1]).abs() < 1e-4, "{v:?}");
            assert_eq!(v.color, [0.5; 4], "the vertex only carries the opacity");
        }
    }

    #[test]
    fn batches_follow_the_drawing_order_and_share_a_source_when_next_to_each_other() {
        let mut scene = Scene::new("s");
        let mut add = |x: f32, paint: Option<Paint>| {
            let id = scene.add_shape(None, "s", square(x), true).unwrap();
            scene.find_mut(id).unwrap().appearance =
                prism_core::vector::Appearance::new(paint, None);
        };
        add(0.0, painted(camera("a")));
        add(20.0, painted(camera("a")));
        add(40.0, red());
        add(60.0, painted(camera("b")));
        add(80.0, painted(camera("a")));
        let out = draw(&scene);
        let sources: Vec<Option<usize>> = out.batches.iter().map(|b| b.source).collect();
        assert_eq!(sources, vec![Some(0), None, Some(1), Some(0)]);
        assert_eq!(out.sources, vec![camera("a"), camera("b")]);
        let mut next = 0;
        for batch in &out.batches {
            assert_eq!(batch.indices.start, next, "no gap, no overlap");
            next = batch.indices.end;
        }
        assert_eq!(next as usize, out.indices.len());
    }

    #[test]
    fn a_group_paint_replaces_the_paint_of_its_members_and_spreads_over_the_group() {
        let mut scene = Scene::new("s");
        let a = filled(&mut scene, 0.0);
        let b = filled(&mut scene, 90.0);
        let group = scene.group(&[a, b]).unwrap();
        scene.find_mut(group).unwrap().appearance =
            prism_core::vector::Appearance::new(painted(camera("g")), None);
        let out = draw(&scene);
        assert_eq!(out.sources, vec![camera("g")]);
        assert!(out.batches.iter().all(|b| b.source == Some(0)));
        let uv_x: Vec<f32> = out.vertices.iter().map(|v| v.uv[0]).collect();
        let (low, high) = (
            uv_x.iter().copied().fold(f32::MAX, f32::min),
            uv_x.iter().copied().fold(f32::MIN, f32::max),
        );
        assert!(
            low.abs() < 1e-4 && (high - 1.0).abs() < 1e-4,
            "{low} {high}"
        );
        // A group with no paint leaves the members alone.
        scene.find_mut(group).unwrap().appearance = prism_core::vector::Appearance::new(None, None);
        let out = draw(&scene);
        assert!(out.sources.is_empty());
        assert!(out.vertices.iter().all(|v| v.color == [1.0, 0.0, 0.0, 1.0]));
    }

    fn two_states(scene: &mut Scene, x: f32) -> ItemId {
        let id = filled(scene, x);
        let blue = prism_core::vector::State::new(
            "bleu",
            Some(Paint::Solid {
                color: [0.0, 0.0, 1.0, 1.0],
            }),
            None,
        );
        let item = scene.find_mut(id).unwrap();
        item.appearance.add_state(blue);
        item.appearance.set_active(1).unwrap();
        id
    }

    fn colours(out: &Draw) -> Vec<[f32; 4]> {
        // Colour of each triangle, in drawing order.
        out.indices
            .chunks(3)
            .map(|t| out.vertices[t[0] as usize].color)
            .collect()
    }

    #[test]
    fn appending_a_draw_keeps_each_batch_on_its_own_triangles_and_sources() {
        let mut one = Scene::new("a");
        filled(&mut one, 0.0);
        let mut two = Scene::new("b");
        let id = filled(&mut two, 40.0);
        let src = camera("cam");
        two.find_mut(id)
            .unwrap()
            .appearance
            .active_state_mut()
            .set_fill(Some(Paint::Source {
                source: src.clone(),
            }));
        let mut cache = MeshCache::default();
        let a = draw_list(&one, &mut cache);
        let b = draw_list(&two, &mut cache);
        let (av, ai) = (a.vertices.len() as u32, a.indices.len() as u32);
        let mut all = a.clone();
        all.append(b.clone());
        assert_eq!(all.vertices.len(), a.vertices.len() + b.vertices.len());
        assert_eq!(all.indices.len(), a.indices.len() + b.indices.len());
        assert!(
            all.indices
                .iter()
                .all(|i| (*i as usize) < all.vertices.len())
        );
        assert_eq!(all.indices[ai as usize], b.indices[0] + av);
        let last = all.batches.last().unwrap();
        assert_eq!(
            last.source,
            Some(0),
            "the image of the second draw is its first source"
        );
        assert_eq!(last.indices.end, all.indices.len() as u32);
        assert_eq!(all.sources, vec![src]);
    }

    #[test]
    fn fading_a_draw_scales_every_channel() {
        let mut scene = Scene::new("a");
        filled(&mut scene, 0.0);
        let mut draw = draw_list(&scene, &mut MeshCache::default());
        draw.fade(0.5);
        assert!(
            draw.vertices
                .iter()
                .all(|v| v.color == [0.5, 0.0, 0.0, 0.5])
        );
    }

    #[test]
    fn a_state_fade_draws_the_old_state_then_the_new_one_over_it() {
        let mut scene = Scene::new("s");
        let id = two_states(&mut scene, 0.0);
        let mut cache = MeshCache::default();
        let none = colours(&draw_list_fading(&scene, &mut cache, &[]));
        assert!(
            none.iter().all(|c| *c == [0.0, 0.0, 1.0, 1.0]),
            "no fade: the new state only"
        );
        let half = [StateFade {
            item: id,
            from: 0,
            progress: 0.25,
        }];
        let out = colours(&draw_list_fading(&scene, &mut cache, &half));
        let split = out.len() / 2;
        assert_eq!(out.len(), none.len() * 2);
        assert!(
            out[..split].iter().all(|c| *c == [1.0, 0.0, 0.0, 1.0]),
            "old state in full"
        );
        assert!(
            out[split..].iter().all(|c| *c == [0.0, 0.0, 0.25, 0.25]),
            "new state at 25 %"
        );
        let done = [StateFade {
            item: id,
            from: 0,
            progress: 1.0,
        }];
        assert_eq!(colours(&draw_list_fading(&scene, &mut cache, &done)), none);
        let same = [StateFade {
            item: id,
            from: 1,
            progress: 0.0,
        }];
        assert_eq!(
            colours(&draw_list_fading(&scene, &mut cache, &same)),
            none,
            "from the active state is no fade"
        );
    }

    #[test]
    fn a_group_fade_draws_its_members_twice() {
        let mut scene = Scene::new("s");
        let a = filled(&mut scene, 0.0);
        let group = scene.group(&[a]).unwrap();
        let blue = prism_core::vector::State::new(
            "bleu",
            Some(Paint::Solid {
                color: [0.0, 0.0, 1.0, 1.0],
            }),
            None,
        );
        let item = scene.find_mut(group).unwrap();
        item.appearance.add_state(blue);
        item.appearance.set_active(1).unwrap();
        let mut cache = MeshCache::default();
        // The group paints with its active state; its member's own paint
        // was red.
        let still = colours(&draw_list_fading(&scene, &mut cache, &[]));
        assert!(still.iter().all(|c| *c == [0.0, 0.0, 1.0, 1.0]));
        // State 0 of the group paints nothing: the member shows its own red.
        let fade = [StateFade {
            item: group,
            from: 0,
            progress: 0.5,
        }];
        let out = colours(&draw_list_fading(&scene, &mut cache, &fade));
        let split = out.len() / 2;
        assert!(out[..split].iter().all(|c| *c == [1.0, 0.0, 0.0, 1.0]));
        assert!(out[split..].iter().all(|c| *c == [0.0, 0.0, 0.5, 0.5]));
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
