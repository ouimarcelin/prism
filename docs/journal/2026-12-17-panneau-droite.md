# Refonte du panneau de droite (calques et paramètres)

## Prompt

« S'attaquer à l'interface, en commençant par la fenêtre de droite, calques et paramètres. Analyser la fenêtre actuelle, puis la même dans Illustrator et Photoshop, décider de ce qui est pertinent, et opérer toutes les modifications. »

## Plan

1. Lire le panneau actuel (`vector/layers.rs`, `workspace.rs`, `states.rs`, `effects.rs`, `section.rs`). 2. Comparer avec les panneaux Calques, Apparence et Contour des deux outils, de mémoire d'usage. 3. Retenir ce qui sert un VJ en direct. 4. Implémenter. 5. Contrôle visuel par capture (`egui_kittest`, fichier temporaire retiré). 6. fmt, clippy, tests, clean-room.

## Résultat

ADR 0063. Calques : en-tête mode et opacité, lignes de 28 pt avec miniatures, barre d'actions, filtre, hauteur réglable. Apparence : résumé, échange fond / contour, bouts, coins, tirets, sans opacité. États en pastilles. Effets en lignes avec œil et corbeille. Nombre d'éléments dans les en-têtes de section. Nouveau fichier `vector/appearance.rs` (sorti de `workspace.rs`), `section::segmented`, `icons::draw_glyph`. fmt, clippy `-D warnings`, tests de l'espace de travail et clean-room OK ; 4 tests ajoutés (filtre, bornes de hauteur, actions de la barre, ordre).

## Problèmes

- Le test d'intégration qui clique la première ligne du panneau passe toujours (la fenêtre de recherche couvre la nouvelle position).
- Mode clair : la capture de contrôle est restée sombre (le harnais impose son thème) ; non revu visuellement.
- Miniatures : `egui` remplit les polygones comme s'ils étaient convexes ; à 20 pt l'écart ne se voit pas, à surveiller pour des formes très concaves.
- Aucune source externe consultée (ni Resolume) : les références Illustrator / Photoshop viennent de l'usage.
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
