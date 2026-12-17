# 0071 – Blocs Remplissage et Tracé

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Le panneau Apparence montrait « Fond » et « Contour » comme des lignes de formulaire (menu de type, bouton de couleur, puis épaisseur, bouts, coins, tirets en lignes séparées). L'utilisateur fournit la disposition d'un autre logiciel de conception comme référence.

## Décision

Deux blocs, **Remplissage** et **Tracé** (`vector/paint_block.rs`) :

- **En-tête** : titre, puis à droite le bouton de type (quatre ronds : couleur, dégradé, générateur, caméra, fichier) et « + » (actif quand il n'y a pas encore de remplissage / de tracé).
- **Ligne** : une pastille (échantillon qui ouvre le sélecteur, code hexadécimal éditable, `|`, opacité en %), l'œil et « − ». Un code saisi en cours de frappe n'est appliqué que s'il est valide (`rgb` ou `rrggbb`, avec ou sans `#`).
- **Œil** : met la peinture de côté sans la perdre ; la ligne reste, grisée, et un second clic la rend. La peinture mise de côté est gardée par élément dans l'état temporaire de l'interface, elle n'est pas enregistrée dans le projet : le modèle n'a pas de peinture masquée.
- **Tracé** : sous la ligne, une pastille d'épaisseur, un menu de tirets (Aucun, Tirets, Pointillés) et un bouton de réglages qui déplie les bouts et les coins.
- Dégradés, générateurs, caméras et fichiers gardent leurs réglages sous la ligne.

Non repris, faute de modèle correspondant : position du tracé (intérieur, centré, extérieur : seul le centré existe), côtés individuels, styles et variables. Un seul remplissage et un seul tracé par forme.

## Reporté

Plusieurs remplissages par forme, position du tracé.
