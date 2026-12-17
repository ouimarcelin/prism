# 0063 – Panneau de droite : calques, apparence, états, effets

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Le panneau de droite (sections repliables, ADR 0062) restait une pile de contrôles bruts : lignes de calques de 22 pt sans aperçu, œil et cadenas dessinés par des cercles et des carrés, opacité et mode de fusion posés sous la liste et répétés dans Apparence, liste de hauteur fixe, états en boutons `1 État 1`, effets avec une case « Actif » et un bouton « Retirer » dans chaque en-tête, aucune action de groupe ou de suppression sans raccourci clavier.

Référence d'usage : les panneaux Calques d'Illustrator et de Photoshop, connus par leur pratique (aucune documentation consultée, rien à ajouter à `docs/SOURCES.md`). Retenu : Photoshop, mode de fusion et opacité au-dessus de la liste, barre d'actions en bas, filtre par nom, miniature par calque ; Illustrator, colonnes œil et cadenas à gauche, panneau Contour (bouts, coins, tirets), échange fond / contour.

## Décision

**Calques**
- En-tête : mode de fusion et opacité de la sélection (grisés sans sélection). Ils quittent Apparence : un seul endroit pour les réglages de l'élément entier.
- Lignes de 28 pt : colonnes œil et cadenas, guides d'indentation, chevron, **miniature du tracé** (contour et couleurs réels), nom (semi-gras pour un groupe, points de suspension), repères `fx` et `masque`. Sélection en teinte d'accent avec barre à gauche. Cadenas ouvert et œil fantôme au survol seulement.
- Liste dans un puits plus sombre, **hauteur réglable** (poignée sous la liste, double-clic pour revenir à 220 pt, bornes 84–640), plus courte quand il y a peu de lignes.
- Barre d'actions : grouper, dégrouper, dupliquer, avancer, reculer, supprimer. Mêmes opérations que les raccourcis (`Editor`), mêmes annulations.
- Filtre par nom, affiché dès 8 éléments ; liste à plat pendant le filtre, glisser-déposer coupé.
- État vide qui dit quoi faire (touches M, L, P).

**Apparence** : résumé (miniature, nom, nombre d'éléments, bouton d'échange fond / contour) ; bloc Contour qui n'apparaît que si le contour existe : épaisseur, bouts, coins, tirets (le modèle et le rendu les géraient déjà). Prochaines formes : interrupteurs à la place des cases.

**États** : pastilles avec la couleur du fond de l'état, boutons `+` / `−` en icônes, champ de nom aligné.

**Effets** : ligne par effet (œil de mise en pause, nom, corbeille) ; message d'invite quand il n'y en a pas.

**Sections** : le nombre d'éléments et d'effets s'affiche à droite de l'en-tête, utile sections fermées.

Nouveaux icônes (grille 16 × 16, `icons::draw_glyph`) : œil, cadenas, cadenas ouvert, dossier, dégrouper, corbeille, flèches, échange, loupe, croix. Les sliders ne changent pas (ADR 0062).

## Conséquences

- `Appearance` n'a plus d'opacité : la sélection se règle dans Calques. Le test d'intégration qui clique la première ligne cherche plus bas.
- Le blanc sur l'accent reste à 3,5:1 (reporté, ADR 0062) : concerne les pastilles d'état et les segments choisis.

## Reporté

Calques : couleur d'étiquette, verrouillage partiel (position, pixels), création d'un masque d'écrêtage depuis la barre, rangement par clavier dans la liste, recherche par type. Contour : alignement et flèches. Mode clair du panneau non revu visuellement.
