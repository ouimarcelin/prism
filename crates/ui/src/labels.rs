//! Names shown in the interface for model values.

use prism_core::BlendMode;

pub(crate) fn blend(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "Normal",
        BlendMode::Add => "Addition",
        BlendMode::Multiply => "Produit",
        BlendMode::Screen => "Écran",
        BlendMode::Lighten => "Éclaircir",
        BlendMode::Darken => "Assombrir",
        BlendMode::Difference => "Différence",
        BlendMode::Subtract => "Soustraction",
        BlendMode::Overlay => "Incrustation",
        BlendMode::Exclusion => "Exclusion",
    }
}

/// What a mapping drives, as written in the interface.
pub(crate) fn target(
    _composition: &prism_core::Composition,
    target: &prism_core::ControlTarget,
) -> String {
    use prism_core::{ControlTarget, EffectOwner};
    let owner_name = |owner: &EffectOwner| match owner {
        EffectOwner::Composition => "de la composition",
    };
    match target {
        ControlTarget::Scene { index } => format!("Scène {}", index + 1),
        ControlTarget::EffectParam {
            owner,
            index,
            param,
        } => {
            format!("Effet {} {} : {param}", index + 1, owner_name(owner))
        }
        ControlTarget::EffectBypass { owner, index } => {
            format!("Activer l'effet {} {}", index + 1, owner_name(owner))
        }
        ControlTarget::Tap => "Tap tempo".to_owned(),
        ControlTarget::Resync => "Resync".to_owned(),
    }
}
