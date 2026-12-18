# 0064 – Plume unique et barre d'outils

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

La barre d'outils comptait quatre outils de tracé (plume, ajout, suppression, conversion de point) sur sept familles de touches, dont `+`, `−` et `Maj+C`. L'utilisateur veut un seul outil plume, qui agit selon ce qu'il survole, et a dessiné de nouvelles icônes (plume, rectangle, ellipse en traits épais).

## Décision

**Plume unique.** Un clic de la plume fait, dans l'ordre :
1. `Alt` sur un point ou une poignée d'un tracé sélectionné : convertir (tirer des poignées, ou les rentrer d'un clic).
2. Sur une extrémité d'un tracé ouvert sélectionné : reprendre le tracé depuis ce bout.
3. Sur un point d'un tracé sélectionné : le supprimer (un tracé garde au moins deux points ouvert, trois fermé).
4. Sur un segment d'un tracé sélectionné : ajouter un point, qu'on peut tirer aussitôt.
5. Ailleurs, y compris sur un tracé non sélectionné : nouveau tracé.

Seuls les tracés sélectionnés (et visibles, non verrouillés) sont éditables par la plume. Pendant qu'un tracé se dessine, un clic ajoute un point, rien d'autre. Un tracé ouvert perd donc la suppression de ses extrémités à la plume : `Sélection directe` puis `Suppr`.

`Editor::pen_hint` dit ce qu'un clic ferait ; le plan de travail s'en sert : curseur main et pastille près du pointeur (`+` ajouter, `−` supprimer, `^` convertir, `…` continuer).

Retirés : outils `AddAnchor`, `DeleteAnchor`, `ConvertAnchor` et les touches `+`, `−`, `Maj+C` (`Cmd+plus` et `Cmd+moins` zooment toujours).

**Barre d'outils.** Boutons de 36 pt, icônes de 24 pt, trois groupes (sélection ; plume, rectangle, ellipse ; main, zoom), infobulle à deux lignes (nom, effet), couleurs du fond et du contour des prochaines formes en bas (clic : choisir, clic droit : aucun). Icônes redessinées d'après la famille fournie, au peintre sur la grille 16 × 16 : sélection = cerf-volant au carré creux, sélection directe = le même avec un point au centre du carré, plume = le même retourné en plume (pointe en bas, fente jusqu'à la pointe) pour rester cohérente avec les deux premiers, rectangle et ellipse en traits épais.

## Reporté

Outil texte (icône « T » fournie, pas d'outil derrière). Anneau de surbrillance sur le point visé.
