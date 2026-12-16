//! The vector editor: work plane, tools and gestures.
//!
//! Gestures are plain functions of scene positions, so they are tested
//! without a window; `canvas` turns pointer and keys into those calls.

pub(crate) mod editor;
pub(crate) mod hit;
mod layers;
mod paint;
mod panel;
#[cfg(test)]
mod tests;
pub(crate) mod tool;
pub(crate) mod view;
pub(crate) mod workspace;
