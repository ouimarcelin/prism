//! Vector scenes: shapes drawn with Bézier paths, grouped, painted with
//! animated sources and recalled one scene at a time.
//!
//! Everything here lives beside the clip grid of [`crate::Composition`] and
//! shares none of its types.

mod appearance;
mod edit;
mod geometry;
mod item;
mod scene;

pub use appearance::{Appearance, Cap, Gradient, Join, Paint, Stack, State, StrokeStyle};
pub use edit::{
    Affine, contains, distance_to_path, ellipse, flatten, nearest_on_path, point_at, rectangle,
    remove_anchor, split_segment,
};
pub use geometry::{Anchor, Bounds, Pos, bounds, segments};
pub use item::{Item, ItemId, ItemKind};
pub use scene::{LayerSettings, Placement, Scene};

/// What can go wrong when building or loading a vector scene.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum VectorError {
    /// A shape needs at least two anchors.
    #[error("a shape needs at least two anchors")]
    TooFewAnchors,
    /// A coordinate is not a finite number.
    #[error("a coordinate is not a finite number")]
    NotFinite,
    /// A state index is past the last state.
    #[error("state {index} does not exist: there are {len}")]
    StateOutOfRange {
        /// Index asked for.
        index: usize,
        /// Number of states.
        len: usize,
    },
    /// No item has this identifier in the scene.
    #[error("no item {0:?} in the scene")]
    UnknownItem(ItemId),
    /// The item is a shape, not a group.
    #[error("item {0:?} is not a group")]
    NotAGroup(ItemId),
    /// Items to group must have the same parent.
    #[error("the items do not share one parent")]
    NotSiblings,
    /// An item cannot be moved into itself or one of its members.
    #[error("item {0:?} cannot go inside itself")]
    IntoItself(ItemId),
    /// There is nothing selected.
    #[error("no item given")]
    EmptySelection,
    /// Two items of a scene have the same identifier.
    #[error("two items share the identifier {0:?}")]
    DuplicateId(ItemId),
    /// The output size is zero or too large.
    #[error("the scene's resolution is not valid")]
    BadResolution,
    /// The frame rate is zero.
    #[error("the scene's frame rate is not valid")]
    BadFrameRate,
    /// An appearance needs at least one state.
    #[error("an appearance needs at least one state")]
    NoState,
}
