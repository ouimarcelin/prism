# Remplissage et Tracé

## Prompt

Capture d'un autre logiciel : « utilise cette disposition pour les paramètres des calques de Prism ».

## Plan

1. Blocs avec en-tête, ligne pastille, œil, retrait. 2. Icônes (œil barré, ronds, curseurs, épaisseur). 3. Tracé : épaisseur, tirets, bouts et coins dépliables. 4. Test, capture, ADR 0071.

## Résultat

ADR 0071. `paint_block.rs`, `paint_details` séparé de l'ancien éditeur. Test d'intégration `tests/appearance.rs` (œil, retour, retrait) et test du code hexadécimal. fmt, clippy, tests OK ; capture vérifiée.

## Problèmes

- Je n'ai pas consulté le site du logiciel : la capture suffisait pour la disposition ; le sens des boutons non reproduits (styles, côtés) est dans l'ADR.
- Le thème clair n'a pas été vu (le banc de test force le sombre).
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
