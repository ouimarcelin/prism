//! Items of a scene: shapes and the groups holding them.

use serde::{Deserialize, Serialize};

use super::{Anchor, Appearance};
use crate::{BlendMode, Effect, Unit};

/// Stable identifier of an item within its scene. Never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ItemId(pub(crate) u32);

/// The identity transform: `[a, b, c, d, e, f]` maps `(x, y)` to
/// `(a·x + c·y + e, b·x + d·y + f)`.
pub const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// What an item is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemKind {
    /// A Bézier path.
    Shape {
        /// Anchor points, in drawing order.
        anchors: Vec<Anchor>,
        /// Whether the last anchor joins the first.
        closed: bool,
    },
    /// Items drawn together, from back to front.
    Group {
        /// Members, from back to front.
        children: Vec<Item>,
        /// When set, the group's last member also cuts what shows of the
        /// others (clipping mask).
        #[serde(default)]
        clip: bool,
    },
}

/// A shape or a group, with the settings shared by both.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// Identifier, unique in the scene.
    pub id: ItemId,
    /// Name shown in the layers panel.
    pub name: String,
    /// When unset, the item is not drawn.
    #[serde(default = "enabled")]
    pub visible: bool,
    /// When set, the item cannot be selected or edited.
    #[serde(default)]
    pub locked: bool,
    /// Opacity of the item.
    #[serde(default = "full")]
    pub opacity: Unit,
    /// How the item is combined with what is behind it.
    #[serde(default)]
    pub blend_mode: BlendMode,
    /// Placement of the item in its parent; see [`IDENTITY`].
    #[serde(default = "identity")]
    pub transform: [f32; 6],
    /// Fill, outline and states.
    pub appearance: Appearance,
    /// Effects applied to the item, first to last.
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// Shape or group.
    pub kind: ItemKind,
}

fn enabled() -> bool {
    true
}

fn full() -> Unit {
    Unit::ONE
}

fn identity() -> [f32; 6] {
    IDENTITY
}

impl Item {
    pub(crate) fn new(id: ItemId, name: String, kind: ItemKind) -> Self {
        Self {
            id,
            name,
            visible: true,
            locked: false,
            opacity: Unit::ONE,
            blend_mode: BlendMode::default(),
            transform: IDENTITY,
            appearance: Appearance::new(None, None),
            effects: Vec::new(),
            kind,
        }
    }

    /// Members of the item when it is a group.
    pub fn children(&self) -> &[Item] {
        match &self.kind {
            ItemKind::Group { children, .. } => children,
            ItemKind::Shape { .. } => &[],
        }
    }
}
