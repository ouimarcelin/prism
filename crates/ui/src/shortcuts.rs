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

/// Shortcuts listed in the help window: key, then action. Any key without
/// modifier can also be learned (Contrôle > Apprentissage MIDI), and then
/// does what it was learned for instead.
pub const SHORTCUT_HELP: [(&str, &str); 24] = [
    (
        "1 à 9",
        "Rappeler la scène de ce numéro (aussi dans la sortie)",
    ),
    ("V", "Sélection"),
    ("A", "Sélection directe : points d'ancrage et poignées"),
    ("P", "Plume ; Alt+clic sur un point : le convertir"),
    ("+ / −", "Ajouter / supprimer un point d'ancrage"),
    ("Maj + C", "Convertir un point d'ancrage"),
    ("M / L", "Rectangle / ellipse"),
    (
        "H / Z",
        "Main / zoom ; Cmd + 0 : tout voir, Cmd + 1 : 100 %",
    ),
    ("Cmd + G", "Grouper ; Maj + Cmd + G : dissocier"),
    (
        "Cmd + ] / [",
        "Avancer / reculer ; avec Maj : devant / derrière",
    ),
    (
        "Cmd + 2 / 3",
        "Verrouiller / masquer ; avec Alt : tout déverrouiller / afficher",
    ),
    (
        "Cmd + C, X, F, B",
        "Copier, couper, coller devant, coller derrière",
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
    ("Échap", "Fermer la sortie plein écran (fenêtre de sortie)"),
    ("Cmd + N", "Nouveau projet"),
    ("Cmd + O", "Ouvrir un projet"),
    ("Cmd + S", "Enregistrer"),
    ("Cmd + Maj + S", "Enregistrer sous"),
    ("Cmd + Q", "Quitter"),
    ("Cmd + Z", "Annuler la dernière modification"),
    ("Cmd + Maj + Z", "Rétablir"),
    (
        "Contrôle",
        "Apprentissage MIDI : cliquer une commande (réglage, scène…), appuyer",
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
}
