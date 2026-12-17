# 0077 – Valeur aléatoire par élément

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Une valeur modifiée sur une sélection de plusieurs tracés s'écrit à l'identique dans chacun. Il faut pouvoir, d'un clic, donner à chaque élément sa propre valeur tirée au hasard.

## Décision

Clic droit sur une valeur : un menu avec « Aléatoire ». Au clic, chaque élément sélectionné reçoit une valeur différente.

Valeurs concernées : opacité de l'élément (curseur du panneau des calques, 0 à 100 %), épaisseur du contour (0 à 24 px, par demi-pixel), opacité d'une couleur de fond ou de contour (0 à 100 %), angle d'un dégradé (0 à 359°). Les autres réglages de la sélection n'ont pas ce menu.

**Extension à tous les curseurs.** Le menu est aussi dans `slider.rs` (donc sur tous les curseurs de l'application : réglages des effets, éclairage, objets 3D, scène de sortie, préférences) et dans `knob.rs` (boutons des macros). Là, « Aléatoire » tire une valeur dans la plage du curseur (sur sa courbe, linéaire ou logarithmique ; entière si le curseur l'est). Le clic droit ne déplace plus le curseur. Le module passe à `src/random.rs`. Les champs numériques sans curseur (position, taille, ports…) n'ont pas le menu.

- `vector/random.rs` : le menu (`random_menu`), une requête `Ask` déposée dans la mémoire d'egui, et `Dice`, un xorshift lancé depuis l'horloge (pas de dépendance nouvelle : il s'agit de disperser des valeurs, pas de cryptographie).
- Le panneau d'apparence lit la requête après le dessin et l'applique élément par élément (`randomise`). Un fond ou un contour absent du rang demandé, ou qui n'est pas du bon type (angle sur une couleur), n'est pas touché.
- Le curseur d'opacité prenait le clic droit pour un glisser et bougeait : il l'ignore maintenant (`right_gesture`). Il arrondissait aussi à l'unité et aplatissait les valeurs de la sélection sur celle du premier élément : seul un vrai déplacement (plus d'un quart de pour cent) compte.
- Un clic droit qui bouge un peu ouvre quand même le menu (la souris relâchée sur la valeur).

## Limites

- Le tirage est uniforme sur toute la plage : pas de réglage de plage ni de graine, et pas d'annulation propre à lui.
- Les réglages des scènes (opacité du calque de scène, effets, macros) n'ont pas le menu : ils ne portent pas sur une sélection.

**Correctif.** Les réglages d'effets et de générateurs avaient déjà un menu clic droit (« Valeur par défaut ») posé sur la réponse du curseur : les deux menus partageaient le même identifiant et « Aléatoire » ne s'affichait pas. Le menu est maintenant unique, dans le curseur : « Aléatoire » et, si le curseur a une valeur par défaut (`default_value`), « Valeur par défaut ». Une liste de choix (sans curseur) garde son seul « Valeur par défaut ».

**Réglages de générateur sur une sélection.** « Aléatoire » sur un curseur d'un générateur posait la même valeur à toutes les formes, le réglage édité du premier élément étant copié dans tous. Les curseurs dessinés pour la sélection (`random::set_per_item`) ne tirent plus eux-mêmes : ils signalent la demande (`mark_drawn`), `setting` la dépose avec la plage (`ParamAsk`), `generator_editor` y ajoute le fond ou le contour et le rang (`Ask::GeneratorParam`), et le panneau d'apparence tire une valeur par élément. Hors de ce cas (réglages d'une scène), le curseur tire lui-même.
