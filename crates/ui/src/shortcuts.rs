//! Keyboard shortcuts, shared by the control window and the output window.

/// An action bound to a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    /// Shows the scene at this place of the scene bar, numbered from 0.
    RecallScene(usize),
    /// Opens or closes the full-screen output.
    ToggleOutput,
    /// Closes the full-screen output.
    CloseOutput,
    /// Quits, after asking about unsaved changes.
    Quit,
    /// One tap of the tap tempo.
    TapTempo,
    /// Starts a bar now.
    Resync,
}

impl Shortcut {
    /// Shortcut of a key that types `text`, without modifiers.
    pub fn from_text(text: &str) -> Option<Self> {
        match text {
            "f" | "F" => Some(Self::ToggleOutput),
            "t" | "T" => Some(Self::TapTempo),
            "r" | "R" => Some(Self::Resync),
            digit => digit
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=9).contains(n))
                .map(|n| Self::RecallScene(n - 1)),
        }
    }
}

/// A group of shortcuts in the help window: its title, then key and action.
pub type ShortcutGroup = (&'static str, &'static [(&'static str, &'static str)]);

/// Shortcuts listed in the help window, by theme. Any key without modifier
/// can also be learned (Contrôle > Apprentissage MIDI), and then does what
/// it was learned for instead.
pub const SHORTCUT_GROUPS: &[ShortcutGroup] = &[
    (
        "Outils",
        &[
            ("V", "Sélection"),
            ("A", "Sélection directe : points d'ancrage et poignées"),
            (
                "P",
                "Plume : tracer, ajouter ou supprimer un point (Alt + clic : convertir)",
            ),
            ("M / L", "Rectangle / ellipse"),
            ("H / Z", "Main / zoom"),
        ],
    ),
    (
        "Édition",
        &[
            ("Cmd + Z", "Annuler"),
            ("Cmd + Maj + Z", "Rétablir"),
            (
                "Cmd + C / X",
                "Copier / couper (aussi vers les autres logiciels, en SVG)",
            ),
            (
                "Cmd + V",
                "Coller : éléments copiés ou dessin SVG, au milieu de la scène",
            ),
            ("Cmd + F / B", "Coller devant / derrière"),
            ("Cmd + A", "Tout sélectionner"),
            ("Suppr", "Supprimer la sélection"),
        ],
    ),
    (
        "Objet",
        &[
            ("Cmd + G", "Grouper ; avec Maj : dissocier"),
            (
                "Cmd + ] / [",
                "Avancer / reculer ; avec Maj : devant / derrière",
            ),
            (
                "Cmd + 2 / 3",
                "Verrouiller / masquer ; avec Alt : tout déverrouiller / afficher",
            ),
        ],
    ),
    (
        "Affichage",
        &[
            ("Cmd + 0", "Tout voir"),
            ("Cmd + 1", "Taille réelle (100 %)"),
            ("Cmd + + / −", "Zoom avant / arrière"),
        ],
    ),
    (
        "Scènes et sortie",
        &[
            (
                "1 à 9",
                "Rappeler la scène de ce numéro (aussi dans la sortie)",
            ),
            ("T", "Tap tempo : frapper en rythme (fenêtre de sortie)"),
            (
                "R",
                "Resync : la mesure commence maintenant (fenêtre de sortie)",
            ),
            (
                "F",
                "Ouvrir ou fermer la sortie plein écran (fenêtre de sortie)",
            ),
            ("Échap", "Fermer la sortie plein écran"),
        ],
    ),
    (
        "Projet",
        &[
            ("Cmd + N", "Nouveau"),
            ("Cmd + O", "Ouvrir"),
            ("Cmd + S", "Enregistrer"),
            ("Cmd + Maj + S", "Enregistrer sous"),
            ("Cmd + Q", "Quitter"),
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_to_shortcuts() {
        assert_eq!(Shortcut::from_text("1"), Some(Shortcut::RecallScene(0)));
        assert_eq!(Shortcut::from_text("9"), Some(Shortcut::RecallScene(8)));
        assert_eq!(Shortcut::from_text("0"), None);
        assert_eq!(Shortcut::from_text("f"), Some(Shortcut::ToggleOutput));
        assert_eq!(Shortcut::from_text(" "), None);
        assert_eq!(Shortcut::from_text("t"), Some(Shortcut::TapTempo));
        assert_eq!(Shortcut::from_text("R"), Some(Shortcut::Resync));
        assert_eq!(Shortcut::from_text("x"), None);
    }

    #[test]
    fn the_help_lists_every_shortcut_once_and_none_that_is_gone() {
        let mut keys = Vec::new();
        for (title, rows) in SHORTCUT_GROUPS {
            assert!(!title.is_empty() && !rows.is_empty());
            keys.extend(rows.iter().map(|(key, _)| *key));
        }
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len(), "no key listed twice");
        // The point tools were folded into the pen (ADR 0064).
        assert!(!keys.contains(&"+ / −") && !keys.contains(&"Maj + C"));
    }
}
