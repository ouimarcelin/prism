//! The path tools: pen, add, delete and convert anchor.

use prism_core::vector::{Pos, Scene};

use super::editor::{Editor, Mods};

impl Editor {
    pub(super) fn press_path_tool(&mut self, _scene: &mut Scene, _at: Pos, _mods: Mods) {}

    pub(super) fn drag_path_tool(&mut self, _scene: &mut Scene, _to: Pos, _mods: Mods) {}

    pub(super) fn release_path_tool(
        &mut self,
        _scene: &mut Scene,
        _at: Pos,
        _mods: Mods,
        _click: bool,
    ) {
    }

    /// Ends the path being drawn. Returns whether anything changed.
    pub(super) fn finish_path(&mut self, _scene: &mut Scene) -> bool {
        false
    }
}
