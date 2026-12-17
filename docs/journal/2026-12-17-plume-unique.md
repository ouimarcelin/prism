# Plume unique et barre d'outils (suite du panneau de droite)

## Prompt

« Un seul outil plume : sur un vecteur sélectionné, passer sur un segment propose d'ajouter un point ; sur un point, cliquer le supprime ; sur un vecteur non sélectionné, on crée un nouveau tracé. Lance la refonte de la partie gauche, avec mes icônes. » Image : plume, plume creuse, « T », carré, cercle.

## Plan

1. Fusionner ajout, suppression et conversion dans la plume (`editor/pen.rs`, `pen_target`). 2. Retirer les trois outils et leurs touches. 3. Icônes d'après l'image. 4. Barre d'outils : boutons, groupes, infobulles, pastilles de couleur. 5. Curseur et pastille contextuels. 6. Tests, capture, ADR, journal, CHANGELOG.

## Résultat

ADR 0064. Tests portés sur la plume (ajout, suppression, conversion avec `Alt`, tracé non sélectionné, reprise d'un bout, `pen_hint`). fmt, clippy `-D warnings`, tests de l'espace de travail et clean-room OK. Capture de la barre vérifiée (`egui_kittest`).

## Problèmes

- Conflit : l'extrémité d'un tracé ouvert reprend le tracé au lieu d'être supprimée ; supprimer un bout passe par la sélection directe.
- Le survol (curseur, pastille) n'est pas capturé par le harnais : vérifié par test de `pen_hint`, pas à l'œil.
- Outil texte et seconde plume non branchés.
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
