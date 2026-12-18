//! A scene: one complete vector drawing, with its own settings.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::item::{Item, ItemId, ItemKind};
use super::{Anchor, Bounds, Paint, Pos, VectorError, bounds};
use crate::{BlendMode, DASHBOARD_SIZE, Effect, FrameRate, Resolution, Unit};

/// Where to move an item among its siblings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// In front of all siblings.
    Front,
    /// Behind all siblings.
    Back,
    /// One step towards the front.
    Forward,
    /// One step towards the back.
    Backward,
}

/// How a scene sits among the scenes shown together, like a layer: the
/// scenes are stacked in the order of the scene bar, the first at the back.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerSettings {
    /// How much of the scene shows, from 0 to 1.
    pub opacity: Unit,
    /// How the scene mixes with the scenes below it.
    pub blend_mode: BlendMode,
    /// Shows the scene only where the scene just below it (the first one
    /// below that is not clipped itself) has something drawn, like a
    /// clipping mask.
    pub clip: bool,
    /// Where the scene's top left corner sits, in pixels, on the canvas
    /// the scenes shown together share. Scenes with different places lie
    /// side by side.
    pub x: i32,
    /// See `x`.
    pub y: i32,
}

impl Default for LayerSettings {
    fn default() -> Self {
        Self {
            opacity: Unit::ONE,
            blend_mode: BlendMode::Normal,
            clip: false,
            x: 0,
            y: 0,
        }
    }
}

impl LayerSettings {
    /// Whether the scene is drawn as it is, with nothing of a layer.
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// A vector drawing: items from back to front, and what goes with them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SceneRepr")]
pub struct Scene {
    /// Name shown in the scene bar.
    pub name: String,
    /// Size of the drawing's output, in pixels.
    pub resolution: Resolution,
    /// Frame rate of the output.
    pub frame_rate: FrameRate,
    /// Eight values the settings of the scene's items can follow.
    pub macros: [Unit; DASHBOARD_SIZE],
    /// Effects applied to the whole scene, first to last.
    pub effects: Vec<Effect>,
    /// Duration of the fade when this scene is recalled, in milliseconds.
    pub transition_ms: u32,
    /// How the scene sits among the scenes shown together.
    pub layer: LayerSettings,
    pub(super) items: Vec<Item>,
    pub(super) next_id: u32,
}

/// Unchecked form read from a file, validated by `TryFrom`.
#[derive(Deserialize)]
struct SceneRepr {
    name: String,
    resolution: Resolution,
    frame_rate: FrameRate,
    #[serde(default)]
    macros: [Unit; DASHBOARD_SIZE],
    #[serde(default)]
    effects: Vec<Effect>,
    #[serde(default = "default_transition")]
    transition_ms: u32,
    #[serde(default)]
    layer: LayerSettings,
    #[serde(default)]
    items: Vec<Item>,
    #[serde(default)]
    next_id: u32,
}

fn default_transition() -> u32 {
    DEFAULT_TRANSITION_MS
}

/// Checks every item below `items`; `seen` collects identifiers.
fn validate(items: &[Item], seen: &mut HashSet<ItemId>) -> Result<(), VectorError> {
    for item in items {
        if !seen.insert(item.id) {
            return Err(VectorError::DuplicateId(item.id));
        }
        if !item.transform.iter().all(|v| v.is_finite()) {
            return Err(VectorError::NotFinite);
        }
        match &item.kind {
            ItemKind::Shape { anchors, closed } => {
                bounds(anchors, *closed)?;
            }
            ItemKind::Group { children, .. } => validate(children, seen)?,
        }
    }
    Ok(())
}

impl TryFrom<SceneRepr> for Scene {
    type Error = VectorError;

    fn try_from(repr: SceneRepr) -> Result<Self, VectorError> {
        if !repr.resolution.is_valid() {
            return Err(VectorError::BadResolution);
        }
        if !repr.frame_rate.is_valid() {
            return Err(VectorError::BadFrameRate);
        }
        let mut seen = HashSet::new();
        validate(&repr.items, &mut seen)?;
        let after_last = seen.iter().map(|id| id.0 + 1).max().unwrap_or(1);
        Ok(Self {
            name: repr.name,
            resolution: repr.resolution,
            frame_rate: repr.frame_rate,
            macros: repr.macros,
            effects: repr.effects,
            transition_ms: repr.transition_ms,
            layer: repr.layer,
            items: repr.items,
            next_id: repr.next_id.max(after_last),
        })
    }
}

/// Default fade between scenes, in milliseconds.
pub const DEFAULT_TRANSITION_MS: u32 = 500;

fn find_in(items: &[Item], id: ItemId) -> Option<&Item> {
    for item in items {
        if item.id == id {
            return Some(item);
        }
        if let ItemKind::Group { children, .. } = &item.kind
            && let Some(found) = find_in(children, id)
        {
            return Some(found);
        }
    }
    None
}

fn find_in_mut(items: &mut [Item], id: ItemId) -> Option<&mut Item> {
    for item in items {
        if item.id == id {
            return Some(item);
        }
        if let ItemKind::Group { children, .. } = &mut item.kind
            && let Some(found) = find_in_mut(children, id)
        {
            return Some(found);
        }
    }
    None
}

/// Parent of `id`: `Some(None)` at the root, `Some(Some(group))` inside a
/// group, `None` when the item does not exist.
pub(super) fn parent_in(
    items: &[Item],
    id: ItemId,
    parent: Option<ItemId>,
) -> Option<Option<ItemId>> {
    for item in items {
        if item.id == id {
            return Some(parent);
        }
        if let ItemKind::Group { children, .. } = &item.kind
            && let Some(found) = parent_in(children, id, Some(item.id))
        {
            return Some(found);
        }
    }
    None
}

fn transformed(rect: Bounds, t: &[f32; 6]) -> Bounds {
    let corners = [
        (rect.min.x, rect.min.y),
        (rect.max.x, rect.min.y),
        (rect.max.x, rect.max.y),
        (rect.min.x, rect.max.y),
    ]
    .map(|(x, y)| Pos::new(t[0] * x + t[2] * y + t[4], t[1] * x + t[3] * y + t[5]));
    let first = Bounds {
        min: corners[0],
        max: corners[0],
    };
    corners[1..]
        .iter()
        .fold(first, |acc, p| acc.union(Bounds { min: *p, max: *p }))
}

impl Scene {
    /// An empty scene, 1920 × 1080 at 60 fps.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            resolution: Resolution::HD_1080,
            frame_rate: FrameRate::FPS_60,
            macros: [Unit::ZERO; DASHBOARD_SIZE],
            effects: Vec::new(),
            transition_ms: DEFAULT_TRANSITION_MS,
            layer: LayerSettings::default(),
            items: Vec::new(),
            next_id: 1,
        }
    }

    /// Rewrites every file path of the scene (media and effect files) with
    /// `f`.
    pub fn map_paths(&mut self, f: &dyn Fn(&Path) -> PathBuf) {
        fn effect(e: &mut Effect, f: &dyn Fn(&Path) -> PathBuf) {
            if let Some(file) = &mut e.file {
                *file = f(file);
            }
        }
        fn paint(p: &mut Paint, f: &dyn Fn(&Path) -> PathBuf) {
            if let Paint::Source { source } = p {
                if let Some(path) = source.path_mut() {
                    *path = f(path);
                }
                if let Some(generator) = source.generator_mut() {
                    effect(generator, f);
                }
                if let crate::MediaSource::Patch { patch } = source {
                    patch.effects_mut().for_each(|e| effect(e, f));
                }
            }
        }
        fn walk(items: &mut [Item], f: &dyn Fn(&Path) -> PathBuf) {
            for item in items {
                for state in item.appearance.states_mut() {
                    for p in state.paints_mut() {
                        paint(p, f);
                    }
                }
                item.effects.iter_mut().for_each(|e| effect(e, f));
                if let ItemKind::Group { children, .. } = &mut item.kind {
                    walk(children, f);
                }
            }
        }
        walk(&mut self.items, f);
        self.effects.iter_mut().for_each(|e| effect(e, f));
    }

    /// Top level items, from back to front.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The item with this identifier, anywhere in the tree.
    pub fn find(&self, id: ItemId) -> Option<&Item> {
        find_in(&self.items, id)
    }

    /// Mutable access to the item with this identifier.
    pub fn find_mut(&mut self, id: ItemId) -> Option<&mut Item> {
        find_in_mut(&mut self.items, id)
    }

    pub(super) fn fresh_id(&mut self) -> ItemId {
        let id = ItemId(self.next_id);
        self.next_id += 1;
        id
    }

    /// The list holding the members of `parent` (the top level for `None`).
    pub(super) fn list_mut(
        &mut self,
        parent: Option<ItemId>,
    ) -> Result<&mut Vec<Item>, VectorError> {
        match parent {
            None => Ok(&mut self.items),
            Some(id) => match self.find_mut(id) {
                None => Err(VectorError::UnknownItem(id)),
                Some(item) => match &mut item.kind {
                    ItemKind::Group { children, .. } => Ok(children),
                    ItemKind::Shape { .. } => Err(VectorError::NotAGroup(id)),
                },
            },
        }
    }

    /// Adds a shape in front of the members of `parent` (the top level for
    /// `None`).
    ///
    /// # Errors
    ///
    /// [`VectorError::TooFewAnchors`] or [`VectorError::NotFinite`] for bad
    /// anchors; [`VectorError::UnknownItem`] or [`VectorError::NotAGroup`]
    /// for a bad parent.
    pub fn add_shape(
        &mut self,
        parent: Option<ItemId>,
        name: &str,
        anchors: Vec<Anchor>,
        closed: bool,
    ) -> Result<ItemId, VectorError> {
        bounds(&anchors, closed)?;
        self.list_mut(parent)?;
        let id = self.fresh_id();
        let item = Item::new(id, name.to_owned(), ItemKind::Shape { anchors, closed });
        self.list_mut(parent)?.push(item);
        Ok(id)
    }

    /// Wraps `ids` in a new group, named "Groupe", at the place of the
    /// front-most of them. Their relative order is kept.
    ///
    /// # Errors
    ///
    /// [`VectorError::EmptySelection`], [`VectorError::UnknownItem`], or
    /// [`VectorError::NotSiblings`] when the items have different parents.
    pub fn group(&mut self, ids: &[ItemId]) -> Result<ItemId, VectorError> {
        let first = *ids.first().ok_or(VectorError::EmptySelection)?;
        let parent = parent_in(&self.items, first, None).ok_or(VectorError::UnknownItem(first))?;
        for id in ids {
            let found = parent_in(&self.items, *id, None).ok_or(VectorError::UnknownItem(*id))?;
            if found != parent {
                return Err(VectorError::NotSiblings);
            }
        }
        let group_id = self.fresh_id();
        let list = self.list_mut(parent)?;
        let mut members = Vec::new();
        let mut at = 0;
        let mut index = 0;
        while index < list.len() {
            if ids.contains(&list[index].id) {
                members.push(list.remove(index));
                at = index;
            } else {
                index += 1;
            }
        }
        list.insert(
            at,
            Item::new(
                group_id,
                "Groupe".to_owned(),
                ItemKind::Group {
                    children: members,
                    clip: false,
                },
            ),
        );
        Ok(group_id)
    }

    /// Dissolves a group: its members take its place, in order. Returns
    /// their identifiers.
    ///
    /// # Errors
    ///
    /// [`VectorError::UnknownItem`], or [`VectorError::NotAGroup`] for a
    /// shape.
    pub fn ungroup(&mut self, id: ItemId) -> Result<Vec<ItemId>, VectorError> {
        let parent = parent_in(&self.items, id, None).ok_or(VectorError::UnknownItem(id))?;
        if !matches!(self.find(id).map(|i| &i.kind), Some(ItemKind::Group { .. })) {
            return Err(VectorError::NotAGroup(id));
        }
        let list = self.list_mut(parent)?;
        let index = list
            .iter()
            .position(|i| i.id == id)
            .ok_or(VectorError::UnknownItem(id))?;
        let ItemKind::Group { children, .. } = list.remove(index).kind else {
            return Err(VectorError::NotAGroup(id));
        };
        let freed = children.iter().map(|c| c.id).collect();
        list.splice(index..index, children);
        Ok(freed)
    }

    /// Moves an item among its siblings.
    ///
    /// # Errors
    ///
    /// [`VectorError::UnknownItem`].
    pub fn move_item(&mut self, id: ItemId, to: Placement) -> Result<(), VectorError> {
        let parent = parent_in(&self.items, id, None).ok_or(VectorError::UnknownItem(id))?;
        let list = self.list_mut(parent)?;
        let index = list
            .iter()
            .position(|i| i.id == id)
            .ok_or(VectorError::UnknownItem(id))?;
        let target = match to {
            Placement::Front => list.len() - 1,
            Placement::Back => 0,
            Placement::Forward => (index + 1).min(list.len() - 1),
            Placement::Backward => index.saturating_sub(1),
        };
        let item = list.remove(index);
        list.insert(target, item);
        Ok(())
    }

    /// Removes an item, and its members when it is a group.
    ///
    /// # Errors
    ///
    /// [`VectorError::UnknownItem`].
    pub fn remove(&mut self, id: ItemId) -> Result<Item, VectorError> {
        let parent = parent_in(&self.items, id, None).ok_or(VectorError::UnknownItem(id))?;
        let list = self.list_mut(parent)?;
        let index = list
            .iter()
            .position(|i| i.id == id)
            .ok_or(VectorError::UnknownItem(id))?;
        Ok(list.remove(index))
    }

    /// Rectangle around an item, in its parent's coordinates: its transform
    /// is applied, and a group covers all its members. An empty group has
    /// [`Bounds::EMPTY`].
    ///
    /// # Errors
    ///
    /// [`VectorError::UnknownItem`].
    pub fn bounds_of(&self, id: ItemId) -> Result<Bounds, VectorError> {
        let item = self.find(id).ok_or(VectorError::UnknownItem(id))?;
        let own = match &item.kind {
            ItemKind::Shape { anchors, closed } => bounds(anchors, *closed)?,
            ItemKind::Group { children, .. } => {
                let mut union: Option<Bounds> = None;
                for child in children {
                    let b = self.bounds_of(child.id)?;
                    union = Some(union.map_or(b, |u| u.union(b)));
                }
                union.unwrap_or(Bounds::EMPTY)
            }
        };
        Ok(transformed(own, &item.transform))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::{Anchor, Bounds, Pos, VectorError};

    fn tri(x: f32) -> Vec<Anchor> {
        vec![
            Anchor::corner(Pos::new(x, 0.0)),
            Anchor::corner(Pos::new(x + 10.0, 0.0)),
            Anchor::corner(Pos::new(x, 10.0)),
        ]
    }

    fn add(scene: &mut Scene, name: &str, x: f32) -> ItemId {
        scene.add_shape(None, name, tri(x), true).unwrap()
    }

    fn names(scene: &Scene) -> Vec<String> {
        scene.items().iter().map(|i| i.name.clone()).collect()
    }

    #[test]
    fn group_then_ungroup_of_neighbours_restores_the_original_tree() {
        let mut s = Scene::new("s");
        let a = add(&mut s, "A", 0.0);
        let b = add(&mut s, "B", 20.0);
        add(&mut s, "C", 40.0);
        let before = s.items().to_vec();
        let group = s.group(&[a, b]).unwrap();
        assert_eq!(names(&s), ["Groupe", "C"]);
        assert_eq!(s.ungroup(group).unwrap(), [a, b]);
        assert_eq!(s.items(), before.as_slice());
    }

    #[test]
    fn ungroup_puts_the_children_where_the_group_was() {
        let mut s = Scene::new("s");
        let a = add(&mut s, "A", 0.0);
        add(&mut s, "B", 20.0);
        let c = add(&mut s, "C", 40.0);
        let group = s.group(&[a, c]).unwrap();
        assert_eq!(names(&s), ["B", "Groupe"]);
        assert_eq!(s.ungroup(group).unwrap(), [a, c]);
        assert_eq!(names(&s), ["B", "A", "C"]);
    }

    #[test]
    fn group_takes_the_place_of_the_front_most_member() {
        let mut s = Scene::new("s");
        let a = add(&mut s, "A", 0.0);
        add(&mut s, "B", 20.0);
        let c = add(&mut s, "C", 40.0);
        add(&mut s, "D", 60.0);
        s.group(&[a, c]).unwrap();
        assert_eq!(names(&s), ["B", "Groupe", "D"]);
    }

    #[test]
    fn grouping_elements_with_different_parents_is_refused() {
        let mut s = Scene::new("s");
        let a = add(&mut s, "A", 0.0);
        let g = s.group(&[a]).unwrap();
        let inner = s.add_shape(Some(g), "In", tri(0.0), true).unwrap();
        let outer = add(&mut s, "Out", 5.0);
        assert_eq!(s.group(&[inner, outer]), Err(VectorError::NotSiblings));
    }

    #[test]
    fn ungroup_of_a_shape_is_refused() {
        let mut s = Scene::new("s");
        let a = add(&mut s, "A", 0.0);
        assert_eq!(s.ungroup(a), Err(VectorError::NotAGroup(a)));
    }

    #[test]
    fn ids_are_never_reused_after_removal() {
        let mut s = Scene::new("s");
        let a = add(&mut s, "A", 0.0);
        s.remove(a).unwrap();
        let b = add(&mut s, "B", 0.0);
        assert_ne!(a, b);
        assert_eq!(s.remove(a).map(|_| ()), Err(VectorError::UnknownItem(a)));
    }

    #[test]
    fn group_bounds_are_the_union_of_children() {
        let mut s = Scene::new("s");
        let a = add(&mut s, "A", 0.0);
        let b = add(&mut s, "B", 100.0);
        let g = s.group(&[a, b]).unwrap();
        let got = s.bounds_of(g).unwrap();
        assert_eq!(
            (got.min, got.max),
            (Pos::new(0.0, 0.0), Pos::new(110.0, 10.0))
        );
    }

    #[test]
    fn bounds_apply_the_transform_of_children() {
        let mut s = Scene::new("s");
        let a = add(&mut s, "A", 0.0);
        s.find_mut(a).unwrap().transform = [1.0, 0.0, 0.0, 1.0, 50.0, 5.0];
        let got = s.bounds_of(a).unwrap();
        assert_eq!(
            (got.min, got.max),
            (Pos::new(50.0, 5.0), Pos::new(60.0, 15.0))
        );
    }

    #[test]
    fn move_front_and_back_change_only_the_order() {
        let mut s = Scene::new("s");
        let a = add(&mut s, "A", 0.0);
        let b = add(&mut s, "B", 20.0);
        add(&mut s, "C", 40.0);
        s.move_item(a, Placement::Front).unwrap();
        assert_eq!(names(&s), ["B", "C", "A"]);
        s.move_item(a, Placement::Backward).unwrap();
        assert_eq!(names(&s), ["B", "A", "C"]);
        s.move_item(b, Placement::Forward).unwrap();
        assert_eq!(names(&s), ["A", "B", "C"]);
        s.move_item(a, Placement::Back).unwrap();
        assert_eq!(names(&s), ["A", "B", "C"]);
    }

    #[test]
    fn removing_the_last_child_of_a_group_keeps_an_empty_group() {
        let mut s = Scene::new("s");
        let a = add(&mut s, "A", 0.0);
        let g = s.group(&[a]).unwrap();
        s.remove(a).unwrap();
        assert!(s.find(g).is_some());
        assert_eq!(s.bounds_of(g), Ok(Bounds::EMPTY));
    }

    #[test]
    fn empty_scene_has_no_items_and_no_panic_on_bounds() {
        let mut s = Scene::new("s");
        assert!(s.items().is_empty());
        assert_eq!(s.group(&[]).map(|_| ()), Err(VectorError::EmptySelection));
    }

    #[test]
    fn a_shape_with_one_anchor_is_refused() {
        let mut s = Scene::new("s");
        let one = vec![Anchor::corner(Pos::new(0.0, 0.0))];
        assert_eq!(
            s.add_shape(None, "x", one, false),
            Err(VectorError::TooFewAnchors)
        );
    }
}
