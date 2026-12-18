//! Organizing the scene: groups, order, lock, visibility, clipboard and
//! entering a group.

use prism_core::vector::{Item, ItemId, Placement, Scene};

use super::{Editor, hit_item};

impl Editor {
    /// Groups the selection (`Cmd+G`). Items of different parents cannot be
    /// grouped. Returns whether the scene changed.
    pub(crate) fn group_selection(&mut self, scene: &mut Scene) -> bool {
        if self.selection.len() < 2 {
            return false;
        }
        let Ok(group) = scene.group(&self.selection) else {
            return false;
        };
        self.selection = vec![group];
        self.anchors.clear();
        true
    }

    /// Dissolves the selected groups (`Maj+Cmd+G`); their members stay
    /// selected. Returns whether the scene changed.
    pub(crate) fn ungroup_selection(&mut self, scene: &mut Scene) -> bool {
        let mut freed = Vec::new();
        let mut changed = false;
        for id in std::mem::take(&mut self.selection) {
            match scene.ungroup(id) {
                Ok(members) => {
                    freed.extend(members);
                    changed = true;
                }
                Err(_) => freed.push(id),
            }
        }
        self.selection = freed;
        self.anchors.clear();
        changed
    }

    /// Moves the selection among its siblings (`Cmd+]`, `Cmd+[`, and with
    /// `Maj` to the front or the back). Returns whether the scene changed.
    pub(crate) fn order_selection(&mut self, scene: &mut Scene, to: Placement) -> bool {
        let before = scene.clone();
        let rank = scene.all_ids();
        let mut ids = self.selection.clone();
        ids.sort_by_key(|id| rank.iter().position(|r| r == id));
        // Each item moves past the ones that would block it: the front-most
        // first when going forward or to the back, the back-most first
        // otherwise. The relative order of the items moved is kept.
        if matches!(to, Placement::Forward | Placement::Back) {
            ids.reverse();
        }
        for id in ids {
            let _ = scene.move_item(id, to);
        }
        *scene != before
    }

    /// Locks the selection and deselects it (`Cmd+2`).
    pub(crate) fn lock_selection(&mut self, scene: &mut Scene) -> bool {
        let changed = self.set_flag(scene, |item| {
            let was = item.locked;
            item.locked = true;
            !was
        });
        self.clear_selection();
        changed
    }

    /// Hides the selection and deselects it (`Cmd+3`).
    pub(crate) fn hide_selection(&mut self, scene: &mut Scene) -> bool {
        let changed = self.set_flag(scene, |item| {
            let was = item.visible;
            item.visible = false;
            was
        });
        self.clear_selection();
        changed
    }

    /// Unlocks every item and selects the ones that were locked
    /// (`Alt+Cmd+2`).
    pub(crate) fn unlock_all(&mut self, scene: &mut Scene) -> bool {
        let mut freed = Vec::new();
        for id in scene.all_ids() {
            if let Some(item) = scene.find_mut(id)
                && item.locked
            {
                item.locked = false;
                freed.push(id);
            }
        }
        let changed = !freed.is_empty();
        self.selection = freed;
        self.anchors.clear();
        changed
    }

    /// Shows every hidden item (`Alt+Cmd+3`).
    pub(crate) fn show_all(&mut self, scene: &mut Scene) -> bool {
        let mut changed = false;
        for id in scene.all_ids() {
            if let Some(item) = scene.find_mut(id)
                && !item.visible
            {
                item.visible = true;
                changed = true;
            }
        }
        changed
    }

    fn set_flag(&self, scene: &mut Scene, f: impl Fn(&mut Item) -> bool) -> bool {
        let mut changed = false;
        for id in &self.selection {
            if let Some(item) = scene.find_mut(*id) {
                changed |= f(item);
            }
        }
        changed
    }

    /// Copies of the selected items, for the clipboard (`Cmd+C`).
    pub(crate) fn copy_selection(&self, scene: &Scene) -> Vec<Item> {
        self.selection
            .iter()
            .filter_map(|id| scene.find(*id).cloned())
            .collect()
    }

    /// Pastes `items` in front of the group being edited (the top level
    /// otherwise), or behind everything with `back`, and selects them. They
    /// land where they were copied from (`Cmd+V`, `Cmd+F`, `Cmd+B`).
    pub(crate) fn paste(&mut self, scene: &mut Scene, items: &[Item], back: bool) -> bool {
        let mut pasted = Vec::new();
        for item in items {
            if let Ok(id) = scene.insert_copy(self.context, item) {
                pasted.push(id);
            }
        }
        if back {
            for id in pasted.iter().rev() {
                let _ = scene.move_item(*id, Placement::Back);
            }
        }
        let changed = !pasted.is_empty();
        if changed {
            self.selection = pasted;
            self.anchors.clear();
        }
        changed
    }

    /// Deletes the selection after copying it (`Cmd+X`) is the caller's:
    /// this only removes.
    pub(crate) fn delete_items(&mut self, scene: &mut Scene) -> bool {
        let mut removed = false;
        for id in std::mem::take(&mut self.selection) {
            removed |= scene.remove(id).is_ok();
        }
        self.anchors.clear();
        removed
    }

    /// Double-click: goes inside the group under the pointer, selecting the
    /// member under it. Returns whether the context changed.
    pub(crate) fn enter_group(&mut self, scene: &Scene, at: prism_core::vector::Pos) -> bool {
        let tolerance = self.tolerance();
        let Some(id) = hit_item(scene, self.context, at, tolerance) else {
            return false;
        };
        let Some(item) = scene.find(id) else {
            return false;
        };
        if item.children().is_empty() {
            return false;
        }
        self.context = Some(id);
        self.anchors.clear();
        self.selection = hit_item(scene, self.context, at, tolerance)
            .into_iter()
            .collect();
        true
    }

    /// Makes the group holding `id` the context, so that the canvas
    /// handles work on `id` after a click in the layers panel.
    pub(crate) fn show_in_context(&mut self, scene: &Scene, id: ItemId) {
        self.context = scene.parent_of(id).flatten();
        self.anchors.clear();
    }

    /// Leaves the group being edited for its parent. Returns whether there
    /// was one.
    pub(crate) fn exit_group(&mut self, scene: &Scene) -> bool {
        let Some(group) = self.context else {
            return false;
        };
        self.context = scene.parent_of(group).flatten();
        self.selection = vec![group];
        self.anchors.clear();
        true
    }
}

/// Where a dragged row lands relative to the row it is dropped on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Drop {
    /// In front of the target, in the same parent.
    Above,
    /// Behind the target, in the same parent.
    Below,
    /// Inside the target group, in front of its members.
    Into,
}

/// Moves `id` next to or into `target` (drag and drop in the layers panel).
/// Returns whether the scene changed.
pub(crate) fn drop_item(scene: &mut Scene, id: ItemId, target: ItemId, place: Drop) -> bool {
    if id == target {
        return false;
    }
    let before = scene.clone();
    let done = match place {
        Drop::Into => scene.reparent(id, Some(target), usize::MAX).is_ok(),
        Drop::Above | Drop::Below => {
            let Some(parent) = scene.parent_of(target) else {
                return false;
            };
            let siblings: Vec<ItemId> = match parent {
                None => scene.items().iter().map(|i| i.id).collect(),
                Some(group) => scene
                    .find(group)
                    .map(|g| g.children().iter().map(|i| i.id).collect())
                    .unwrap_or_default(),
            };
            let others: Vec<ItemId> = siblings.into_iter().filter(|s| *s != id).collect();
            let Some(at) = others.iter().position(|s| *s == target) else {
                return false;
            };
            let index = at + usize::from(place == Drop::Above);
            scene.reparent(id, parent, index).is_ok()
        }
    };
    done && *scene != before
}

/// Alt+click on the eye: shows only `id` among its siblings, or shows them
/// all again when it already is the only one. Returns whether the scene
/// changed.
pub(crate) fn solo_visibility(scene: &mut Scene, id: ItemId) -> bool {
    let Some(parent) = scene.parent_of(id) else {
        return false;
    };
    let siblings: Vec<ItemId> = match parent {
        None => scene.items().iter().map(|i| i.id).collect(),
        Some(group) => scene
            .find(group)
            .map(|g| g.children().iter().map(|i| i.id).collect())
            .unwrap_or_default(),
    };
    let alone = siblings
        .iter()
        .filter(|s| **s != id)
        .all(|s| scene.find(*s).is_some_and(|i| !i.visible));
    for sibling in &siblings {
        if let Some(item) = scene.find_mut(*sibling) {
            item.visible = alone || *sibling == id;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use prism_core::vector::{ItemId, Pos, Scene, rectangle};

    use super::{Drop, drop_item, solo_visibility};

    fn scene_of(n: usize) -> (Scene, Vec<ItemId>) {
        let mut scene = Scene::new("t");
        let ids = (0..n)
            .map(|i| {
                scene
                    .add_shape(
                        None,
                        "s",
                        rectangle(Pos::new(i as f32, 0.0), Pos::new(i as f32 + 1.0, 1.0)),
                        true,
                    )
                    .unwrap()
            })
            .collect();
        (scene, ids)
    }

    fn order(scene: &Scene) -> Vec<ItemId> {
        scene.items().iter().map(|i| i.id).collect()
    }

    #[test]
    fn dropping_above_or_below_a_row_reorders_in_either_direction() {
        let (mut scene, ids) = scene_of(4);
        let [a, b, c, d] = [ids[0], ids[1], ids[2], ids[3]];
        assert!(drop_item(&mut scene, a, d, Drop::Above));
        assert_eq!(order(&scene), vec![b, c, d, a]);
        assert!(drop_item(&mut scene, a, b, Drop::Below));
        assert_eq!(order(&scene), vec![a, b, c, d]);
        assert!(drop_item(&mut scene, d, b, Drop::Below));
        assert_eq!(order(&scene), vec![a, d, b, c]);
        assert!(drop_item(&mut scene, a, c, Drop::Above));
        assert_eq!(order(&scene), vec![d, b, c, a]);
    }

    #[test]
    fn dropping_where_it_already_is_changes_nothing() {
        let (mut scene, ids) = scene_of(3);
        assert!(!drop_item(&mut scene, ids[1], ids[0], Drop::Above));
        assert!(!drop_item(&mut scene, ids[1], ids[2], Drop::Below));
        assert!(!drop_item(&mut scene, ids[1], ids[1], Drop::Into));
        assert_eq!(order(&scene), ids);
    }

    #[test]
    fn dropping_into_a_group_puts_the_item_in_front_of_its_members() {
        let (mut scene, ids) = scene_of(3);
        let g = scene.group(&[ids[0], ids[1]]).unwrap();
        assert!(drop_item(&mut scene, ids[2], g, Drop::Into));
        let members: Vec<_> = scene
            .find(g)
            .unwrap()
            .children()
            .iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(members, vec![ids[0], ids[1], ids[2]]);
        // Out again, next to a member: lands in that member's parent.
        assert!(drop_item(&mut scene, ids[2], ids[0], Drop::Above));
        let members: Vec<_> = scene
            .find(g)
            .unwrap()
            .children()
            .iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(members, vec![ids[0], ids[2], ids[1]]);
        // And out of the group, next to the group itself.
        assert!(drop_item(&mut scene, ids[2], g, Drop::Below));
        assert_eq!(order(&scene), vec![ids[2], g]);
    }

    #[test]
    fn a_group_cannot_be_dropped_into_itself_or_its_members() {
        let (mut scene, ids) = scene_of(3);
        let inner = scene.group(&[ids[0], ids[1]]).unwrap();
        let outer = scene.group(&[inner]).unwrap();
        let before = scene.clone();
        assert!(!drop_item(&mut scene, outer, inner, Drop::Into));
        assert!(!drop_item(&mut scene, outer, ids[0], Drop::Above));
        assert!(!drop_item(&mut scene, inner, ids[1], Drop::Below));
        assert_eq!(scene, before);
    }

    #[test]
    fn dropping_into_a_shape_changes_nothing() {
        let (mut scene, ids) = scene_of(2);
        let before = scene.clone();
        assert!(!drop_item(&mut scene, ids[0], ids[1], Drop::Into));
        assert_eq!(scene, before);
    }

    #[test]
    fn solo_shows_one_item_then_everything_again() {
        let (mut scene, ids) = scene_of(3);
        assert!(solo_visibility(&mut scene, ids[1]));
        let visible: Vec<bool> = ids
            .iter()
            .map(|i| scene.find(*i).unwrap().visible)
            .collect();
        assert_eq!(visible, vec![false, true, false]);
        assert!(solo_visibility(&mut scene, ids[1]));
        assert!(ids.iter().all(|i| scene.find(*i).unwrap().visible));
    }

    #[test]
    fn solo_only_touches_the_siblings() {
        let (mut scene, ids) = scene_of(3);
        let g = scene.group(&[ids[0], ids[1]]).unwrap();
        solo_visibility(&mut scene, ids[0]);
        assert!(!scene.find(ids[1]).unwrap().visible);
        assert!(
            scene.find(g).unwrap().visible,
            "the parent is not a sibling"
        );
        assert!(
            scene.find(ids[2]).unwrap().visible,
            "nor is an item of another level"
        );
    }
}
