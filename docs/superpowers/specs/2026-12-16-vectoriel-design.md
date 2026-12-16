# Prism vectoriel : conception

Date : 2026-12-16. Statut : en attente d'approbation. Aucun code écrit.
Maquette : `docs/maquettes/interface-vectorielle.svg` (v3).

## Intention

Prism cesse d'être une grille de clips. Il devient un outil de dessin vectoriel
animé : on dessine des **tracés** (formes à courbes de Bézier), on les groupe, on
leur donne un fond et un contour animés, et on projette le résultat. L'expérience
de dessin doit être celle d'Illustrator : mêmes outils, mêmes touches, mêmes
modificateurs. L'organisation en calques suit Photoshop.

Pourquoi : le VJ et le projectionniste veulent épouser des formes réelles
(façades, fenêtres, logos) sans passer par des rectangles découpés, et jouer
plusieurs ambiances dans un même spectacle.

## Buts, non-buts, anti-buts

Buts
- Dessiner, éditer et grouper des tracés comme dans Illustrator.
- Fond et contour d'un tracé ou d'un groupe pris chacun sur une source animée.
- Plusieurs fonds par calque (états), déclenchés en direct.
- Des scènes en bas d'écran, chacune un dessin complet, rappelées en un clic.
- Un logiciel qui marche à chaque commit, avec des tests.

Non-buts (cette conception)
- Pas d'import ni d'export SVG, AI, PDF (idée pour plus tard).
- Pas de texte vectoriel converti en contours, ni de dégradés de maillage.
- Pas de conversion des anciens projets.

Anti-buts : une imitation approximative des touches (une touche d'Illustrator qui
ferait autre chose dans Prism), ou un rendu qui bloque le fil de l'interface.

## Contraintes

- Clean room : aucune source Resolume. Les touches et gestes d'Illustrator sont
  du comportement documenté publiquement ; une ligne dans `docs/SOURCES.md` les
  cite. Aucun nom de marque d'un logiciel tiers dans le code ni l'interface.
- Code en anglais, docs en français, `clippy` sans avertissement, édition 2024.
- Le rendu reste à 60 images/s sur son thread ; l'interface communique par
  canaux.
- Dépendances nouvelles : `lyon` (MIT/Apache-2.0) pour trianguler les tracés,
  `kurbo` (MIT/Apache-2.0) pour la géométrie des courbes. Ligne dans
  `NOTICE` et `docs/SOURCES.md`.
- Format de projet : version incrémentée ; un ancien fichier affiche un message
  clair (« projet d'une ancienne version, non pris en charge »).

## Approches considérées

- **A. Remplacer la grille d'un coup.** Propre ; le logiciel doit pourtant
  marcher à la fin de chaque étape de construction. **Choisie** par l'utilisateur.
- B. Construire à côté de la grille puis la retirer. Écartée par l'utilisateur.
- C. Rasteriser les tracés sur CPU. Écartée : lent dès que les formes bougent.

## Modèle de données (crate `core`)

```
Project
 ├─ scenes: Vec<Scene>          // ordre = ordre de la barre du bas
 └─ stage, lighting, patch…     // inchangés

Scene
 ├─ name, resolution, frame_rate, tempo
 ├─ root: Group                 // racine, jamais supprimée
 ├─ macros: [Unit; 8]
 └─ effects: Vec<Effect>        // sur toute la scène

Node = Path | Group             // calque = un Node de l'arbre
 ├─ id, name, visible, locked
 ├─ opacity, blend_mode
 ├─ transform (matrice 2D)
 ├─ appearance: Appearance
 └─ effects: Vec<Effect>

Group  = Node + children: Vec<Node>, clip: bool   // masque d'écrêtage
Path   = Node + anchors: Vec<Anchor>, closed: bool
Anchor = { position, handle_in, handle_out, smooth: bool }

Appearance
 ├─ fill:   Option<Paint>
 ├─ stroke: Option<Stroke>      // Paint + width, cap, join, dash
 └─ states: Vec<State>, active: usize

State  = { name, fill: Option<Paint>, stroke: Option<Paint> }
Paint  = Solid(color) | Gradient | Source(MediaSource | Generator | Patch)
```

Règles
- Un groupe peut porter une `Appearance` : son fond ou son contour remplace celui
  de ses enfants (les générateurs « mappés sur le groupe » couvrent l'union des
  formes enfants, comme une texture partagée).
- Un seul état actif par nœud. Changer d'état déclenche un fondu de `transition_ms`.
- Une scène est autonome : ses tracés ne sont pas partagés avec une autre scène.
- `MediaSource`, `Generator`, `Effect`, `Animation`, `Keys`, `Patch` sont repris
  tels quels de l'existant.

Supprimés : `Composition`, `Column`, `Layer`, `Clip`, `Slot`, `Crossfader`,
`transition_ms` de couche. Adaptés : `Cue` cible une scène (`CueTarget::Scene`) ;
`Timeline` anime les réglages d'un nœud ; `Preset` porte un nœud.

## Rendu (crates `render`, `engine`)

1. `core` fournit pour chaque scène un arbre immuable (copie légère pour le fil
   de rendu, par canal).
2. `render` convertit chaque tracé en maillage : `kurbo` aplatit les courbes,
   `lyon` triangule le fond (remplissage) et le contour (trait). Un cache par
   tracé, invalidé quand les points ou la matrice changent.
3. Les fonds `Source` sont rendus dans une texture ; le maillage s'y échantillonne
   avec des coordonnées prises dans la boîte englobante du tracé, ou du groupe
   si le groupe porte le fond.
4. Opacité, fusion, effets et masques d'écrêtage utilisent les passes existantes.
5. Le résultat de la scène active alimente `Stage` (découpes, déformation, 3D,
   sorties) à la place de l'ancienne composition. Mapping et sorties ne changent pas.
6. Passer d'une scène à l'autre : deux scènes rendues, mélangées par un fondu
   (durée réglable par scène, par défaut 0,5 s).

## Interface (crate `ui`)

Disposition (voir la maquette) : barre de menus, barre d'options contextuelle,
boîte à outils à gauche, plan de travail au centre (règles, guides, grille),
panneaux à droite (Apparence, Effets, Source, Sortie, puis Calques), bibliothèque
et macros en bas, **barre de scènes** tout en bas.

### Outils et touches (comme Illustrator)

| Touche | Outil |
| --- | --- |
| `V` | Sélection : déplace, redimensionne, pivote l'objet entier |
| `A` | Sélection directe : déplace points d'ancrage, segments et poignées |
| `P` | Plume : clic = point d'angle, glisser = point lisse |
| `+` / `-` | Ajouter / supprimer un point d'ancrage |
| `Maj+C` | Convertir un point (angle ↔ lisse) |
| `M` | Rectangle |
| `L` | Ellipse |
| `T` | Texte |
| `G` | Dégradé |
| `I` | Pipette |
| `H` / `Espace` | Main (temporaire avec `Espace`) |
| `Z` | Zoom |

Modificateurs
- **Plume** : clic-glisser pose un point lisse. `Alt` pendant le glisser casse la
  poignée (point d'angle à une seule poignée). `Maj` contraint à 45°. Cliquer le
  premier point ferme le tracé. `Cmd` bascule temporairement en sélection
  directe ; `Alt+clic` sur un point existant le convertit. `Entrée` ou
  `Échap` termine un tracé ouvert. Cliquer sur un point ajoute au tracé ouvert
  sélectionné ; cliquer sur un segment avec `+` ajoute un point.
- **Sélection (`V`) et sélection directe (`A`)** : `Maj+clic` ajoute ou retire de
  la sélection. Glisser dans le vide trace un cadre de sélection. `Alt+glisser`
  duplique. `Maj` pendant un déplacement contraint à l'axe (multiples de 45°) ;
  pendant un redimensionnement, il garde les proportions ; `Alt` redimensionne
  depuis le centre. Les flèches déplacent d'un pixel, `Maj+flèche` de dix.
  Un point sélectionné est plein, les autres creux, comme Illustrator.
- **Poignées** : glisser une poignée déplace seulement celle-ci sur un point
  d'angle ; sur un point lisse l'autre poignée suit (symétrie de direction).
  `Alt` casse la symétrie.

Édition et organisation
- `Cmd+G` groupe la sélection ; `Maj+Cmd+G` dégroupe. Double-clic entre dans un
  groupe (mode isolation), `Échap` en sort.
- `Cmd+Z` / `Maj+Cmd+Z` : annuler, rétablir. `Cmd+C`, `Cmd+X`, `Cmd+V` ;
  `Cmd+F` colle devant, `Cmd+B` colle derrière. `Suppr` efface.
- Ordre : `Cmd+]` avancer, `Cmd+[` reculer, `Maj+Cmd+]` premier plan,
  `Maj+Cmd+[` arrière-plan.
- `Cmd+2` verrouille, `Alt+Cmd+2` déverrouille tout ; `Cmd+3` masque,
  `Alt+Cmd+3` affiche tout.
- `X` bascule fond/contour actifs, `Maj+X` les échange, `D` couleurs par défaut,
  `/` aucun.
- Vue : `Cmd+0` ajuster, `Cmd+1` 100 %, `Cmd++` / `Cmd+-` zoom, `Cmd+R` règles,
  `Cmd+'` grille, `Cmd+;` guides, `Cmd+U` aimantation intelligente,
  `Cmd+Y` mode contours.

### Panneau Calques (comme Photoshop)

Arbre de nœuds : œil, verrou, miniature, nom, fusion, opacité, groupes dépliables,
masque d'écrêtage, glisser pour réordonner, `Alt+clic` sur l'œil isole le calque.
Une bande d'états sous le calque sélectionné : `1 Plasma`, `2 Feu`, `+`.

### Barre de scènes

Rangée de vignettes tout en bas : un clic rappelle la scène avec un fondu.
`Cmd+clic` ajoute à la sélection ; double-clic renomme ; glisser réordonne ;
`+` crée une scène vide ; le menu contextuel duplique ou supprime. Les touches
`1` à `9` (hors champ de texte) rappellent les neuf premières scènes. Déclenchement
possible par MIDI (apprentissage), OSC et cues.

## Étapes de construction

Le logiciel marche à la fin de chaque étape, avec tests, `clippy` propre et
journal. Un ticket par étape, une branche chacune.

1. **Modèle et projets** : `core` (Scene, Node, Path, Appearance, Paint),
   sauvegarde, message pour les anciens projets, tests de modèle.
2. **Rendu des tracés** : triangulation, fonds uniformes et dégradés, contours,
   scène active vers `Stage`. Une scène de démonstration remplace la grille.
3. **Plan de travail et outils de base** : vue (zoom, main, règles, guides),
   `V` et `A`, formes `M` et `L`, annuler/rétablir.
4. **Plume** : `P`, `+`, `-`, `Maj+C`, tous les modificateurs.
5. **Groupes et calques** : `Cmd+G`, `Maj+Cmd+G`, isolation, panneau Calques,
   ordre, verrou, masque d'écrêtage.
6. **Fonds animés** : générateurs, vidéo, caméra, patch en fond et contour,
   fonds de groupe mappés sur l'union.
7. **États et effets** : états par nœud avec fondu, effets sur nœud et scène,
   macros par scène.
8. **Scènes** : barre de scènes, fondu entre scènes, cues, MIDI et OSC.
9. **Nettoyage** : suppression du code mort de la grille, crossfader, colonnes ;
   documentation et ADR.

Un ADR par décision structurante (modèle de scène ; rendu des tracés ; raccourcis).

## Tests

- `core` : propriétés des Bézier (aplatissement, boîte englobante), groupes
  (Cmd+G puis Maj+Cmd+G redonne l'arbre d'origine), sérialisation aller-retour,
  rejet des anciens projets.
- `render` : triangulation d'un tracé fermé, ouvert, avec trou ; cache invalidé
  au bon moment ; comparaison d'images de référence.
- `ui` (`egui_kittest`) : chaque touche du tableau ouvre le bon outil ; scénarios
  de la plume (clic, glisser, `Alt`, `Maj`, fermeture) ; sélection directe ;
  groupe et dégroupe ; barre de scènes.
- Les gestes sont écrits comme fonctions pures (entrée souris → opération) pour
  les tester sans fenêtre.

## Choix à ma charge (marqués, modifiables)

- Les noms d'outils et de panneaux sont en français ; les touches suivent
  l'Illustrator anglais (`V`, `A`, `P`).
- `lyon` et `kurbo` plutôt qu'un code maison.
- Fondu de scène à 0,5 s par défaut.
- Les touches `1` à `9` rappellent les scènes.
- Pas de texte vectoriel converti en contours dans cette conception.

## Points ouverts

- Commits : la clé de signature n'est pas disponible. Le chantier ne peut pas
  suivre la règle « petits commits » tant que ce n'est pas réglé.
- Le ticket 115 n'est pas commité ; le chantier vectoriel doit partir d'une
  branche propre (ticket suivant).
- Texte : un fond peut-il être du texte animé ? À décider avec l'étape 6.
