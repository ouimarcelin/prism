# 0065 – Barre du bas : scènes, macros, transport

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Trois bandes empilées sous le plan de travail : macros (potards), scènes, transport (tempo, tap, resync, rythme) et une ligne d'état à part. La barre de scènes réservait 330 pt à droite par une constante, montrait les scènes en boutons de texte `1 Intro`, un champ de nom permanent et un fondu ; les potards ne disaient pas s'ils pilotaient quelque chose ; la ligne d'état listait six compteurs, quasi toujours à zéro, sur une ligne dédiée.

## Décision

**Scènes.** Chaque scène est une pastille : touche en repère (1–9), nom, accent sur la scène montrée. Double-clic : renommer sur place (Entrée valide, Échap annule) ; le champ de nom permanent disparaît. À droite, en une rangée qui ne dépend plus d'une largeur codée : fondu de la scène montrée, déplacer dans la liste, nouvelle, dupliquer, supprimer. Les pastilles défilent dans l'espace restant. Barre de 44 pt.

**Macros.** Un point d'accent sur le potard dont au moins un réglage dépend ; l'infobulle donne le nombre de réglages qui le suivent (effets de la scène, effets des éléments, générateurs des fonds et contours, groupes compris). `macro_usage` le calcule.

**Transport.** Une seule rangée : tempo, tap, resync, temps de la mesure, niveaux du son à gauche ; santé du moteur à droite : cadence et durée d'une image, puis seulement les problèmes qui ont eu lieu (saccades, images sautées, images en retard), en rouge. L'infobulle garde la ligne complète et l'explication des compteurs.

## Reporté

Aperçu miniature de chaque scène. Noms des macros. Réordonner les scènes en les glissant. Couleur de scène. Cadence cible dans l'indicateur de santé.
