//! How a shape is combined with what is drawn below it.

use serde::{Deserialize, Serialize};

/// How a shape is combined with the result of the what is below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    /// Drawn over what is below, weighted by opacity and alpha.
    #[default]
    Normal,
    /// Colors added together: bright areas build up.
    Add,
    /// Colors multiplied: the result is darker.
    Multiply,
    /// Inverted colors multiplied, then inverted: the result is lighter.
    Screen,
    /// The lighter of the two colors, channel by channel.
    Lighten,
    /// The darker of the two colors, channel by channel.
    Darken,
    /// Absolute difference: identical colors give black.
    Difference,
    /// Shape subtracted from the what is below, floored at black.
    Subtract,
    /// Multiply in the darks of the what is below, screen in their lights:
    /// raises contrast.
    Overlay,
    /// Like difference, with lower contrast.
    Exclusion,
}

impl BlendMode {
    /// Every blend mode, in display order.
    pub const ALL: [Self; 10] = [
        Self::Normal,
        Self::Add,
        Self::Multiply,
        Self::Screen,
        Self::Lighten,
        Self::Darken,
        Self::Difference,
        Self::Subtract,
        Self::Overlay,
        Self::Exclusion,
    ];
}
