# Valeur aléatoire par élément

## Prompt

« Quand plusieurs tracés sont sélectionnés je peux les modifier tous en même temps […] j'aimerais parfois modifier de façon random une valeur, différente pour chaque objet. Clic droit sur un slider : un bouton "random", au clic une valeur random par objet sélectionné. »

## Plan

Menu clic droit commun, requête déposée dans la mémoire d'egui, application élément par élément par le panneau d'apparence ; opacité traitée directement dans le panneau des calques.

## Résultat

ADR 0077. Tests : opacité par la souris sur quatre tracés sélectionnés (kittest), tirages de l'épaisseur, de l'opacité de couleur et de l'angle (unitaires), générateur de nombres. fmt, clippy, tests et clean-room OK. Pas vérifié à l'œil dans l'application.

## Problèmes

- Le curseur d'opacité bougeait au clic droit et aplatissait les valeurs de la sélection : corrigé.
- Pas d'annulation dédiée : un tirage s'annule comme les autres réglages, selon l'historique existant.
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
