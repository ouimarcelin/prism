# Plusieurs fonds et tracés, générateurs en images

## Prompt

« Il faut pouvoir ajouter plusieurs fonds et plusieurs tracés et pouvoir les positionner en avant ou en arrière comme des calques. Il faut aussi pouvoir les réduire avec cette icône [réglages]. Il faut que tu modifies l'interface de sélection des générateurs pour qu'on voie une prévisualisation de tous pour faire un choix efficacement. »

## Plan

Modèle en piles lisible depuis les anciens projets, rendu de toutes les peintures, panneau en lignes ordonnables et repliables, images des générateurs rendues par le moteur, sélecteur en grille.

## Résultat

ADR 0075. Tests : lecture des anciens projets et aller-retour des piles (core), ordre de dessin (render), 54 images de générateurs (engine, passe sans GPU), ordre, œil et type dans le panneau, choix d'un générateur dans la grille (ui), écriture SVG d'une forme à plusieurs peintures. fmt, clippy, tests, clean-room OK. Captures vérifiées : panneau avec trois fonds, grille des générateurs.

## Problèmes

- Un bouton du sélecteur partageait son identifiant avec le menu « + » : la fenêtre s'ouvrait seule. Identifiant propre posé par `ui.interact`.
- Le générateur de texte est dessiné avec « Prism » pour que son image ne soit pas noire.
- Épaisseur et tirets restent communs aux tracés d'un élément (ADR 0075).
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
