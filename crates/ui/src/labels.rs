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
    composition: &prism_core::Composition,
    target: &prism_core::ControlTarget,
) -> String {
    use prism_core::{ControlTarget, EffectOwner};
    let layer_name = |id| {
        composition.layer(id).map_or_else(
            || "couche retirée".to_owned(),
            |layer| format!("« {} »", layer.name),
        )
    };
    let clip_name = |slot: prism_core::Slot| {
        composition.clip(slot).map_or_else(
            || "case vide".to_owned(),
            |clip| format!("« {} »", clip.name),
        )
    };
    let group_name = |id| {
        composition.group(id).map_or_else(
            || "groupe retiré".to_owned(),
            |group| format!("« {} »", group.name),
        )
    };
    let owner_name = |owner: &EffectOwner| match owner {
        EffectOwner::Composition => "de la composition".to_owned(),
        EffectOwner::Group { group } => format!("du groupe {}", group_name(*group)),
        EffectOwner::Layer { layer } => format!("de la couche {}", layer_name(*layer)),
        EffectOwner::Clip { slot } => format!("du clip {}", clip_name(*slot)),
        EffectOwner::Generator { slot } => format!("du générateur {}", clip_name(*slot)),
    };
    match target {
        ControlTarget::Clip { slot } => format!("Lancer le clip {}", clip_name(*slot)),
        ControlTarget::Column { column } => {
            let name = composition
                .columns()
                .iter()
                .find(|entry| entry.id() == *column)
                .map_or_else(
                    || "retirée".to_owned(),
                    |entry| format!("« {} »", entry.name),
                );
            format!("Lancer la colonne {name}")
        }
        ControlTarget::LayerOpacity { layer } => format!("Opacité de {}", layer_name(*layer)),
        ControlTarget::LayerBypass { layer } => format!("Bypass de {}", layer_name(*layer)),
        ControlTarget::LayerSolo { layer } => format!("Solo de {}", layer_name(*layer)),
        ControlTarget::LayerStop { layer } => format!("Arrêter {}", layer_name(*layer)),
        ControlTarget::Crossfader => "Crossfader".to_owned(),
        ControlTarget::Scene { index } => format!("Scène {}", index + 1),
        ControlTarget::Dashboard { slot, slider } => {
            format!("Macro {} du clip {}", slider + 1, clip_name(*slot))
        }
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
        ControlTarget::StopAll => "Tout arrêter".to_owned(),
    }
}
