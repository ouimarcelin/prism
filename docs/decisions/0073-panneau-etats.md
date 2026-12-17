# 0073 – Panneau États

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Les états d'un élément (plusieurs remplissages, un seul affiché) étaient des pastilles en ligne, avec « + » et « − » qui n'agissaient que sur l'état affiché, et un champ « Nom » à part.

## Décision

- Une ligne par état : point de la couleur de son remplissage, nom, « − » pour le retirer. L'état affiché a un liseré de la couleur de la marque et son nom se modifie sur place. Un clic sur une autre ligne l'affiche sur toute la sélection.
- « + » à droite de la ligne d'aide : copie de l'état affiché, qui s'affiche.
- « − » retire l'état de sa ligne, pas seulement l'état affiché ; le dernier état reste. L'état affiché reste le même état quand on en retire un avant lui.
- Mêmes boutons nus et mêmes gabarits que les blocs Apparence et Effets.

## Reporté

Réordonner les états, rappeler un état par une macro.
