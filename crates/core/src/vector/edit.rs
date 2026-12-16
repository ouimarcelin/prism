//! Editing operations: shape constructors, hit-test geometry and the
//! changes an editor makes to a scene.

use super::appearance::Paint;
use super::item::{Item, ItemId, ItemKind};
use super::scene::{Scene, parent_in};
use super::{Anchor, Pos, VectorError, bounds, segments};
use crate::clip::MediaSource;

/// An affine transform `[a, b, c, d, e, f]`: `(x, y)` goes to
/// `(a·x + c·y + e, b·x + d·y + f)`.
pub type Affine = [f32; 6];

/// Quarter-circle constant for Bézier approximations of circles.
const KAPPA: f32 = 0.552_284_8;

fn apply(m: &Affine, p: Pos) -> Pos {
    Pos::new(
        m[0] * p.x + m[2] * p.y + m[4],
        m[1] * p.x + m[3] * p.y + m[5],
    )
}

impl Anchor {
    /// The anchor with `m` applied to its position and both handles.
    #[must_use]
    pub fn transformed(&self, m: &Affine) -> Self {
        Self {
            position: apply(m, self.position),
            handle_in: apply(m, self.handle_in),
            handle_out: apply(m, self.handle_out),
            smooth: self.smooth,
        }
    }

    /// The anchor moved by `dx`, `dy`, handles included.
    #[must_use]
    pub fn translated(&self, dx: f32, dy: f32) -> Self {
        self.transformed(&[1.0, 0.0, 0.0, 1.0, dx, dy])
    }
}

/// The four corners of the rectangle between `a` and `b`, clockwise from
/// the top left (whichever way the corners are given).
pub fn rectangle(a: Pos, b: Pos) -> Vec<Anchor> {
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
        .to_vec()
}

/// Four smooth anchors approximating the ellipse inscribed in the
/// rectangle between `a` and `b`, starting at the right and going
/// clockwise on screen.
pub fn ellipse(a: Pos, b: Pos) -> Vec<Anchor> {
    let (cx, cy) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let (rx, ry) = ((a.x - b.x).abs() / 2.0, (a.y - b.y).abs() / 2.0);
    let (kx, ky) = (KAPPA * rx, KAPPA * ry);
    let make = |position: Pos, handle_in: Pos, handle_out: Pos| Anchor {
        position,
        handle_in,
        handle_out,
        smooth: true,
    };
    vec![
        make(
            Pos::new(cx + rx, cy),
            Pos::new(cx + rx, cy - ky),
            Pos::new(cx + rx, cy + ky),
        ),
        make(
            Pos::new(cx, cy + ry),
            Pos::new(cx + kx, cy + ry),
            Pos::new(cx - kx, cy + ry),
        ),
        make(
            Pos::new(cx - rx, cy),
            Pos::new(cx - rx, cy + ky),
            Pos::new(cx - rx, cy - ky),
        ),
        make(
            Pos::new(cx, cy - ry),
            Pos::new(cx - kx, cy - ry),
            Pos::new(cx + kx, cy - ry),
        ),
    ]
}

/// The point of a cubic segment at `t` in `0.0..=1.0`.
pub fn point_at(segment: &[Pos; 4], t: f32) -> Pos {
    let u = 1.0 - t;
    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    Pos::new(
        w[0] * segment[0].x + w[1] * segment[1].x + w[2] * segment[2].x + w[3] * segment[3].x,
        w[0] * segment[0].y + w[1] * segment[1].y + w[2] * segment[2].y + w[3] * segment[3].y,
    )
}

/// Line segments following the curve, `steps` per cubic segment, from the
/// first anchor. A closed shape ends where it started.
pub fn flatten(anchors: &[Anchor], closed: bool, steps: usize) -> Vec<Pos> {
    let steps = steps.max(1);
    let mut out = Vec::new();
    for (index, segment) in segments(anchors, closed).iter().enumerate() {
        if index == 0 {
            out.push(segment[0]);
        }
        for step in 1..=steps {
            out.push(point_at(segment, step as f32 / steps as f32));
        }
    }
    out
}

fn distance_to_line(p: Pos, a: Pos, b: Pos) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length2 = dx * dx + dy * dy;
    let t = if length2 <= f32::EPSILON {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length2).clamp(0.0, 1.0)
    };
    let (qx, qy) = (a.x + t * dx, a.y + t * dy);
    ((p.x - qx).powi(2) + (p.y - qy).powi(2)).sqrt()
}

/// Whether `p` is inside the closed shape (non-zero winding rule, like the
/// fill).
pub fn contains(anchors: &[Anchor], closed: bool, p: Pos) -> bool {
    if !closed || anchors.len() < 3 {
        return false;
    }
    let points = flatten(anchors, true, 24);
    let mut winding = 0;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let side = (b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y);
        if a.y <= p.y {
            if b.y > p.y && side > 0.0 {
                winding += 1;
            }
        } else if b.y <= p.y && side < 0.0 {
            winding -= 1;
        }
    }
    winding != 0
}

/// Distance from `p` to the curve of the shape.
pub fn distance_to_path(anchors: &[Anchor], closed: bool, p: Pos) -> f32 {
    nearest_on_path(anchors, closed, p).map_or(f32::INFINITY, |(_, _, distance)| distance)
}

/// The closest point of the curve to `p`: the segment index (segment `i`
/// leaves anchor `i`), the position `t` along it, and the distance.
pub fn nearest_on_path(anchors: &[Anchor], closed: bool, p: Pos) -> Option<(usize, f32, f32)> {
    let mut best: Option<(usize, f32, f32)> = None;
    for (index, segment) in segments(anchors, closed).iter().enumerate() {
        const STEPS: usize = 24;
        let mut previous = segment[0];
        for step in 1..=STEPS {
            let t1 = step as f32 / STEPS as f32;
            let next = point_at(segment, t1);
            let distance = distance_to_line(p, previous, next);
            if best.is_none_or(|(_, _, d)| distance < d) {
                // Refine `t` from the position along the small line.
                let (dx, dy) = (next.x - previous.x, next.y - previous.y);
                let length2 = dx * dx + dy * dy;
                let local = if length2 <= f32::EPSILON {
                    0.0
                } else {
                    (((p.x - previous.x) * dx + (p.y - previous.y) * dy) / length2).clamp(0.0, 1.0)
                };
                let t0 = (step - 1) as f32 / STEPS as f32;
                best = Some((index, t0 + (t1 - t0) * local, distance));
            }
            previous = next;
        }
    }
    best
}

/// Splits segment `segment` at `t` with a new anchor, keeping the curve
/// unchanged (de Casteljau). Returns the index of the new anchor.
pub fn split_segment(anchors: &mut Vec<Anchor>, closed: bool, segment: usize, t: f32) -> usize {
    let count = anchors.len();
    let from = segment.min(count.saturating_sub(1));
    let to = if from + 1 < count || !closed {
        (from + 1).min(count - 1)
    } else {
        0
    };
    let [p0, p1, p2, p3] = [
        anchors[from].position,
        anchors[from].handle_out,
        anchors[to].handle_in,
        anchors[to].position,
    ];
    let lerp = |a: Pos, b: Pos| Pos::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
    let (q0, q1, q2) = (lerp(p0, p1), lerp(p1, p2), lerp(p2, p3));
    let (r0, r1) = (lerp(q0, q1), lerp(q1, q2));
    let mid = lerp(r0, r1);
    anchors[from].handle_out = q0;
    anchors[to].handle_in = q2;
    let inserted = Anchor {
        position: mid,
        handle_in: r0,
        handle_out: r1,
        smooth: true,
    };
    // A closing segment adds the anchor at the end of the list.
    let at = if to == 0 { count } else { from + 1 };
    anchors.insert(at, inserted);
    at
}

/// Removes anchor `index`, joining its neighbours. Returns `false` and
/// leaves the shape alone when too few anchors would be left (two for an
/// open shape, three for a closed one).
pub fn remove_anchor(anchors: &mut Vec<Anchor>, closed: bool, index: usize) -> bool {
    let least = if closed { 3 } else { 2 };
    if index >= anchors.len() || anchors.len() <= least {
        return false;
    }
    anchors.remove(index);
    true
}

fn transform_items(items: &mut [Item], ids: &[ItemId], m: &Affine, force: bool) -> usize {
    let mut changed = 0;
    for item in items {
        if item.locked {
            continue;
        }
        let selected = force || ids.contains(&item.id);
        match &mut item.kind {
            ItemKind::Shape { anchors, .. } if selected => {
                for anchor in anchors.iter_mut() {
                    *anchor = anchor.transformed(m);
                }
                changed += 1;
            }
            ItemKind::Group { children, .. } => {
                changed += transform_items(children, ids, m, selected);
            }
            ItemKind::Shape { .. } => {}
        }
    }
    changed
}

fn renew_ids(item: &mut Item, fresh: &mut impl FnMut() -> ItemId) {
    item.id = fresh();
    if let ItemKind::Group { children, .. } = &mut item.kind {
        for child in children {
            renew_ids(child, fresh);
        }
    }
}

impl Scene {
    /// Applies `m` to the geometry of `ids` (and the members of groups
    /// among them). Locked items are skipped. Returns the number of shapes
    /// changed.
    pub fn transform(&mut self, ids: &[ItemId], m: &Affine) -> usize {
        transform_items(&mut self.items, ids, m, false)
    }

    /// The anchors and closing flag of a shape.
    pub fn shape_mut(&mut self, id: ItemId) -> Option<(&mut Vec<Anchor>, &mut bool)> {
        match &mut self.find_mut(id)?.kind {
            ItemKind::Shape { anchors, closed } => Some((anchors, closed)),
            ItemKind::Group { .. } => None,
        }
    }

    /// The parent of `id`: `Some(None)` at the top level.
    pub fn parent_of(&self, id: ItemId) -> Option<Option<ItemId>> {
        parent_in(&self.items, id, None)
    }

    /// The animated sources the visible items paint with (every state of
    /// each, groups included, so that a state switched to live is already
    /// playing), each once, in order of first use.
    pub fn sources(&self) -> Vec<MediaSource> {
        fn walk(items: &[Item], out: &mut Vec<MediaSource>) {
            for item in items {
                if !item.visible || item.opacity.get() <= 0.0 {
                    continue;
                }
                for state in item.appearance.states() {
                    for paint in [&state.fill, &state.stroke].into_iter().flatten() {
                        if let Paint::Source { source } = paint
                            && !out.contains(source)
                        {
                            out.push(source.clone());
                        }
                    }
                }
                walk(item.children(), out);
            }
        }
        let mut out = Vec::new();
        walk(&self.items, &mut out);
        out
    }

    /// Every item of the scene, depth first, each group before its members.
    pub fn all_ids(&self) -> Vec<ItemId> {
        fn walk(items: &[Item], out: &mut Vec<ItemId>) {
            for item in items {
                out.push(item.id);
                walk(item.children(), out);
            }
        }
        let mut out = Vec::new();
        walk(&self.items, &mut out);
        out
    }

    /// Moves `id` into `parent` (the top level for `None`), so that it ends
    /// at position `index` among that parent's members, counted from the
    /// back. `index` past the end puts it in front.
    ///
    /// # Errors
    ///
    /// [`VectorError::UnknownItem`], [`VectorError::NotAGroup`] for a shape
    /// as parent, [`VectorError::IntoItself`] when `parent` is `id` or one
    /// of its members.
    pub fn reparent(
        &mut self,
        id: ItemId,
        parent: Option<ItemId>,
        index: usize,
    ) -> Result<(), VectorError> {
        let old = self.parent_of(id).ok_or(VectorError::UnknownItem(id))?;
        if let Some(target) = parent {
            let item = self.find(id).ok_or(VectorError::UnknownItem(id))?;
            let mut inside = vec![id];
            fn collect(item: &Item, out: &mut Vec<ItemId>) {
                for child in item.children() {
                    out.push(child.id);
                    collect(child, out);
                }
            }
            collect(item, &mut inside);
            if inside.contains(&target) {
                return Err(VectorError::IntoItself(id));
            }
            match self.find(target).map(|t| &t.kind) {
                None => return Err(VectorError::UnknownItem(target)),
                Some(ItemKind::Shape { .. }) => return Err(VectorError::NotAGroup(target)),
                Some(ItemKind::Group { .. }) => {}
            }
        }
        let list = self.list_mut(old)?;
        let at = list
            .iter()
            .position(|i| i.id == id)
            .ok_or(VectorError::UnknownItem(id))?;
        let item = list.remove(at);
        let destination = self.list_mut(parent)?;
        let index = index.min(destination.len());
        destination.insert(index, item);
        Ok(())
    }

    /// Puts a copy of `id`, with new identifiers, just in front of it.
    /// Returns the identifier of the copy.
    ///
    /// # Errors
    ///
    /// [`VectorError::UnknownItem`].
    pub fn duplicate(&mut self, id: ItemId) -> Result<ItemId, VectorError> {
        let parent = self.parent_of(id).ok_or(VectorError::UnknownItem(id))?;
        let mut copy = self.find(id).cloned().ok_or(VectorError::UnknownItem(id))?;
        let mut next = self.next_id;
        renew_ids(&mut copy, &mut || {
            let fresh = ItemId(next);
            next += 1;
            fresh
        });
        self.next_id = next;
        let copy_id = copy.id;
        let list = self.list_mut(parent)?;
        let index = list
            .iter()
            .position(|item| item.id == id)
            .ok_or(VectorError::UnknownItem(id))?;
        list.insert(index + 1, copy);
        Ok(copy_id)
    }

    /// Adds a copy of `item` (shapes and members get new identifiers) in
    /// front of the members of `parent`. Returns its identifier.
    ///
    /// # Errors
    ///
    /// [`VectorError::UnknownItem`] or [`VectorError::NotAGroup`] for a bad
    /// parent; shape errors as for [`Scene::add_shape`].
    pub fn insert_copy(
        &mut self,
        parent: Option<ItemId>,
        item: &Item,
    ) -> Result<ItemId, VectorError> {
        let mut copy = item.clone();
        let mut next = self.next_id;
        renew_ids(&mut copy, &mut || {
            let fresh = ItemId(next);
            next += 1;
            fresh
        });
        if let ItemKind::Shape { anchors, closed } = &copy.kind {
            bounds(anchors, *closed)?;
        }
        self.list_mut(parent)?;
        self.next_id = next;
        let id = copy.id;
        self.list_mut(parent)?.push(copy);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<Anchor> {
        rectangle(Pos::new(0.0, 0.0), Pos::new(10.0, 10.0))
    }

    #[test]
    fn rectangle_accepts_corners_in_any_order() {
        let a = rectangle(Pos::new(10.0, 10.0), Pos::new(0.0, 0.0));
        assert_eq!(a, square());
        assert_eq!(a[0].position, Pos::new(0.0, 0.0));
        assert_eq!(a[2].position, Pos::new(10.0, 10.0));
    }

    #[test]
    fn ellipse_stays_inside_its_box() {
        let e = ellipse(Pos::new(0.0, 0.0), Pos::new(20.0, 10.0));
        let b = bounds(&e, true).unwrap();
        assert!((b.min.x - 0.0).abs() < 0.01 && (b.max.x - 20.0).abs() < 0.01);
        assert!((b.min.y - 0.0).abs() < 0.01 && (b.max.y - 10.0).abs() < 0.01);
    }

    #[test]
    fn contains_tells_inside_from_outside() {
        let s = square();
        assert!(contains(&s, true, Pos::new(5.0, 5.0)));
        assert!(!contains(&s, true, Pos::new(15.0, 5.0)));
        assert!(
            !contains(&s, false, Pos::new(5.0, 5.0)),
            "open shapes hold nothing"
        );
        let e = ellipse(Pos::new(0.0, 0.0), Pos::new(10.0, 10.0));
        assert!(contains(&e, true, Pos::new(5.0, 5.0)));
        assert!(
            !contains(&e, true, Pos::new(0.5, 0.5)),
            "the corner of the box is outside"
        );
    }

    #[test]
    fn distance_to_a_path_is_measured_to_the_curve() {
        let s = square();
        assert!((distance_to_path(&s, true, Pos::new(5.0, -3.0)) - 3.0).abs() < 0.01);
        assert!(distance_to_path(&s, true, Pos::new(5.0, 5.0)) > 4.9);
        assert!(distance_to_path(&[], true, Pos::new(0.0, 0.0)).is_infinite());
    }

    #[test]
    fn nearest_point_names_the_segment() {
        let s = square();
        let (segment, t, distance) = nearest_on_path(&s, true, Pos::new(10.5, 5.0)).unwrap();
        assert_eq!(segment, 1, "the right side leaves anchor 1");
        assert!((t - 0.5).abs() < 0.05);
        assert!((distance - 0.5).abs() < 0.01);
    }

    #[test]
    fn splitting_a_segment_keeps_the_curve() {
        let mut e = ellipse(Pos::new(0.0, 0.0), Pos::new(10.0, 10.0));
        let before = flatten(&e, true, 48);
        let at = split_segment(&mut e, true, 0, 0.5);
        assert_eq!(e.len(), 5);
        assert_eq!(at, 1);
        let after = flatten(&e, true, 24);
        // Every point after is on the curve before.
        let old = ellipse(Pos::new(0.0, 0.0), Pos::new(10.0, 10.0));
        for p in after {
            assert!(distance_to_path(&old, true, p) < 0.02, "{p:?}");
        }
        assert!(before.len() > 4);
    }

    #[test]
    fn splitting_the_closing_segment_adds_at_the_end() {
        let mut s = square();
        let at = split_segment(&mut s, true, 3, 0.5);
        assert_eq!(at, 4);
        assert_eq!(s[4].position, Pos::new(0.0, 5.0));
    }

    #[test]
    fn removing_anchors_keeps_a_valid_shape() {
        let mut s = square();
        assert!(remove_anchor(&mut s, true, 1));
        assert_eq!(s.len(), 3);
        assert!(
            !remove_anchor(&mut s, true, 0),
            "a closed shape keeps three"
        );
        let mut line = vec![
            Anchor::corner(Pos::new(0.0, 0.0)),
            Anchor::corner(Pos::new(1.0, 1.0)),
        ];
        assert!(
            !remove_anchor(&mut line, false, 0),
            "an open shape keeps two"
        );
        assert!(!remove_anchor(&mut s, true, 9));
    }

    #[test]
    fn transform_moves_points_and_handles_and_skips_locked() {
        let mut scene = Scene::new("t");
        let a = scene
            .add_shape(
                None,
                "a",
                ellipse(Pos::new(0.0, 0.0), Pos::new(10.0, 10.0)),
                true,
            )
            .unwrap();
        let b = scene.add_shape(None, "b", square(), true).unwrap();
        scene.find_mut(b).unwrap().locked = true;
        let before = scene.find(a).unwrap().clone();
        let locked_before = scene.find(b).unwrap().clone();
        let moved = scene.transform(&[a, b], &[1.0, 0.0, 0.0, 1.0, 5.0, -2.0]);
        assert_eq!(moved, 1);
        let (anchors, _) = scene.shape_mut(a).unwrap();
        let ItemKind::Shape { anchors: old, .. } = &before.kind else {
            unreachable!()
        };
        assert_eq!(anchors[0].position.x, old[0].position.x + 5.0);
        assert_eq!(anchors[0].handle_out.y, old[0].handle_out.y - 2.0);
        assert_eq!(scene.find(b).unwrap(), &locked_before);
    }

    #[test]
    fn transform_reaches_members_of_groups() {
        let mut scene = Scene::new("t");
        let a = scene.add_shape(None, "a", square(), true).unwrap();
        let b = scene.add_shape(None, "b", square(), true).unwrap();
        let g = scene.group(&[a, b]).unwrap();
        assert_eq!(scene.transform(&[g], &[2.0, 0.0, 0.0, 2.0, 0.0, 0.0]), 2);
        assert_eq!(scene.bounds_of(g).unwrap().max, Pos::new(20.0, 20.0));
    }

    #[test]
    fn duplicate_places_the_copy_in_front_with_new_ids() {
        let mut scene = Scene::new("t");
        let a = scene.add_shape(None, "a", square(), true).unwrap();
        let b = scene.add_shape(None, "b", square(), true).unwrap();
        let g = scene.group(&[a]).unwrap();
        let copy = scene.duplicate(g).unwrap();
        let ids: Vec<ItemId> = scene.items().iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![g, copy, b], "group, then its copy, then b");
        let inner = scene.find(copy).unwrap().children()[0].id;
        assert_ne!(inner, a, "members get new identifiers");
        assert!(scene.duplicate(ItemId(999)).is_err());
    }

    #[test]
    fn sources_lists_each_visible_animated_paint_once() {
        use super::super::appearance::{Appearance, Paint};
        let generator = |name: &str| MediaSource::Camera {
            id: name.to_owned(),
            name: name.to_owned(),
        };
        let paint = |name: &str| {
            Some(Paint::Source {
                source: generator(name),
            })
        };
        let mut scene = Scene::new("t");
        let a = scene.add_shape(None, "a", square(), true).unwrap();
        let b = scene.add_shape(None, "b", square(), true).unwrap();
        let c = scene.add_shape(None, "c", square(), true).unwrap();
        scene.find_mut(a).unwrap().appearance = Appearance::new(paint("x"), paint("y"));
        scene.find_mut(b).unwrap().appearance = Appearance::new(paint("x"), None);
        scene.find_mut(c).unwrap().appearance = Appearance::new(paint("z"), None);
        let g = scene.group(&[b]).unwrap();
        assert_eq!(
            scene.sources(),
            vec![generator("x"), generator("y"), generator("z")]
        );
        scene.find_mut(c).unwrap().visible = false;
        assert_eq!(scene.sources(), vec![generator("x"), generator("y")]);
        scene.find_mut(g).unwrap().visible = false;
        scene.find_mut(a).unwrap().opacity = crate::Unit::ZERO;
        assert!(
            scene.sources().is_empty(),
            "hidden or transparent: not played"
        );
    }

    #[test]
    fn all_ids_lists_groups_before_their_members() {
        let mut scene = Scene::new("t");
        let a = scene.add_shape(None, "a", square(), true).unwrap();
        let b = scene.add_shape(None, "b", square(), true).unwrap();
        let g = scene.group(&[a]).unwrap();
        assert_eq!(scene.all_ids(), vec![g, a, b]);
    }

    #[test]
    fn reparent_moves_between_groups_and_orders() {
        let mut scene = Scene::new("t");
        let a = scene.add_shape(None, "a", square(), true).unwrap();
        let b = scene.add_shape(None, "b", square(), true).unwrap();
        let c = scene.add_shape(None, "c", square(), true).unwrap();
        let g = scene.group(&[a]).unwrap();
        scene.reparent(b, Some(g), 0).unwrap();
        assert_eq!(
            scene
                .find(g)
                .unwrap()
                .children()
                .iter()
                .map(|i| i.id)
                .collect::<Vec<_>>(),
            vec![b, a]
        );
        scene.reparent(c, None, 0).unwrap();
        assert_eq!(
            scene.items().iter().map(|i| i.id).collect::<Vec<_>>(),
            vec![c, g]
        );
        scene.reparent(a, None, 99).unwrap();
        assert_eq!(
            scene.items().last().unwrap().id,
            a,
            "past the end means in front"
        );
    }

    #[test]
    fn reparent_refuses_cycles_and_bad_parents() {
        let mut scene = Scene::new("t");
        let a = scene.add_shape(None, "a", square(), true).unwrap();
        let b = scene.add_shape(None, "b", square(), true).unwrap();
        let g = scene.group(&[a]).unwrap();
        let outer = scene.group(&[g]).unwrap();
        assert_eq!(
            scene.reparent(outer, Some(g), 0),
            Err(VectorError::IntoItself(outer))
        );
        assert_eq!(
            scene.reparent(g, Some(g), 0),
            Err(VectorError::IntoItself(g))
        );
        assert_eq!(
            scene.reparent(b, Some(a), 0),
            Err(VectorError::NotAGroup(a))
        );
        assert_eq!(
            scene.reparent(b, Some(ItemId(99)), 0),
            Err(VectorError::UnknownItem(ItemId(99)))
        );
        assert_eq!(
            scene.reparent(ItemId(99), None, 0),
            Err(VectorError::UnknownItem(ItemId(99)))
        );
        assert_eq!(scene.items().len(), 2, "nothing was lost");
    }

    #[test]
    fn insert_copy_checks_the_parent_and_the_shape() {
        let mut scene = Scene::new("t");
        let a = scene.add_shape(None, "a", square(), true).unwrap();
        let item = scene.find(a).unwrap().clone();
        let id = scene.insert_copy(None, &item).unwrap();
        assert_ne!(id, a);
        assert!(matches!(
            scene.insert_copy(Some(a), &item),
            Err(VectorError::NotAGroup(_))
        ));
        assert!(matches!(
            scene.insert_copy(Some(ItemId(77)), &item),
            Err(VectorError::UnknownItem(_))
        ));
        assert_eq!(
            scene.items().len(),
            2,
            "failed inserts leave the scene alone"
        );
    }
}
