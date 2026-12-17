//! The pen: one tool for drawing, continuing, adding and deleting points
//! and converting them. What a click does depends on what is under it.

use prism_core::vector::{Anchor, ItemId, ItemKind, Pos, Scene, remove_anchor, split_segment};

use super::{Editor, Gesture, Mods, Snapshot, constrain_angle, dist, shapes_under, snapshot_of};
use crate::vector::hit::{hit_anchor, hit_handle, hit_segment};

/// The open path being drawn: the anchors so far and the item that shows
/// them once there are two.
#[derive(Clone, Debug)]
pub(super) struct PenPath {
    pub(super) item: Option<ItemId>,
    pub(super) anchors: Vec<Anchor>,
}

/// What a click of the pen does where it lands.
enum PenTarget {
    /// Alt on a point or a handle: corner or smooth.
    Convert,
    /// An end of the selected open path: go on drawing from it.
    Continue { id: ItemId, from_start: bool },
    /// A point of a selected shape: remove it.
    Delete { id: ItemId, index: usize },
    /// A segment of a selected shape: add a point.
    Add { id: ItemId, segment: usize, t: f32 },
    /// Anywhere else: start a new path.
    New,
}

/// What the pen would do under the pointer, as the cursor tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PenHint {
    New,
    Continue,
    Add,
    Delete,
    Convert,
}

/// Turns the end of an open path around, so that drawing goes on from its
/// first anchor as from its last.
fn reversed(anchors: &[Anchor]) -> Vec<Anchor> {
    anchors
        .iter()
        .rev()
        .map(|a| Anchor {
            handle_in: a.handle_out,
            handle_out: a.handle_in,
            ..*a
        })
        .collect()
}

impl Editor {
    /// The last anchor of the path being drawn, for the preview of the
    /// next segment.
    pub(crate) fn pen_last(&self) -> Option<Anchor> {
        self.pen.as_ref().and_then(|p| p.anchors.last().copied())
    }

    fn pen_sync(&mut self, scene: &mut Scene, closed: bool) {
        let Some(pen) = &mut self.pen else { return };
        if pen.anchors.len() < 2 {
            return;
        }
        match pen.item {
            Some(id) => {
                if let Some((anchors, flag)) = scene.shape_mut(id) {
                    anchors.clone_from(&pen.anchors);
                    *flag = closed;
                }
            }
            None => {
                if let Ok(id) = scene.add_shape(self.context, "Tracé", pen.anchors.clone(), closed)
                {
                    if let Some(item) = scene.find_mut(id) {
                        item.appearance = self.style.appearance(closed);
                    }
                    pen.item = Some(id);
                    self.selection = vec![id];
                    self.anchors.clear();
                }
            }
        }
    }

    /// What a click of the pen at `at` would do, for the cursor and for
    /// [`Editor::pen_press`]. Only the selected shapes can be edited: the
    /// pen over anything else starts a new path.
    fn pen_target(&self, scene: &Scene, at: Pos, alt: bool) -> PenTarget {
        let tolerance = self.tolerance();
        let mut shapes = Vec::new();
        shapes_under(scene, &self.selection, &mut shapes);
        shapes.retain(|id| scene.find(*id).is_some_and(|i| i.visible && !i.locked));
        let on_anchor = hit_anchor(scene, &shapes, at, tolerance);
        if alt {
            let on_handle = self.anchors.iter().any(|(id, index)| {
                scene.find(*id).is_some_and(|item| match &item.kind {
                    ItemKind::Shape { anchors, .. } => anchors
                        .get(*index)
                        .is_some_and(|a| hit_handle(a, at, tolerance).is_some()),
                    ItemKind::Group { .. } => false,
                })
            });
            if on_anchor.is_some() || on_handle {
                return PenTarget::Convert;
            }
        }
        // The ends of a selected open path: drawing goes on from there.
        for id in shapes.iter().rev() {
            let Some(item) = scene.find(*id) else {
                continue;
            };
            let ItemKind::Shape {
                anchors,
                closed: false,
            } = &item.kind
            else {
                continue;
            };
            let (Some(first), Some(last)) = (anchors.first(), anchors.last()) else {
                continue;
            };
            if dist(last.position, at) <= tolerance {
                return PenTarget::Continue {
                    id: *id,
                    from_start: false,
                };
            }
            if dist(first.position, at) <= tolerance {
                return PenTarget::Continue {
                    id: *id,
                    from_start: true,
                };
            }
        }
        if let Some((id, index)) = on_anchor {
            return PenTarget::Delete { id, index };
        }
        for id in shapes.iter().rev() {
            if let Some((segment, t)) = hit_segment(scene, *id, at, tolerance) {
                return PenTarget::Add {
                    id: *id,
                    segment,
                    t,
                };
            }
        }
        PenTarget::New
    }

    /// What the pen would do at `at`, for the cursor; `None` while a path
    /// is being drawn, when a click only adds a point to it.
    pub(crate) fn pen_hint(&self, scene: &Scene, at: Pos, alt: bool) -> Option<PenHint> {
        if self.pen.is_some() {
            return None;
        }
        Some(match self.pen_target(scene, at, alt) {
            PenTarget::Convert => PenHint::Convert,
            PenTarget::Continue { .. } => PenHint::Continue,
            PenTarget::Delete { .. } => PenHint::Delete,
            PenTarget::Add { .. } => PenHint::Add,
            PenTarget::New => PenHint::New,
        })
    }

    /// The pointer goes down with the pen.
    pub(super) fn pen_press(&mut self, scene: &mut Scene, at: Pos, mods: Mods) {
        if self.pen.is_none() {
            match self.pen_target(scene, at, mods.alt) {
                PenTarget::Convert => {
                    self.convert_press(scene, at);
                }
                PenTarget::Continue { id, from_start } => {
                    let Some(item) = scene.find(id) else { return };
                    let ItemKind::Shape { anchors, .. } = &item.kind else {
                        return;
                    };
                    if from_start {
                        self.pen = Some(PenPath {
                            item: Some(id),
                            anchors: reversed(anchors),
                        });
                        self.pen_sync(scene, false);
                    } else {
                        self.pen = Some(PenPath {
                            item: Some(id),
                            anchors: anchors.clone(),
                        });
                    }
                }
                PenTarget::Delete { id, index } => self.delete_anchor(scene, id, index),
                PenTarget::Add { id, segment, t } => self.add_anchor(scene, id, segment, t, at),
                PenTarget::New => {
                    self.clear_selection();
                    self.pen = Some(PenPath {
                        item: None,
                        anchors: vec![Anchor::corner(at)],
                    });
                    self.gesture = Some(Gesture::Pen { closing: false });
                }
            }
            return;
        }
        let tolerance = self.tolerance();
        let Some(pen) = &mut self.pen else { return };
        // Closing: the first anchor of a path of three or more.
        if pen.anchors.len() >= 3
            && pen
                .anchors
                .first()
                .is_some_and(|a| dist(a.position, at) <= tolerance)
        {
            self.pen_sync(scene, true);
            if let Some(item) = self.pen.as_ref().and_then(|p| p.item)
                && let Some(shape) = scene.find_mut(item)
            {
                shape.appearance = self.style.appearance(true);
            }
            self.gesture = Some(Gesture::Pen { closing: true });
            return;
        }
        let mut point = at;
        if mods.shift
            && let Some(last) = pen.anchors.last()
        {
            point = constrain_angle(last.position, at);
        }
        pen.anchors.push(Anchor::corner(point));
        self.pen_sync(scene, false);
        self.gesture = Some(Gesture::Pen { closing: false });
    }

    /// The pointer moves with the button down after a pen click: the
    /// handles of the new point (or of the first one when closing).
    pub(super) fn pen_drag(&mut self, scene: &mut Scene, to: Pos, mods: Mods, closing: bool) {
        let Some(pen) = &mut self.pen else { return };
        let index = if closing { 0 } else { pen.anchors.len() - 1 };
        let Some(anchor) = pen.anchors.get(index).copied() else {
            return;
        };
        let target = if mods.shift {
            constrain_angle(anchor.position, to)
        } else {
            to
        };
        let mut updated = Anchor::smooth(anchor.position, target);
        if closing {
            // Closing on the first anchor: the path arrives by the handle
            // that is dragged, and leaves the opposite way.
            updated = Anchor {
                handle_in: target,
                handle_out: Pos::new(
                    2.0 * anchor.position.x - target.x,
                    2.0 * anchor.position.y - target.y,
                ),
                ..updated
            };
        }
        if mods.alt {
            // Alt breaks the handles: only the dragged one follows.
            if closing {
                updated.handle_out = anchor.handle_out;
            } else {
                updated.handle_in = anchor.handle_in;
            }
            updated.smooth = false;
        }
        pen.anchors[index] = updated;
        self.pen_sync(scene, closing);
    }

    /// Ends the path being drawn. Returns whether there was one.
    pub(super) fn finish_path(&mut self, _scene: &mut Scene) -> bool {
        self.finish_pen()
    }

    /// Leaves the path being drawn open, selected if it has a shape.
    pub(crate) fn finish_pen(&mut self) -> bool {
        let Some(pen) = self.pen.take() else {
            return false;
        };
        if let Some(id) = pen.item {
            self.selection = vec![id];
        }
        true
    }

    /// A new point on segment `segment` of `id`, at `t` along it, which
    /// can be dragged at once.
    fn add_anchor(&mut self, scene: &mut Scene, id: ItemId, segment: usize, t: f32, at: Pos) {
        let Some((points, closed)) = scene.shape_mut(id) else {
            return;
        };
        let closed = *closed;
        let index = split_segment(points, closed, segment, t);
        self.selection = vec![id];
        self.anchors.clear();
        self.anchors.insert((id, index));
        let snapshot: Snapshot = snapshot_of(scene, &[id]);
        self.gesture = Some(Gesture::Anchors {
            start: at,
            snapshot,
            moved: self.anchors.clone(),
        });
    }

    /// Removes anchor `index` of `id`, unless too few would be left.
    fn delete_anchor(&mut self, scene: &mut Scene, id: ItemId, index: usize) {
        if let Some((points, closed)) = scene.shape_mut(id) {
            let closed = *closed;
            if remove_anchor(points, closed, index) {
                self.selection = vec![id];
                self.anchors.clear();
            }
        }
    }

    /// The pointer goes down with the convert tool: on a point, to pull
    /// handles out of it or take them back; on a handle, to break it.
    pub(super) fn convert_press(&mut self, scene: &mut Scene, at: Pos) {
        let tolerance = self.tolerance();
        let mut shapes = Vec::new();
        shapes_under(scene, &self.selection, &mut shapes);
        for (id, index) in self.anchors.clone() {
            if let Some(item) = scene.find(id)
                && let ItemKind::Shape { anchors, .. } = &item.kind
                && let Some(anchor) = anchors.get(index)
                && let Some(out) = hit_handle(anchor, at, tolerance)
            {
                self.gesture = Some(Gesture::Handle {
                    item: id,
                    index,
                    out,
                    original: Anchor {
                        smooth: false,
                        ..*anchor
                    },
                });
                return;
            }
        }
        let mut all = Vec::new();
        let top: Vec<ItemId> = scene.items().iter().map(|i| i.id).collect();
        shapes_under(scene, &top, &mut all);
        let pool = if shapes.is_empty() { &all } else { &shapes };
        let Some((id, index)) = hit_anchor(scene, pool, at, tolerance) else {
            return;
        };
        let Some(item) = scene.find(id) else { return };
        let ItemKind::Shape { anchors, .. } = &item.kind else {
            return;
        };
        let original = anchors[index];
        self.selection = vec![id];
        self.anchors.clear();
        self.anchors.insert((id, index));
        self.gesture = Some(Gesture::Convert {
            item: id,
            index,
            original,
        });
    }
}

/// Convert tool dragged: handles come out of the point, mirrored unless
/// `alt` is held.
pub(super) fn convert_drag(
    scene: &mut Scene,
    item: ItemId,
    index: usize,
    original: &Anchor,
    to: Pos,
    mods: Mods,
) {
    let target = if mods.shift {
        constrain_angle(original.position, to)
    } else {
        to
    };
    let mut anchor = Anchor::smooth(original.position, target);
    if mods.alt {
        anchor.handle_in = original.handle_in;
        anchor.smooth = false;
    }
    if let Some((anchors, _)) = scene.shape_mut(item)
        && let Some(slot) = anchors.get_mut(index)
    {
        *slot = anchor;
    }
}

/// A click of the convert tool on a point with handles takes them back,
/// making a corner.
pub(super) fn retract_handles(scene: &mut Scene, item: ItemId, index: usize, original: &Anchor) {
    let has_handles = dist(original.handle_in, original.position) > 1e-3
        || dist(original.handle_out, original.position) > 1e-3;
    if !has_handles {
        return;
    }
    if let Some((anchors, _)) = scene.shape_mut(item)
        && let Some(slot) = anchors.get_mut(index)
    {
        *slot = Anchor::corner(original.position);
    }
}
