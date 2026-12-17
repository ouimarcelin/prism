# 0077 – Valeur aléatoire par élément

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Une valeur modifiée sur une sélection de plusieurs tracés s'écrit à l'identique dans chacun. Il faut pouvoir, d'un clic, donner à chaque élément sa propre valeur tirée au hasard.

## Décision

Clic droit sur une valeur : un menu avec « Aléatoire ». Au clic, chaque élément sélectionné reçoit une valeur différente.

Valeurs concernées : opacité de l'élément (curseur du panneau des calques, 0 à 100 %), épaisseur du contour (0 à 24 px, par demi-pixel), opacité d'une couleur de fond ou de contour (0 à 100 %), angle d'un dégradé (0 à 359°). Les autres réglages de la sélection n'ont pas ce menu.

- `vector/random.rs` : le menu (`random_menu`), une requête `Ask` déposée dans la mémoire d'egui, et `Dice`, un xorshift lancé depuis l'horloge (pas de dépendance nouvelle : il s'agit de disperser des valeurs, pas de cryptographie).
- Le panneau d'apparence lit la requête après le dessin et l'applique élément par élément (`randomise`). Un fond ou un contour absent du rang demandé, ou qui n'est pas du bon type (angle sur une couleur), n'est pas touché.
- Le curseur d'opacité prenait le clic droit pour un glisser et bougeait : il l'ignore maintenant (`right_gesture`). Il arrondissait aussi à l'unité et aplatissait les valeurs de la sélection sur celle du premier élément : seul un vrai déplacement (plus d'un quart de pour cent) compte.
- Un clic droit qui bouge un peu ouvre quand même le menu (la souris relâchée sur la valeur).

## Limites

- Le tirage est uniforme sur toute la plage : pas de réglage de plage ni de graine, et pas d'annulation propre à lui.
- Les réglages des scènes (opacité du calque de scène, effets, macros) n'ont pas le menu : ils ne portent pas sur une sélection.
