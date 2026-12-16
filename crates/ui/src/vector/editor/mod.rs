//! The state of the vector editor and its gestures.
//!
//! Every gesture is a call with positions in scene pixels, so the logic is
//! tested without a window. A gesture starts with `press`, goes on with
//! `drag` and ends with `release`; the scene changes while it goes on, and
//! the document turns the whole gesture into one undo step.

use std::collections::BTreeSet;
use std::f32::consts::FRAC_PI_4;

use prism_core::vector::{
    Affine, Anchor, Appearance, Bounds, ItemId, ItemKind, Paint, Pos, Scene, ellipse, rectangle,
    remove_anchor,
};

pub(crate) mod organize;
mod pen;

use super::hit::{hit_anchor, hit_handle, hit_item, hit_segment, hit_shape};
use super::tool::Tool;
use super::view::View;
use pen::{convert_drag, retract_handles};

/// Pixels of the screen within which a click reaches a point or a line.
pub(crate) const HIT_PIXELS: f32 = 6.0;
/// Pixels a drag must travel before it counts as a drag.
const DRAG_PIXELS: f32 = 3.0;

/// Modifier keys held during a gesture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mods {
    pub(crate) shift: bool,
    pub(crate) alt: bool,
    pub(crate) command: bool,
}

/// Keys the editor acts on besides the tool keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditKey {
    Left,
    Right,
    Up,
    Down,
    Delete,
    Enter,
    Escape,
    SelectAll,
}

/// Colours given to a new shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Style {
    pub(crate) fill: Option<[f32; 4]>,
    pub(crate) stroke: Option<[f32; 4]>,
    pub(crate) width: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            fill: Some([1.0, 1.0, 1.0, 1.0]),
            stroke: None,
            width: 4.0,
        }
    }
}

impl Style {
    /// The appearance of a new shape: closed shapes take the fill, open
    /// ones (which have no inside) an outline.
    pub(crate) fn appearance(&self, closed: bool) -> Appearance {
        let solid = |color| Paint::Solid { color };
        let mut appearance = if closed {
            Appearance::new(self.fill.map(solid), self.stroke.map(solid))
        } else {
            let line = self.stroke.or(self.fill).unwrap_or([1.0; 4]);
            Appearance::new(None, Some(solid(line)))
        };
        appearance.stroke_style.width = self.width;
        appearance
    }
}

/// What a click without drag does once the button goes up: the press had
/// to keep a multiple selection for a possible drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    OnlyItem(ItemId),
    DeselectItem(ItemId),
    OnlyAnchor(ItemId, usize),
    DeselectAnchor(ItemId, usize),
}

/// Geometry of shapes before a gesture, to compute each frame from the
/// start and not from the last frame.
type Snapshot = Vec<(ItemId, Vec<Anchor>)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShapeKind {
    Rectangle,
    Ellipse,
}

#[derive(Clone, Debug)]
enum Gesture {
    Move {
        start: Pos,
        snapshot: Snapshot,
        copied: bool,
        alt: bool,
    },
    Scale {
        pivot: Pos,
        grab: Pos,
        handle: usize,
        centre: Pos,
        snapshot: Snapshot,
    },
    Rotate {
        centre: Pos,
        start_angle: f32,
        snapshot: Snapshot,
    },
    Marquee {
        start: Pos,
        end: Pos,
        additive: bool,
        base: (Vec<ItemId>, BTreeSet<(ItemId, usize)>),
    },
    Anchors {
        start: Pos,
        snapshot: Snapshot,
        moved: BTreeSet<(ItemId, usize)>,
    },
    Handle {
        item: ItemId,
        index: usize,
        out: bool,
        original: Anchor,
    },
    Segment {
        item: ItemId,
        segment: usize,
        t: f32,
        start: Pos,
        snapshot: Snapshot,
    },
    Create {
        kind: ShapeKind,
        start: Pos,
        item: Option<ItemId>,
    },
    /// Dragging out the handles of the anchor the pen just placed.
    Pen { closing: bool },
    /// Pulling handles out of a point, or breaking them, with the convert
    /// tool.
    Convert {
        item: ItemId,
        index: usize,
        original: Anchor,
    },
}

/// The editor: the current tool, what is selected and the gesture going on.
#[derive(Debug)]
pub(crate) struct Editor {
    pub(crate) tool: Tool,
    pub(crate) view: View,
    /// Selected items.
    pub(crate) selection: Vec<ItemId>,
    /// Selected anchors, for the direct selection.
    pub(crate) anchors: BTreeSet<(ItemId, usize)>,
    /// Group being edited from inside, if any.
    pub(crate) context: Option<ItemId>,
    pub(crate) style: Style,
    gesture: Option<Gesture>,
    /// Where the pointer pressed, to tell a click from a drag.
    pressed_at: Option<Pos>,
    pending: Option<Pending>,
    /// The path the pen is drawing.
    pen: Option<pen::PenPath>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            tool: Tool::Selection,
            view: View::default(),
            selection: Vec::new(),
            anchors: BTreeSet::new(),
            context: None,
            style: Style::default(),
            gesture: None,
            pressed_at: None,
            pending: None,
            pen: None,
        }
    }
}

fn dist(a: Pos, b: Pos) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// `to` moved so that the line from `from` to it is a multiple of 45°.
pub(crate) fn constrain_angle(from: Pos, to: Pos) -> Pos {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx.hypot(dy);
    if length <= f32::EPSILON {
        return to;
    }
    let step = (dy.atan2(dx) / FRAC_PI_4).round() * FRAC_PI_4;
    Pos::new(from.x + length * step.cos(), from.y + length * step.sin())
}

fn translation(dx: f32, dy: f32) -> Affine {
    [1.0, 0.0, 0.0, 1.0, dx, dy]
}

fn shapes_under(scene: &Scene, ids: &[ItemId], out: &mut Vec<ItemId>) {
    for id in ids {
        let Some(item) = scene.find(*id) else {
            continue;
        };
        if item.locked {
            continue;
        }
        match &item.kind {
            ItemKind::Shape { .. } => out.push(*id),
            ItemKind::Group { children, .. } => {
                let members: Vec<ItemId> = children.iter().map(|c| c.id).collect();
                shapes_under(scene, &members, out);
            }
        }
    }
}

fn snapshot_of(scene: &Scene, ids: &[ItemId]) -> Snapshot {
    let mut shapes = Vec::new();
    shapes_under(scene, ids, &mut shapes);
    shapes
        .into_iter()
        .filter_map(|id| match &scene.find(id)?.kind {
            ItemKind::Shape { anchors, .. } => Some((id, anchors.clone())),
            ItemKind::Group { .. } => None,
        })
        .collect()
}

fn apply_snapshot(scene: &mut Scene, snapshot: &Snapshot, m: &Affine) {
    for (id, original) in snapshot {
        if let Some((anchors, _)) = scene.shape_mut(*id) {
            *anchors = original.iter().map(|a| a.transformed(m)).collect();
        }
    }
}

fn union_bounds(scene: &Scene, ids: &[ItemId]) -> Option<Bounds> {
    ids.iter()
        .filter_map(|id| scene.bounds_of(*id).ok())
        .reduce(Bounds::union)
}

fn handle_positions(b: &Bounds) -> [Pos; 8] {
    let (cx, cy) = ((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0);
    [
        Pos::new(b.min.x, b.min.y),
        Pos::new(b.max.x, b.min.y),
        Pos::new(b.max.x, b.max.y),
        Pos::new(b.min.x, b.max.y),
        Pos::new(cx, b.min.y),
        Pos::new(b.max.x, cy),
        Pos::new(cx, b.max.y),
        Pos::new(b.min.x, cy),
    ]
}

fn bounds_centre(b: &Bounds) -> Pos {
    Pos::new((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0)
}

fn intersects(a: &Bounds, b: &Bounds) -> bool {
    a.min.x <= b.max.x && a.max.x >= b.min.x && a.min.y <= b.max.y && a.max.y >= b.min.y
}

impl Editor {
    /// Pixels of the screen in scene units.
    pub(crate) fn tolerance(&self) -> f32 {
        HIT_PIXELS / self.view.zoom
    }

    /// The tool in effect while `mods` are held: the command key turns the
    /// selection into direct selection and back, and the pen into the
    /// direct selection.
    pub(crate) fn effective_tool(&self, mods: Mods) -> Tool {
        match (self.tool, mods.command) {
            (Tool::Selection, true) | (Tool::Pen, true) => Tool::Direct,
            (Tool::Direct, true) => Tool::Selection,
            (tool, _) => tool,
        }
    }

    /// Whether a gesture is going on.
    pub(crate) fn gesture_open(&self) -> bool {
        self.gesture.is_some()
    }

    /// The marquee being dragged, as two corners.
    pub(crate) fn marquee(&self) -> Option<(Pos, Pos)> {
        match &self.gesture {
            Some(Gesture::Marquee { start, end, .. }) => Some((*start, *end)),
            _ => None,
        }
    }

    /// Forgets selected items and anchors that no longer exist.
    pub(crate) fn prune(&mut self, scene: &Scene) {
        self.selection.retain(|id| scene.find(*id).is_some());
        if self
            .pen
            .as_ref()
            .and_then(|p| p.item)
            .is_some_and(|id| scene.find(id).is_none())
        {
            self.pen = None;
        }
        self.anchors.retain(|(id, index)| {
            scene
                .find(*id)
                .is_some_and(|item| matches!(&item.kind, ItemKind::Shape { anchors, .. } if *index < anchors.len()))
        });
        if self.context.is_some_and(|id| scene.find(id).is_none()) {
            self.context = None;
        }
    }

    /// The rectangle around the selection.
    pub(crate) fn selection_bounds(&self, scene: &Scene) -> Option<Bounds> {
        union_bounds(scene, &self.selection)
    }

    fn select_only(&mut self, id: ItemId) {
        self.selection = vec![id];
        self.anchors.clear();
    }

    fn clear_selection(&mut self) {
        self.selection.clear();
        self.anchors.clear();
    }

    fn select_all_anchors_of(&mut self, scene: &Scene, id: ItemId) {
        self.anchors.clear();
        if let Some(item) = scene.find(id)
            && let ItemKind::Shape { anchors, .. } = &item.kind
        {
            self.anchors.extend((0..anchors.len()).map(|i| (id, i)));
        }
    }

    /// The pointer goes down at `at`.
    pub(crate) fn press(&mut self, scene: &mut Scene, at: Pos, mods: Mods) {
        self.gesture = None;
        self.pending = None;
        self.pressed_at = Some(at);
        match self.effective_tool(mods) {
            Tool::Selection => self.press_selection(scene, at, mods),
            Tool::Direct => self.press_direct(scene, at, mods),
            Tool::Rectangle => self.start_create(ShapeKind::Rectangle, at),
            Tool::Ellipse => self.start_create(ShapeKind::Ellipse, at),
            Tool::Pen => self.pen_press(scene, at, mods),
            Tool::AddAnchor => self.add_anchor_press(scene, at),
            Tool::DeleteAnchor => self.delete_anchor_press(scene, at),
            Tool::ConvertAnchor => self.convert_press(scene, at),
            Tool::Hand | Tool::Zoom => {}
        }
    }

    /// The pointer moves with the button down.
    pub(crate) fn drag(&mut self, scene: &mut Scene, to: Pos, mods: Mods) {
        let tolerance = self.tolerance();
        let travelled = self
            .pressed_at
            .is_some_and(|start| dist(start, to) * self.view.zoom >= DRAG_PIXELS);
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        let gesture = match gesture {
            Gesture::Move {
                start,
                mut snapshot,
                mut copied,
                alt,
            } => {
                if travelled {
                    if alt && !copied {
                        let copies: Vec<ItemId> = self
                            .selection
                            .clone()
                            .into_iter()
                            .filter_map(|id| scene.duplicate(id).ok())
                            .collect();
                        if !copies.is_empty() {
                            self.selection = copies;
                            snapshot = snapshot_of(scene, &self.selection);
                        }
                        copied = true;
                    }
                    let target = if mods.shift {
                        constrain_angle(start, to)
                    } else {
                        to
                    };
                    let m = translation(target.x - start.x, target.y - start.y);
                    apply_snapshot(scene, &snapshot, &m);
                }
                Gesture::Move {
                    start,
                    snapshot,
                    copied,
                    alt,
                }
            }
            Gesture::Scale {
                pivot,
                grab,
                handle,
                centre,
                snapshot,
            } => {
                let origin = if mods.alt { centre } else { pivot };
                let ratio = |now: f32, was: f32, around: f32| {
                    let den = was - around;
                    if den.abs() < 1e-3 {
                        1.0
                    } else {
                        (now - around) / den
                    }
                };
                let mut sx = if handle == 4 || handle == 6 {
                    1.0
                } else {
                    ratio(to.x, grab.x, origin.x)
                };
                let mut sy = if handle == 5 || handle == 7 {
                    1.0
                } else {
                    ratio(to.y, grab.y, origin.y)
                };
                if mods.shift && handle < 4 {
                    let s = if sx.abs() >= sy.abs() { sx } else { sy };
                    (sx, sy) = (s, s);
                }
                let m = [
                    sx,
                    0.0,
                    0.0,
                    sy,
                    origin.x * (1.0 - sx),
                    origin.y * (1.0 - sy),
                ];
                apply_snapshot(scene, &snapshot, &m);
                Gesture::Scale {
                    pivot,
                    grab,
                    handle,
                    centre,
                    snapshot,
                }
            }
            Gesture::Rotate {
                centre,
                start_angle,
                snapshot,
            } => {
                let mut angle = (to.y - centre.y).atan2(to.x - centre.x) - start_angle;
                if mods.shift {
                    angle = (angle / FRAC_PI_4).round() * FRAC_PI_4;
                }
                let (sin, cos) = angle.sin_cos();
                let m = [
                    cos,
                    sin,
                    -sin,
                    cos,
                    centre.x - cos * centre.x + sin * centre.y,
                    centre.y - sin * centre.x - cos * centre.y,
                ];
                apply_snapshot(scene, &snapshot, &m);
                Gesture::Rotate {
                    centre,
                    start_angle,
                    snapshot,
                }
            }
            Gesture::Marquee {
                start,
                additive,
                base,
                ..
            } => {
                self.update_marquee(scene, start, to, additive, &base);
                Gesture::Marquee {
                    start,
                    end: to,
                    additive,
                    base,
                }
            }
            Gesture::Anchors {
                start,
                snapshot,
                moved,
            } => {
                if travelled {
                    let target = if mods.shift {
                        constrain_angle(start, to)
                    } else {
                        to
                    };
                    let m = translation(target.x - start.x, target.y - start.y);
                    for (id, original) in &snapshot {
                        if let Some((anchors, _)) = scene.shape_mut(*id) {
                            *anchors = original
                                .iter()
                                .enumerate()
                                .map(|(i, a)| {
                                    if moved.contains(&(*id, i)) {
                                        a.transformed(&m)
                                    } else {
                                        *a
                                    }
                                })
                                .collect();
                        }
                    }
                }
                Gesture::Anchors {
                    start,
                    snapshot,
                    moved,
                }
            }
            Gesture::Handle {
                item,
                index,
                out,
                original,
            } => {
                let anchor = original;
                let mut target = to;
                if mods.shift {
                    target = constrain_angle(anchor.position, to);
                }
                if let Some((anchors, _)) = scene.shape_mut(item)
                    && let Some(slot) = anchors.get_mut(index)
                {
                    *slot = drag_handle(&anchor, out, target, mods.alt);
                }
                Gesture::Handle {
                    item,
                    index,
                    out,
                    original,
                }
            }
            Gesture::Segment {
                item,
                segment,
                t,
                start,
                snapshot,
            } => {
                if travelled {
                    reshape_segment(scene, item, segment, t, start, to, &snapshot);
                }
                Gesture::Segment {
                    item,
                    segment,
                    t,
                    start,
                    snapshot,
                }
            }
            Gesture::Create { kind, start, item } => {
                let item = self.update_create(scene, kind, start, to, item, mods, travelled);
                Gesture::Create { kind, start, item }
            }
            Gesture::Pen { closing } => {
                if travelled {
                    self.pen_drag(scene, to, mods, closing);
                }
                Gesture::Pen { closing }
            }
            Gesture::Convert {
                item,
                index,
                original,
            } => {
                if travelled {
                    convert_drag(scene, item, index, &original, to, mods);
                }
                Gesture::Convert {
                    item,
                    index,
                    original,
                }
            }
        };
        let _ = tolerance;
        self.gesture = Some(gesture);
    }

    /// The pointer goes up.
    pub(crate) fn release(&mut self, scene: &mut Scene, at: Pos, _mods: Mods) {
        let gesture = self.gesture.take();
        let click = self
            .pressed_at
            .take()
            .is_some_and(|start| dist(start, at) * self.view.zoom < DRAG_PIXELS);
        if let Some(Gesture::Create {
            item: Some(item), ..
        }) = gesture
        {
            self.select_only(item);
        }
        match self.pending.take() {
            Some(Pending::OnlyItem(id)) if click => self.select_only(id),
            Some(Pending::DeselectItem(id)) if click => self.selection.retain(|s| *s != id),
            Some(Pending::OnlyAnchor(id, index)) if click => {
                self.anchors.clear();
                self.anchors.insert((id, index));
            }
            Some(Pending::DeselectAnchor(id, index)) if click => {
                self.anchors.remove(&(id, index));
            }
            _ => {}
        }
        if matches!(gesture, Some(Gesture::Pen { closing: true })) {
            // Closing a path ends it.
            self.finish_pen();
        }
        if let Some(Gesture::Convert {
            item,
            index,
            original,
        }) = &gesture
            && click
        {
            retract_handles(scene, *item, *index, original);
        }
    }

    fn press_selection(&mut self, scene: &mut Scene, at: Pos, mods: Mods) {
        let tolerance = self.tolerance();
        if let Some(bounds) = self.selection_bounds(scene) {
            let handles = handle_positions(&bounds);
            if let Some(handle) = handles.iter().position(|h| dist(*h, at) <= tolerance * 1.5) {
                let pivot = handles[match handle {
                    0..=3 => (handle + 2) % 4,
                    other => 4 + (other - 4 + 2) % 4,
                }];
                self.gesture = Some(Gesture::Scale {
                    pivot,
                    grab: handles[handle],
                    handle,
                    centre: bounds_centre(&bounds),
                    snapshot: snapshot_of(scene, &self.selection),
                });
                return;
            }
            let outside = at.x < bounds.min.x
                || at.x > bounds.max.x
                || at.y < bounds.min.y
                || at.y > bounds.max.y;
            if outside
                && handles[..4].iter().any(|c| dist(*c, at) <= tolerance * 5.0)
                && hit_item(scene, self.context, at, tolerance).is_none()
            {
                let centre = bounds_centre(&bounds);
                self.gesture = Some(Gesture::Rotate {
                    centre,
                    start_angle: (at.y - centre.y).atan2(at.x - centre.x),
                    snapshot: snapshot_of(scene, &self.selection),
                });
                return;
            }
        }
        match hit_item(scene, self.context, at, tolerance) {
            Some(id) => {
                let selected = self.selection.contains(&id);
                match (mods.shift, selected) {
                    (true, true) => self.pending = Some(Pending::DeselectItem(id)),
                    (true, false) => {
                        self.selection.push(id);
                        self.anchors.clear();
                    }
                    (false, true) => self.pending = Some(Pending::OnlyItem(id)),
                    (false, false) => self.select_only(id),
                }
                self.gesture = Some(Gesture::Move {
                    start: at,
                    snapshot: snapshot_of(scene, &self.selection),
                    copied: false,
                    alt: mods.alt,
                });
            }
            None => {
                let base = (self.selection.clone(), self.anchors.clone());
                if !mods.shift {
                    self.clear_selection();
                }
                self.gesture = Some(Gesture::Marquee {
                    start: at,
                    end: at,
                    additive: mods.shift,
                    base,
                });
            }
        }
    }

    fn press_direct(&mut self, scene: &mut Scene, at: Pos, mods: Mods) {
        let tolerance = self.tolerance();
        let mut shapes = Vec::new();
        shapes_under(scene, &self.selection, &mut shapes);
        // A handle of a selected anchor.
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
                    original: *anchor,
                });
                return;
            }
        }
        if let Some((id, index)) = hit_anchor(scene, &shapes, at, tolerance) {
            let selected = self.anchors.contains(&(id, index));
            match (mods.shift, selected) {
                (true, true) => self.pending = Some(Pending::DeselectAnchor(id, index)),
                (true, false) => {
                    self.anchors.insert((id, index));
                }
                (false, true) => self.pending = Some(Pending::OnlyAnchor(id, index)),
                (false, false) => {
                    self.anchors.clear();
                    self.anchors.insert((id, index));
                }
            }
            self.begin_anchor_drag(scene, at);
            return;
        }
        // A segment of a selected shape: reshape it.
        for id in shapes.iter().rev() {
            if let Some((segment, t)) = hit_segment(scene, *id, at, tolerance) {
                self.selection = vec![*id];
                if !mods.shift {
                    self.anchors.clear();
                }
                self.gesture = Some(Gesture::Segment {
                    item: *id,
                    segment,
                    t,
                    start: at,
                    snapshot: snapshot_of(scene, &[*id]),
                });
                return;
            }
        }
        if let Some(id) = hit_shape(scene, at, tolerance) {
            if mods.shift {
                if !self.selection.contains(&id) {
                    self.selection.push(id);
                }
            } else {
                self.select_only(id);
            }
            self.select_all_anchors_of(scene, id);
            self.begin_anchor_drag(scene, at);
            return;
        }
        let base = (self.selection.clone(), self.anchors.clone());
        if !mods.shift {
            self.clear_selection();
        }
        self.gesture = Some(Gesture::Marquee {
            start: at,
            end: at,
            additive: mods.shift,
            base,
        });
    }

    fn begin_anchor_drag(&mut self, scene: &Scene, at: Pos) {
        let owners: Vec<ItemId> = self
            .anchors
            .iter()
            .map(|(id, _)| *id)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        self.gesture = Some(Gesture::Anchors {
            start: at,
            snapshot: snapshot_of(scene, &owners),
            moved: self.anchors.clone(),
        });
    }

    fn update_marquee(
        &mut self,
        scene: &Scene,
        a: Pos,
        b: Pos,
        additive: bool,
        base: &(Vec<ItemId>, BTreeSet<(ItemId, usize)>),
    ) {
        let rect = Bounds {
            min: Pos::new(a.x.min(b.x), a.y.min(b.y)),
            max: Pos::new(a.x.max(b.x), a.y.max(b.y)),
        };
        let (mut selection, mut anchors) = if additive {
            base.clone()
        } else {
            (Vec::new(), BTreeSet::new())
        };
        if self.tool == Tool::Direct || self.effective_tool(Mods::default()) == Tool::Direct {
            // Anchors inside the rectangle, in any visible shape.
            let mut all = Vec::new();
            let top: Vec<ItemId> = scene.items().iter().map(|i| i.id).collect();
            shapes_under(scene, &top, &mut all);
            for id in all {
                if let Some(item) = scene.find(id)
                    && item.visible
                    && let ItemKind::Shape {
                        anchors: points, ..
                    } = &item.kind
                {
                    for (index, anchor) in points.iter().enumerate() {
                        let p = anchor.position;
                        if p.x >= rect.min.x
                            && p.x <= rect.max.x
                            && p.y >= rect.min.y
                            && p.y <= rect.max.y
                        {
                            anchors.insert((id, index));
                            if !selection.contains(&id) {
                                selection.push(id);
                            }
                        }
                    }
                }
            }
        } else {
            let list: Vec<ItemId> = match self.context {
                None => scene.items().iter().map(|i| i.id).collect(),
                Some(id) => scene
                    .find(id)
                    .map(|g| g.children().iter().map(|c| c.id).collect())
                    .unwrap_or_default(),
            };
            for id in list {
                if let Some(item) = scene.find(id)
                    && item.visible
                    && !item.locked
                    && let Ok(bounds) = scene.bounds_of(id)
                    && intersects(&bounds, &rect)
                    && !selection.contains(&id)
                {
                    selection.push(id);
                }
            }
        }
        self.selection = selection;
        self.anchors = anchors;
    }

    fn start_create(&mut self, kind: ShapeKind, at: Pos) {
        self.clear_selection();
        self.gesture = Some(Gesture::Create {
            kind,
            start: at,
            item: None,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn update_create(
        &mut self,
        scene: &mut Scene,
        kind: ShapeKind,
        start: Pos,
        to: Pos,
        item: Option<ItemId>,
        mods: Mods,
        travelled: bool,
    ) -> Option<ItemId> {
        if !travelled && item.is_none() {
            return None;
        }
        let (mut a, mut b) = (start, to);
        if mods.shift {
            let size = (to.x - start.x).abs().max((to.y - start.y).abs());
            b = Pos::new(
                start.x + size.copysign(to.x - start.x),
                start.y + size.copysign(to.y - start.y),
            );
        }
        if mods.alt {
            // From the centre: the start is the middle.
            a = Pos::new(2.0 * start.x - b.x, 2.0 * start.y - b.y);
        }
        let anchors = match kind {
            ShapeKind::Rectangle => rectangle(a, b),
            ShapeKind::Ellipse => ellipse(a, b),
        };
        match item {
            Some(id) => {
                if let Some((slot, _)) = scene.shape_mut(id) {
                    *slot = anchors;
                }
                Some(id)
            }
            None => {
                let name = match kind {
                    ShapeKind::Rectangle => "Rectangle",
                    ShapeKind::Ellipse => "Ellipse",
                };
                let id = scene.add_shape(self.context, name, anchors, true).ok()?;
                if let Some(created) = scene.find_mut(id) {
                    created.appearance = self.style.appearance(true);
                }
                Some(id)
            }
        }
    }

    /// A key that is not a tool key.
    pub(crate) fn key(&mut self, scene: &mut Scene, key: EditKey, mods: Mods) -> bool {
        match key {
            EditKey::Left | EditKey::Right | EditKey::Up | EditKey::Down => {
                let step = if mods.shift { 10.0 } else { 1.0 };
                let (dx, dy) = match key {
                    EditKey::Left => (-step, 0.0),
                    EditKey::Right => (step, 0.0),
                    EditKey::Up => (0.0, -step),
                    _ => (0.0, step),
                };
                self.nudge(scene, dx, dy)
            }
            EditKey::Delete => self.delete_selection(scene),
            EditKey::SelectAll => {
                let list: Vec<ItemId> = match self.context {
                    None => scene.items().iter().map(|i| i.id).collect(),
                    Some(id) => scene
                        .find(id)
                        .map(|g| g.children().iter().map(|c| c.id).collect())
                        .unwrap_or_default(),
                };
                self.selection = list
                    .into_iter()
                    .filter(|id| scene.find(*id).is_some_and(|i| i.visible && !i.locked))
                    .collect();
                self.anchors.clear();
                true
            }
            EditKey::Enter => self.finish_path(scene),
            EditKey::Escape => self.finish_path(scene) || self.exit_group(scene),
        }
    }

    fn nudge(&mut self, scene: &mut Scene, dx: f32, dy: f32) -> bool {
        if self.effective_tool(Mods::default()) == Tool::Direct && !self.anchors.is_empty() {
            let owners: Vec<ItemId> = self.anchors.iter().map(|(id, _)| *id).collect();
            for id in owners.into_iter().collect::<BTreeSet<_>>() {
                if let Some((points, _)) = scene.shape_mut(id) {
                    for (index, anchor) in points.iter_mut().enumerate() {
                        if self.anchors.contains(&(id, index)) {
                            *anchor = anchor.translated(dx, dy);
                        }
                    }
                }
            }
            return true;
        }
        if self.selection.is_empty() {
            return false;
        }
        scene.transform(&self.selection, &translation(dx, dy)) > 0
    }

    fn delete_selection(&mut self, scene: &mut Scene) -> bool {
        if self.effective_tool(Mods::default()) == Tool::Direct && !self.anchors.is_empty() {
            let owners: BTreeSet<ItemId> = self.anchors.iter().map(|(id, _)| *id).collect();
            for id in owners {
                let Some((points, closed)) = scene.shape_mut(id) else {
                    continue;
                };
                let chosen: Vec<usize> = self
                    .anchors
                    .iter()
                    .filter(|(owner, _)| *owner == id)
                    .map(|(_, i)| *i)
                    .collect();
                if chosen.len() == points.len() {
                    let _ = scene.remove(id);
                    continue;
                }
                let closed = *closed;
                for index in chosen.into_iter().rev() {
                    if !remove_anchor(points, closed, index) {
                        break;
                    }
                }
            }
            self.anchors.clear();
            self.prune(scene);
            return true;
        }
        let selected = std::mem::take(&mut self.selection);
        let mut removed = false;
        for id in selected {
            removed |= scene.remove(id).is_ok();
        }
        self.anchors.clear();
        removed
    }
}

/// `anchor` with one handle dragged to `to`. On a smooth point the other
/// handle keeps its length and takes the opposite direction; `alt` breaks
/// that link and makes the point a corner.
pub(crate) fn drag_handle(anchor: &Anchor, out: bool, to: Pos, alt: bool) -> Anchor {
    let mut result = *anchor;
    let (moved, other) = if out {
        (&mut result.handle_out, anchor.handle_in)
    } else {
        (&mut result.handle_in, anchor.handle_out)
    };
    *moved = to;
    if alt {
        result.smooth = false;
        return result;
    }
    if anchor.smooth {
        let (dx, dy) = (to.x - anchor.position.x, to.y - anchor.position.y);
        let length = dx.hypot(dy);
        let mut keep = dist(other, anchor.position);
        if keep <= 1e-3 {
            keep = length;
        }
        if length > 1e-3 {
            let mirrored = Pos::new(
                anchor.position.x - dx / length * keep,
                anchor.position.y - dy / length * keep,
            );
            if out {
                result.handle_in = mirrored;
            } else {
                result.handle_out = mirrored;
            }
        }
    }
    result
}

fn reshape_segment(
    scene: &mut Scene,
    item: ItemId,
    segment: usize,
    t: f32,
    start: Pos,
    to: Pos,
    snapshot: &Snapshot,
) {
    let Some((_, original)) = snapshot.first() else {
        return;
    };
    let count = original.len();
    let from = segment.min(count.saturating_sub(1));
    let next = (from + 1) % count;
    let (dx, dy) = (to.x - start.x, to.y - start.y);
    let mut points = original.clone();
    let a = original[from];
    let b = original[next];
    let straight = dist(a.handle_out, a.position) < 1e-3 && dist(b.handle_in, b.position) < 1e-3;
    if straight {
        points[from] = a.translated(dx, dy);
        points[next] = b.translated(dx, dy);
    } else {
        let t = t.clamp(0.1, 0.9);
        let k = 1.0 / (3.0 * t * (1.0 - t));
        points[from].handle_out = Pos::new(a.handle_out.x + dx * k, a.handle_out.y + dy * k);
        points[from].smooth = false;
        points[next].handle_in = Pos::new(b.handle_in.x + dx * k, b.handle_in.y + dy * k);
        points[next].smooth = false;
    }
    if let Some((slot, _)) = scene.shape_mut(item) {
        *slot = points;
    }
}
