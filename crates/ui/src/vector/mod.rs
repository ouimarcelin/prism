//! The vector editor: work plane, tools and gestures.
//!
//! Gestures are plain functions of scene positions, so they are tested
//! without a window; `canvas` turns pointer and keys into those calls.

mod appearance;
mod blend_picker;
pub(crate) mod editor;
mod effects;
mod generator_picker;
pub(crate) mod hit;
pub(crate) mod icons;
pub(crate) mod import;
mod layers;
mod macros;
mod paint;
mod paint_block;
mod panel;
mod random;
mod scenes;
pub(crate) mod section;
mod states;
pub(crate) mod svg;
#[cfg(test)]
mod tests;
pub(crate) mod tool;
pub(crate) mod view;
pub(crate) mod workspace;
