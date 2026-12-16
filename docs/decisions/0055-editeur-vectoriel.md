# 0055 – Éditeur vectoriel

- Date : 2026-12-16
- Statut : Acceptée

## Contexte

Prism devient un outil de dessin vectoriel animé (conception du 2026-12-16). L'expérience de dessin doit suivre celle d'Illustrator : mêmes outils, mêmes touches, mêmes modificateurs. Il faut un éditeur testable sans fenêtre, qui marche à chaque commit.

## Décision

- **Logique de gestes sans `egui`** : `Editor` (crate `ui`, `vector/editor.rs`) reçoit des positions en pixels de scène (`press`, `drag`, `release`, `key`) et modifie la `Scene`. `Workspace` convertit la souris et le clavier d'`egui` en ces appels. Les gestes se testent par simulation (31 tests) ; l'ensemble est testé par le panneau complet (`crates/ui/tests/vector.rs`).
- **Géométrie dans `core`** (`vector/edit.rs`) : rectangle, ellipse, aplatissement, « point dans le tracé », distance, découpe de segment, suppression de point, transformation, duplication. Aucune dépendance à l'interface.
- **Les éditions cuisent la géométrie** : déplacer, redimensionner ou pivoter réécrit les points et les poignées. La matrice `transform` d'un élément reste l'identité. Pendant un geste, chaque image repart d'une copie des points d'avant le geste : pas de dérive, un geste = un pas d'annulation.
- **Historique des scènes dans `Document`**, séparé de celui de la grille : un geste (appui → relâchement) ou une commande clavier = une étape.
- **Touches (comme Illustrator)** : `V` sélection, `A` sélection directe, `P` plume, `+` `-` ajouter et supprimer un point, `Maj+C` convertir, `M` rectangle, `L` ellipse, `H` main (`Espace` temporaire), `Z` zoom. `Cmd` bascule entre `V` et `A` (et de la plume vers `A`). `Maj` contraint (45°, proportions), `Alt` copie en glissant ou part du centre. Cliquer un élément déjà sélectionné garde la sélection multiple tant qu'on ne relâche pas sans glisser.
- **Mode vectoriel par défaut dans l'application**, grille accessible par le menu Affichage jusqu'à l'étape 9. Un projet sans scène en reçoit une vide.

## Plume (étape 4)

- Le tracé en cours est un vrai élément de la scène dès son deuxième point : le rendu le montre pendant qu'on dessine. Le premier point seul n'est gardé que par l'éditeur.
- Clic = point d'angle ; glisser = point lisse (poignée sortante qui suit la souris, entrante symétrique) ; `Alt` pendant le glisser casse la poignée ; `Maj` contraint les points et les poignées à 45° ; cliquer le premier point (à partir de trois) ferme le tracé, glisser dessus courbe le segment de fermeture ; `Entrée`, `Échap` ou un changement d'outil terminent un tracé ouvert ; cliquer l'extrémité d'un tracé ouvert sélectionné le prolonge (par le début, la liste est retournée) ; `Alt+clic` sur un point de la sélection le convertit ; `Cmd` donne la sélection directe.
- `+` coupe le segment sous le pointeur sans changer la courbe (de Casteljau) et saisit le nouveau point ; `-` retire un point (deux points restent à un tracé ouvert, trois à un tracé fermé) ; `Maj+C` sort des poignées d'un point ou les rentre d'un clic, et casse une poignée seule.

## Reporté

Règles, guides, grille d'aimantation, mode contours, cadre de sélection par intersection exacte (aujourd'hui : boîtes englobantes), pointillés.

## Conséquences

- Les nouveaux tracés prennent le fond et le contour du panneau Apparence ; le panneau les modifie pour la sélection (couleurs unies ; sources animées à l'étape 6).
- `Document::undo` (grille) et `undo_scenes` (vectoriel) coexistent jusqu'à l'étape 9.
