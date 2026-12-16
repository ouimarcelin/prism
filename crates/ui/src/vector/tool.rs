//! The tools of the toolbox and the keys that pick them.

use egui::Key;

/// A tool of the toolbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    /// Moves, resizes and rotates whole objects.
    Selection,
    /// Moves anchor points, segments and handles.
    Direct,
    /// Draws paths point by point.
    Pen,
    /// Adds an anchor point on a segment.
    AddAnchor,
    /// Removes an anchor point.
    DeleteAnchor,
    /// Turns a corner point into a smooth one and back.
    ConvertAnchor,
    /// Draws rectangles.
    Rectangle,
    /// Draws ellipses.
    Ellipse,
    /// Pans the view.
    Hand,
    /// Zooms the view.
    Zoom,
}

impl Tool {
    /// Every tool, in the order of the toolbox.
    pub(crate) const ALL: [Self; 10] = [
        Self::Selection,
        Self::Direct,
        Self::Pen,
        Self::AddAnchor,
        Self::DeleteAnchor,
        Self::ConvertAnchor,
        Self::Rectangle,
        Self::Ellipse,
        Self::Hand,
        Self::Zoom,
    ];

    /// The tool a key picks, `shift` being held or not.
    pub(crate) fn from_key(key: Key, shift: bool) -> Option<Self> {
        match key {
            Key::V => Some(Self::Selection),
            Key::A => Some(Self::Direct),
            Key::P => Some(Self::Pen),
            Key::M => Some(Self::Rectangle),
            Key::L => Some(Self::Ellipse),
            Key::H => Some(Self::Hand),
            Key::Z => Some(Self::Zoom),
            Key::Plus | Key::Equals => Some(Self::AddAnchor),
            Key::Minus => Some(Self::DeleteAnchor),
            Key::C if shift => Some(Self::ConvertAnchor),
            _ => None,
        }
    }

    /// Short label of the toolbox button.
    pub(crate) fn glyph(self) -> &'static str {
        match self {
            Self::Selection => "V",
            Self::Direct => "A",
            Self::Pen => "P",
            Self::AddAnchor => "+",
            Self::DeleteAnchor => "−",
            Self::ConvertAnchor => "⇧C",
            Self::Rectangle => "M",
            Self::Ellipse => "L",
            Self::Hand => "H",
            Self::Zoom => "Z",
        }
    }

    /// Name shown in the tooltip.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Selection => "Sélection (V)",
            Self::Direct => "Sélection directe (A)",
            Self::Pen => "Plume (P)",
            Self::AddAnchor => "Ajout de point d'ancrage (+)",
            Self::DeleteAnchor => "Suppression de point d'ancrage (−)",
            Self::ConvertAnchor => "Conversion de point (Maj+C)",
            Self::Rectangle => "Rectangle (M)",
            Self::Ellipse => "Ellipse (L)",
            Self::Hand => "Main (H, ou Espace)",
            Self::Zoom => "Zoom (Z)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_pick_the_tools_of_the_table() {
        let table = [
            (Key::V, false, Tool::Selection),
            (Key::A, false, Tool::Direct),
            (Key::P, false, Tool::Pen),
            (Key::M, false, Tool::Rectangle),
            (Key::L, false, Tool::Ellipse),
            (Key::H, false, Tool::Hand),
            (Key::Z, false, Tool::Zoom),
            (Key::Plus, false, Tool::AddAnchor),
            (Key::Minus, false, Tool::DeleteAnchor),
            (Key::C, true, Tool::ConvertAnchor),
        ];
        for (key, shift, tool) in table {
            assert_eq!(Tool::from_key(key, shift), Some(tool), "{key:?}");
        }
    }

    #[test]
    fn v_is_selection_and_a_is_direct_selection_as_in_the_reference_tool() {
        assert_eq!(Tool::from_key(Key::V, false), Some(Tool::Selection));
        assert_eq!(Tool::from_key(Key::A, false), Some(Tool::Direct));
    }

    #[test]
    fn plain_c_and_other_keys_pick_nothing() {
        assert_eq!(Tool::from_key(Key::C, false), None);
        assert_eq!(Tool::from_key(Key::Q, false), None);
    }

    #[test]
    fn every_tool_has_a_glyph_and_a_name() {
        for tool in Tool::ALL {
            assert!(!tool.glyph().is_empty() && !tool.name().is_empty());
        }
    }
}
