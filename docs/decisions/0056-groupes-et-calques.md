# 0056 – Groupes, ordre et panneau Calques

- Date : 2026-12-16
- Statut : Acceptée

## Contexte

Les tracés se groupent comme dans Illustrator, et le panneau Calques se lit comme celui de Photoshop : un arbre, l'avant en haut, œil, cadenas, nom, opacité, mode de fusion. Voir ADR 0055 pour l'éditeur.

## Décision

- **Clavier** : `Cmd+G` groupe la sélection (des éléments d'un même parent), `Maj+Cmd+G` dissout les groupes sélectionnés et garde leurs membres sélectionnés. `Cmd+]` et `Cmd+[` avancent et reculent d'un cran, avec `Maj` jusqu'au premier ou dernier plan. `Cmd+2` verrouille, `Alt+Cmd+2` déverrouille tout et sélectionne ce qui l'était ; `Cmd+3` masque, `Alt+Cmd+3` réaffiche tout. `Cmd+C`, `X`, `V`, `F`, `B` : copier, couper, coller, coller devant, coller derrière.
- **Isolation** : un double-clic sur un groupe y entre (le contexte de l'éditeur devient ce groupe : on ne choisit plus que ses membres). `Échap` en sort d'un niveau et sélectionne le groupe. `Échap` termine d'abord un tracé de plume en cours.
- **Copier-coller** : la presse-papiers est interne à l'éditeur (éléments clonés avec de nouveaux identifiants à chaque collage). Pas d'échange avec le système.
- **Panneau Calques** (`vector/layers.rs`) : lignes de l'avant vers l'arrière ; œil et cadenas dessinés (pas de glyphes de police), `Alt+clic` sur l'œil isole l'élément parmi ses voisins (et réaffiche tout au second clic) ; double-clic sur le nom pour renommer ; glisser-déposer pour réordonner, entrer dans un groupe (milieu de la ligne) ou en sortir (haut ou bas d'une ligne d'un autre niveau). Opacité et mode de fusion de la sélection en bas.
- **Cœur** : `Scene::reparent` (déplace un élément vers un parent à une position, refuse les cycles et les parents qui ne sont pas des groupes) et `Scene::all_ids`.
- Chaque action du panneau est un pas d'annulation, comme les gestes.

## Reporté

Sélection par plage avec `Maj` dans le panneau, masques d'écrêtage (`clip` existe dans le modèle, pas d'interface), calques de réglage.

## Conséquences

Le rendu respecte déjà visibilité, opacité, fusion et groupes (étape 2). Les fonds animés des groupes arrivent à l'étape 6.
