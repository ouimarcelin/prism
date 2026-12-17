//! Finding what is under the pointer: items, anchors, handles, segments.

use prism_core::vector::{
    Anchor, Item, ItemId, ItemKind, Pos, Scene, contains, distance_to_path, nearest_on_path,
};

/// Whether the item answers to a click at `p`. Groups answer when a
/// member does.
fn item_hit(item: &Item, p: Pos, tolerance: f32) -> bool {
    if !item.visible || item.locked {
        return false;
    }
    match &item.kind {
        ItemKind::Group { children, .. } => children.iter().any(|c| item_hit(c, p, tolerance)),
        ItemKind::Shape { anchors, closed } => {
            let state = item.appearance.active_state();
            if *closed && state.fill().is_some() && contains(anchors, true, p) {
                return true;
            }
            let reach = if state.stroke().is_some() {
                item.appearance.stroke_style.width / 2.0
            } else {
                0.0
            };
            distance_to_path(anchors, *closed, p) <= reach.max(0.0) + tolerance
        }
    }
}

/// The front-most item of `context` (the top level for `None`) under `p`.
pub(crate) fn hit_item(
    scene: &Scene,
    context: Option<ItemId>,
    p: Pos,
    tolerance: f32,
) -> Option<ItemId> {
    let list: &[Item] = match context {
        None => scene.items(),
        Some(id) => scene.find(id)?.children(),
    };
    list.iter()
        .rev()
        .find(|item| item_hit(item, p, tolerance))
        .map(|item| item.id)
}

/// The deepest shape under `p`, going into groups. Used by the direct
/// selection, which edits shapes, not groups.
pub(crate) fn hit_shape(scene: &Scene, p: Pos, tolerance: f32) -> Option<ItemId> {
    fn walk(items: &[Item], p: Pos, tolerance: f32) -> Option<ItemId> {
        for item in items.iter().rev() {
            if !item.visible || item.locked {
                continue;
            }
            match &item.kind {
                ItemKind::Group { children, .. } => {
                    if let Some(found) = walk(children, p, tolerance) {
                        return Some(found);
                    }
                }
                ItemKind::Shape { .. } => {
                    if item_hit(item, p, tolerance) {
                        return Some(item.id);
                    }
                }
            }
        }
        None
    }
    walk(scene.items(), p, tolerance)
}

fn near(a: Pos, b: Pos, tolerance: f32) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= tolerance
}

/// The anchor of one of `shapes` at `p`, front-most shape first.
pub(crate) fn hit_anchor(
    scene: &Scene,
    shapes: &[ItemId],
    p: Pos,
    tolerance: f32,
) -> Option<(ItemId, usize)> {
    for id in shapes.iter().rev() {
        if let Some(Item {
            kind: ItemKind::Shape { anchors, .. },
            ..
        }) = scene.find(*id)
            && let Some(index) = anchors.iter().position(|a| near(a.position, p, tolerance))
        {
            return Some((*id, index));
        }
    }
    None
}

/// A handle of `anchor` at `p`: `Some(true)` for the outgoing one. A
/// handle sitting on its anchor does not exist.
pub(crate) fn hit_handle(anchor: &Anchor, p: Pos, tolerance: f32) -> Option<bool> {
    let has = |h: Pos| !near(h, anchor.position, 1e-3);
    if has(anchor.handle_out) && near(anchor.handle_out, p, tolerance) {
        Some(true)
    } else if has(anchor.handle_in) && near(anchor.handle_in, p, tolerance) {
        Some(false)
    } else {
        None
    }
}

/// The segment of `shape` closest to `p` within `tolerance`: its index (it
/// leaves that anchor) and the position along it.
pub(crate) fn hit_segment(
    scene: &Scene,
    shape: ItemId,
    p: Pos,
    tolerance: f32,
) -> Option<(usize, f32)> {
    let Item {
        kind: ItemKind::Shape { anchors, closed },
        ..
    } = scene.find(shape)?
    else {
        return None;
    };
    nearest_on_path(anchors, *closed, p)
        .filter(|(_, _, distance)| *distance <= tolerance)
        .map(|(segment, t, _)| (segment, t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_core::vector::{Appearance, Paint, ellipse, rectangle};

    fn painted(scene: &mut Scene, name: &str, a: Pos, b: Pos) -> ItemId {
        let id = scene.add_shape(None, name, rectangle(a, b), true).unwrap();
        scene.find_mut(id).unwrap().appearance =
            Appearance::new(Some(Paint::Solid { color: [1.0; 4] }), None);
        id
    }

    #[test]
    fn the_front_most_item_wins() {
        let mut scene = Scene::new("t");
        let back = painted(&mut scene, "a", Pos::new(0.0, 0.0), Pos::new(100.0, 100.0));
        let front = painted(
            &mut scene,
            "b",
            Pos::new(50.0, 50.0),
            Pos::new(150.0, 150.0),
        );
        assert_eq!(
            hit_item(&scene, None, Pos::new(75.0, 75.0), 2.0),
            Some(front)
        );
        assert_eq!(
            hit_item(&scene, None, Pos::new(10.0, 10.0), 2.0),
            Some(back)
        );
        assert_eq!(hit_item(&scene, None, Pos::new(300.0, 10.0), 2.0), None);
    }

    #[test]
    fn hidden_and_locked_items_cannot_be_hit() {
        let mut scene = Scene::new("t");
        let a = painted(&mut scene, "a", Pos::new(0.0, 0.0), Pos::new(100.0, 100.0));
        scene.find_mut(a).unwrap().locked = true;
        assert_eq!(hit_item(&scene, None, Pos::new(50.0, 50.0), 2.0), None);
        scene.find_mut(a).unwrap().locked = false;
        scene.find_mut(a).unwrap().visible = false;
        assert_eq!(hit_item(&scene, None, Pos::new(50.0, 50.0), 2.0), None);
    }

    #[test]
    fn a_shape_without_fill_is_hit_on_its_outline_only() {
        let mut scene = Scene::new("t");
        let a = scene
            .add_shape(
                None,
                "a",
                rectangle(Pos::new(0.0, 0.0), Pos::new(100.0, 100.0)),
                true,
            )
            .unwrap();
        assert_eq!(hit_item(&scene, None, Pos::new(50.0, 50.0), 2.0), None);
        assert_eq!(hit_item(&scene, None, Pos::new(1.0, 50.0), 2.0), Some(a));
    }

    #[test]
    fn groups_answer_for_their_members_and_shapes_are_found_inside() {
        let mut scene = Scene::new("t");
        let a = painted(&mut scene, "a", Pos::new(0.0, 0.0), Pos::new(100.0, 100.0));
        let g = scene.group(&[a]).unwrap();
        assert_eq!(hit_item(&scene, None, Pos::new(50.0, 50.0), 2.0), Some(g));
        assert_eq!(
            hit_item(&scene, Some(g), Pos::new(50.0, 50.0), 2.0),
            Some(a)
        );
        assert_eq!(hit_shape(&scene, Pos::new(50.0, 50.0), 2.0), Some(a));
    }

    #[test]
    fn anchors_and_handles_are_found_within_the_tolerance() {
        let mut scene = Scene::new("t");
        let e = scene
            .add_shape(
                None,
                "e",
                ellipse(Pos::new(0.0, 0.0), Pos::new(100.0, 100.0)),
                true,
            )
            .unwrap();
        let hit = hit_anchor(&scene, &[e], Pos::new(99.0, 51.0), 3.0);
        assert_eq!(hit, Some((e, 0)));
        assert_eq!(hit_anchor(&scene, &[e], Pos::new(80.0, 80.0), 3.0), None);
        let ItemKind::Shape { anchors, .. } = &scene.find(e).unwrap().kind else {
            unreachable!()
        };
        assert_eq!(
            hit_handle(&anchors[0], anchors[0].handle_out, 3.0),
            Some(true)
        );
        assert_eq!(
            hit_handle(&anchors[0], anchors[0].handle_in, 3.0),
            Some(false)
        );
        assert_eq!(
            hit_handle(&Anchor::corner(Pos::new(1.0, 1.0)), Pos::new(1.0, 1.0), 3.0),
            None
        );
    }

    #[test]
    fn a_segment_is_found_near_the_outline() {
        let mut scene = Scene::new("t");
        let a = painted(&mut scene, "a", Pos::new(0.0, 0.0), Pos::new(100.0, 100.0));
        let (segment, t) = hit_segment(&scene, a, Pos::new(101.0, 50.0), 3.0).unwrap();
        assert_eq!(segment, 1);
        assert!((t - 0.5).abs() < 0.05);
        assert_eq!(hit_segment(&scene, a, Pos::new(50.0, 50.0), 3.0), None);
    }
}
