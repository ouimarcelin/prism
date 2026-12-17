# 0072 – Effets de la scène

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Les effets de la scène avaient un menu « Ajouter un effet… » en bas de liste, un œil dessiné à part, une corbeille et un triangle de pli : une famille d'icônes différente de celle des blocs Remplissage et Tracé (ADR 0071).

## Décision

- Ligne d'en-tête : « Aucun effet » tant que la liste est vide, et à droite le bouton « + » qui ouvre le catalogue (effets, shader ISF, dossier de modules).
- Une ligne par effet : pastille au nom de l'effet, bouton de réglages (plie et déplie les paramètres, ouverts par défaut), œil (pause, œil barré quand l'effet est en pause, nom grisé), « − » pour le retirer. Même icônes et mêmes gabarits que le panneau Apparence.
- Les paramètres restent modifiables pendant la pause.
- Seuls les effets de la scène sont montrés : le moteur n'applique pas les effets propres aux éléments (ils existent dans le modèle, la pastille « fx » du panneau Calques les signale), les proposer ici aurait promis un rendu qui n'existe pas.

## Reporté

Changer le type d'un effet depuis sa pastille, réordonner les effets par glisser-déposer.
