# 0057 – Fonds et contours animés

- Date : 2026-12-16
- Statut : Acceptée

## Contexte

Un tracé peut se remplir, et se border, d'une source animée : générateur, patch, fichier vidéo ou image, caméra. Un groupe peut en porter une pour tous ses membres. Le rendu vectoriel (ADR 0054) ne dessinait pas ces fonds.

## Décision

- **Une source = un flux** (`engine/src/fills.rs`) : chaque source distincte des éléments visibles de la scène montrée joue dans un `ClipStream` à elle, à la taille de la scène, avec les mêmes décodeurs, générateurs, patchs et caméras que la grille (`Slot::DETACHED` tient lieu de case). Les flux suivent `Scene::sources()` à chaque image : un flux s'ouvre quand une source apparaît, s'arrête quand elle disparaît (masquée, opacité nulle, supprimée). Un générateur dont les réglages changent garde son flux : ses réglages se lisent à chaque image.
- **Rendu** : le dessin est découpé en lots (`Batch`) de triangles qui lisent la même image. Les sommets portent des coordonnées `uv` ; une couleur unie ou un dégradé lit un pixel blanc, une image est lue avec une interpolation linéaire et le sommet ne porte que l'opacité (le fond est prémultiplié, comme tout le mélange). Une source sans image (fichier absent, caméra qui s'ouvre) ne dessine rien et n'arrête pas les autres tracés.
- **Étalement** : l'image couvre la boîte englobante du tracé (chaque forme montre l'image entière). Le fond ou le contour d'un groupe remplace celui de ses membres et s'étale sur la boîte du groupe entier.
- **Interface** (`vector/paint.rs`) : le panneau Apparence propose, pour le fond et pour le contour : aucun, couleur, dégradé, générateur (type et réglages propres), caméra, fichier (le sélecteur s'ouvre tout de suite). Les réglages partagés des générateurs, les animations et les liens (potards) viennent à l'étape 7.

## Reporté

Effets sur un élément ou sur la scène, macros par scène (étape 7) ; ouverture des fichiers avec glisser-déposer sur un tracé ; recadrage et échelle de l'image dans le tracé ; flux gardés ouverts quand la scène n'est pas montrée.

## Conséquences

Le coût suit le nombre de sources distinctes, pas le nombre de tracés : cent formes sur le même générateur n'ouvrent qu'un flux.
