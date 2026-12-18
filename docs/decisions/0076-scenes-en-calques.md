# 0076 – Les scènes comme des calques

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Une seule scène s'affichait à la fois, avec un fondu quand on en rappelait une autre. Il faut pouvoir en afficher plusieurs : côte à côte, ou les unes sur les autres, avec transparence, fusion et écrêtage.

## Décision

**Modèle** (`prism-core`) : `Scene.layer: LayerSettings` — `opacity`, `blend_mode` (les dix modes des calques de clips), `clip` et une place `x`, `y` en pixels sur un canevas commun. Les anciens projets lisent des réglages neutres (`#[serde(default)]`).

**Qui est affiché** (état vivant, non enregistré) : la scène éditée, plus un ensemble de scènes « avec elle » (`Command::ShowAlso`). Les scènes affichées s'empilent dans l'ordre de la barre, la première au fond.

**Moteur** (`prism-engine`)
- Une seule scène aux réglages neutres suit l'ancien chemin, avec son fondu de rappel : rien ne change pour elle.
- Sinon, chaque scène est dessinée dans une image à elle (`VectorRenderer::encode_targets`, une seule écriture des triangles pour toutes), décalée à sa place sur le canevas ; ses effets de scène s'appliquent à cette image ; l'écrêtage la multiplie par l'alpha de la scène du dessous (`ClipRenderer`) ; le `Compositor` des calques mélange le tout avec opacité et mode de fusion, sur fond transparent.
- L'image du programme prend la taille du canevas : le rectangle qui englobe les scènes affichées. Deux scènes à des places différentes sont côte à côte ; à la même place, l'une sur l'autre.
- Écrêtage : une scène écrêtée n'est visible que là où la première scène non écrêtée sous elle a du dessin (son alpha, avant son opacité). Écrêtée tout en bas, elle ne l'est pas.

**Interface** : sur chaque pastille de scène, un œil affiche la scène avec la scène éditée (Maj ou Cmd + clic aussi) ; elle est cerclée. Un clic sur une scène de l'ensemble la fait éditer en gardant l'ensemble ; un clic sur une autre scène revient à une scène seule. Ajouter, supprimer, dupliquer ou déplacer une scène vide l'ensemble (les rangs changent). Un bouton réglages, à côté du fondu, ouvre le calque de la scène éditée : opacité, fusion, écrêtage, position, remise à zéro. La liste des modes de fusion, ici comme dans le panneau des calques, applique le mode sous le pointeur sans clic (aperçu) ; quitter la liste sans cliquer remet l'ancien mode. Dans le menu du calque, la liste est un sous-menu : une liste déroulante séparée fermait le menu.

## Limites

- Les réglages qui suivent les macros (générateurs des fonds) lisent celles de la scène la plus en avant.
- Le fondu de rappel n'a pas lieu quand plusieurs scènes sont affichées ou qu'une scène a des réglages de calque : c'est une coupe.
- L'éditeur ne montre que la scène éditée sur le plan de travail ; l'empilement se voit dans la sortie.
- L'ensemble affiché n'est pas enregistré avec le projet.

## Correctifs (2026-12-17)

- Les modes de fusion des formes (panneau des calques) n'étaient pas dessinés : le moteur ignorait `Item.blend_mode`. `VectorRenderer` dessine maintenant chaque lot de triangles avec son mode, en une à trois passes à fonction fixe, selon la formule du compositeur `(1 - sa)·dst + (1 - da)·src + sa·da·B`. Exact sur un fond opaque ; sur un fond vide, la forme se montre telle quelle. Addition, Produit, Écran, Éclaircir, Assombrir, Soustraction et Exclusion sont exacts. **Différence** prend Exclusion et **Superposition** prend Produit (approximation : le mélange fixe du GPU ne sait pas faire l'absolu ni le choix selon le fond). Le mode d'un groupe vaut pour ses membres qui n'ont pas le leur ; le groupe n'est pas isolé.
- Changer le mode d'une scène vidait l'ensemble des scènes affichées ensemble (le réglage du calque et le renommage comptaient comme un changement de rangs) : la scène du dessous disparaissait. Seuls ajout, suppression, duplication et déplacement le vident.
