# 0075 – Plusieurs fonds et tracés, sélecteur de générateurs en images

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Un élément n'avait qu'un fond et qu'un tracé. Il faut pouvoir en empiler plusieurs, les ordonner comme des calques, les replier, et choisir un générateur en voyant tous les choix (la liste déroulante n'affichait que des noms).

## Décision

**Modèle** (`prism-core`, `vector/appearance.rs`)
- `State` porte `fills` et `strokes`, deux piles de `Paint` de l'arrière vers l'avant. Tous les fonds sont dessinés, puis tous les tracés.
- `hidden_fills` / `hidden_strokes` : positions éteintes (œil), enregistrées avec le projet. Elles remplacent la mise de côté en mémoire de l'interface (ADR 0071).
- Lecture des anciens projets : un `fill` ou `stroke` unique devient une pile d'un élément. L'écriture n'emploie plus que les piles. Test dans `tests/vector_io.rs`.
- Accesseurs : `State::new`, `fill()` / `stroke()` (la peinture visible la plus en avant), `visible`, `move_paint`, `remove_paint`, `add_paint`, `set_hidden` ; les drapeaux suivent leur peinture quand elle change de rang.
- L'épaisseur, les tirets, les bouts et les coins restent communs à tous les tracés d'un élément (`stroke_style`), comme dans la plupart des outils de dessin. Une épaisseur par tracé demanderait de passer le style dans chaque peinture : reporté.

**Rendu** (`prism-render`) : chaque peinture visible est dessinée dans l'ordre. Un groupe qui peint remplace, pile par pile, celles de ses membres.

**Panneau Apparence** : `paint_stack` remplace `paint_block`. Un bloc par pile, le plus en avant d'abord. Ligne : pastille (couleur, code, opacité ; ou image et nom pour un dégradé ou une source), icône de réglages qui replie ou déplie le détail de la peinture (type, stops, générateur ; replié par défaut pour une couleur), flèches avancer / reculer, œil, retrait. Le menu « + » propose le type de la nouvelle peinture. L'état replié est gardé par l'interface.

**Générateurs** : `prism_engine::generator_previews()` dessine une fois chaque générateur (réglages par défaut, 128 × 72, dès 3 s) sur un GPU ouvert dans un fil à part, au premier appel, et rend les images au fur et à mesure. Le sélecteur (`vector/generator_picker.rs`) est un bouton (image courante, nom) qui ouvre une fenêtre : champ de recherche et grille de 4 colonnes d'images nommées. Les textures sont gardées dans la mémoire d'egui.

**SVG** : une forme à plusieurs peintures s'écrit en un groupe d'un `<path>` par peinture.

## Conséquences

- Le fichier du projet change de forme à l'écriture (champs `fills`, `strokes`) ; un Prism plus ancien ne lira pas les nouveaux projets.
- Un second périphérique GPU est ouvert à la première ouverture du sélecteur (une seconde environ, en arrière-plan). Sans GPU, la grille reste vide d'images mais utilisable.
- Chaque générateur est dessiné en 16 images, 0,125 s d'écart, gardées en mémoire (environ 25 Mo). Sous le pointeur, une carte joue ces images en aller-retour, sans saut ; les textures d'une image sont envoyées à l'interface à sa première vue. Au repos, la carte montre l'image fixe.
