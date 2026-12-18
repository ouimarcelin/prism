# Éditeur vectoriel (étapes 3 à 5) : plan

> Exécution native, test d'abord. Conception : `docs/superpowers/specs/2026-12-16-vectoriel-design.md`.

**But :** dessiner et éditer des tracés dans Prism comme dans Illustrator (outils, touches, modificateurs), les grouper et les organiser comme dans Photoshop.

**Architecture :** la géométrie et les opérations sur la scène vivent dans `core` (`vector/edit.rs`), testées sans interface. Un `Editor` dans `crates/ui/src/vector/` reçoit des événements de souris et de clavier déjà convertis en pixels de scène, et modifie la scène : aucune dépendance à `egui` dans la logique des gestes, donc des tests sans fenêtre. `canvas.rs` traduit `egui` en ces événements et dessine les surcouches (contours, points, poignées) sur l'image du moteur. `Document` garde un historique des scènes à part (une étape par geste).

## Décisions (mes choix, modifiables)

- Les éditions « cuisent » la géométrie : déplacer, redimensionner ou pivoter modifie les points (et poignées) des tracés. La matrice `transform` d'un élément reste l'identité ; le rendu la supporte, l'éditeur ne la crée pas.
- Historique des scènes : une étape par geste (appui → relâchement) ou par commande clavier. L'ancien historique de la grille reste séparé jusqu'à l'étape 9.
- Le mode vectoriel est le mode par défaut ; la grille reste accessible par le menu Affichage jusqu'à l'étape 9.
- Couleurs par défaut d'un nouveau tracé fermé : fond blanc, pas de contour ; tracé ouvert : pas de fond, contour blanc de 4 px.
- Règles, guides, grille d'aimantation et mode contours : reportés (hors de ce qui rend le dessin possible).

## Étape 3 : plan de travail, `V`, `A`, `M`, `L`, `H`, `Z`, annuler

- T3.1 `core::vector::edit` : constructeurs rectangle/ellipse, aplatissement, test « dans le tracé », distance, `transform`, `duplicate`, `shape_mut`, découpe de segment, suppression de point.
- T3.2 `ui::vector::view` (zoom, déplacement) et `tool` (touches).
- T3.3 `ui::vector::hit` : sélection au clic, points, poignées, segments.
- T3.4 `ui::vector::editor` : gestes de `V` (déplacer, cadre, redimensionner, pivoter, Maj/Alt, flèches, suppr), `A` (points, segments, poignées avec symétrie), `M`/`L`.
- T3.5 `Document` : scènes avec historique ; `ControlPanel` : mode vectoriel, boîte à outils, plan de travail, panneau Apparence de base.
- T3.6 Vérification dans l'application (capture), docs.

## Étape 4 : plume

- T4.1 Plume `P` : clic = angle, glisser = lisse, `Alt` casse la poignée, `Maj` 45°, fermeture sur le premier point, `Cmd` = sélection directe, `Entrée`/`Échap` termine, reprise d'un tracé ouvert, aperçu du prochain segment.
- T4.2 `+`, `-`, `Maj+C` (et `Alt+clic` sur un point pour le convertir avec la plume).

## Étape 5 : groupes et calques

- T5.1 `Cmd+G`, `Maj+Cmd+G`, isolation (double-clic, `Échap`), ordre (`Cmd+]`, `Cmd+[` et variantes `Maj`), verrou, masque, copier-coller (`Cmd+C/X/V/F/B`).
- T5.2 Panneau Calques : arbre, œil, verrou, nom, opacité, fusion, glisser-déposer pour réordonner, `Alt+clic` sur l'œil.

## Revue (ce que les tests doivent couvrir)

- Un tracé à un seul point, des coordonnées non finies, un clic sans glisser avec `M`/`L` : aucune erreur, aucun tracé invalide.
- Annuler après un glisser restaure l'état exact d'avant le geste ; annuler puis refaire redonne le même dessin.
- Supprimer ou dégrouper pendant une sélection : la sélection ne garde pas d'élément disparu.
- Zoom : jamais sous 1 % ni au-delà de 6400 % ; la vue reste finie.
