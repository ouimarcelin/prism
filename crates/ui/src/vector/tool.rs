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
    #[cfg(test)]
    pub(crate) const ALL: [Self; 7] = [
        Self::Selection,
        Self::Direct,
        Self::Pen,
        Self::Rectangle,
        Self::Ellipse,
        Self::Hand,
        Self::Zoom,
    ];

    /// The tool a key picks, `shift` being held or not.
    pub(crate) fn from_key(key: Key, _shift: bool) -> Option<Self> {
        match key {
            Key::V => Some(Self::Selection),
            Key::A => Some(Self::Direct),
            Key::P => Some(Self::Pen),
            Key::M => Some(Self::Rectangle),
            Key::L => Some(Self::Ellipse),
            Key::H => Some(Self::Hand),
            Key::Z => Some(Self::Zoom),
            _ => None,
        }
    }

    /// What the tool does, in one line, under its name in the tooltip.
    pub(crate) fn hint(self) -> &'static str {
        match self {
            Self::Selection => "Déplacer, redimensionner, pivoter",
            Self::Direct => "Déplacer points, segments et poignées",
            Self::Pen => {
                "Tracer point par point. Sur un tracé sélectionné : clic sur un segment pour ajouter un point, sur un point pour le supprimer. Alt : convertir"
            }
            Self::Rectangle => "Glisser pour dessiner · Maj : carré",
            Self::Ellipse => "Glisser pour dessiner · Maj : cercle",
            Self::Hand => "Déplacer la vue",
            Self::Zoom => "Clic : agrandir · Alt : réduire",
        }
    }

    /// Name shown in the tooltip.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Selection => "Sélection (V)",
            Self::Direct => "Sélection directe (A)",
            Self::Pen => "Plume (P)",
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
    fn the_path_edit_keys_of_the_old_tools_pick_nothing_now() {
        assert_eq!(Tool::from_key(Key::Plus, false), None);
        assert_eq!(Tool::from_key(Key::Minus, false), None);
        assert_eq!(Tool::from_key(Key::C, true), None);
    }

    #[test]
    fn plain_c_and_other_keys_pick_nothing() {
        assert_eq!(Tool::from_key(Key::C, false), None);
        assert_eq!(Tool::from_key(Key::Q, false), None);
    }

    #[test]
    fn every_tool_has_a_name() {
        for tool in Tool::ALL {
            assert!(!tool.name().is_empty());
            assert!(!tool.hint().is_empty());
        }
    }
}
