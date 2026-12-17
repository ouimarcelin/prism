# 0068 – Réglages de la scène

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

La fenêtre donnait un nom, deux champs de résolution avec un menu « Préréglages » en listant des nombres bruts, et cinq cadences. Aucun repère sur la forme du format, changer une dimension cassait les proportions, le fondu n'y figurait pas.

## Décision

- Code dans `scene_settings.rs`, séparé de `dialogs.rs`.
- **Format** : pastilles nommées (HD 720p, Full HD, QHD, 4K, Vertical, Carré), la pastille courante allumée ; champs largeur × hauteur en px ; proportion affichée (`16:9`, ou `1.78:1` si les termes réduits sont grands).
- **Garder les proportions** (coché par défaut, retenu entre ouvertures) : changer un côté règle l'autre, dans les bornes 16 à 16 384.
- **Cadence** en pastilles « 60 i/s » ; une cadence venue d'ailleurs (29,97) est affichée allumée au lieu de disparaître.
- **Fondu** de la scène, en ms (le même champ que la barre du bas).
- **Appliquer le format et la cadence à toutes les scènes**, visible dès deux scènes.
- Chaque modification passe par `commit_scenes` comme avant : annulable.

## Reporté

Fond de scène, couleur de la planche, aperçu des proportions.
