# Barre du bas (scènes, macros, transport)

## Prompt

« Barre du bas » : poursuivre la refonte de l'interface après le panneau de droite et la barre d'outils.

## Plan

1. Lire `vector/scenes.rs`, `vector/macros.rs`, `panel.rs` (transport). 2. Pastilles de scènes avec renommage en place. 3. Indicateur d'usage des macros. 4. Transport sur une ligne, santé du moteur. 5. Capture, tests, ADR 0065, CHANGELOG.

## Résultat

ADR 0065. Tests ajoutés : `macro_usage`, `health`. fmt, clippy `-D warnings`, tests et clean-room OK ; capture du bas vérifiée (`egui_kittest`). Le bas gagne une ligne (transport) et le champ de nom.

## Problèmes

- Le renommage en place n'a pas de test d'interface : seule la capture sans édition a été vue.
- Indicateur d'usage des macros : vérifié par calcul, pas à l'œil (la scène montrée dans la capture n'en utilisait pas).
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
