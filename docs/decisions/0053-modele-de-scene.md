# 0053 – Modèle de scènes vectorielles

- Date : 2026-12-16
- Statut : Acceptée

## Contexte

@ouimarcelin veut que Prism devienne un outil de dessin vectoriel animé, avec l'expérience d'Illustrator pour le tracé et des calques à la Photoshop. La grille de clips (couches × colonnes) est remplacée par des **scènes**, chacune un dessin complet ; un tracé porte son fond et son contour, pris chacun sur une source animée ; les tracés se groupent ; un calque a plusieurs fonds (états) qu'on déclenche en direct. Conception : `docs/superpowers/specs/2026-12-16-vectoriel-design.md`.

## Décision

Un nouveau module `prism_core::vector`, à côté de `Composition` jusqu'à la dernière étape :

- **`Scene`** : nom, résolution, cadence, 8 macros, effets, durée de fondu (500 ms par défaut), arbre d'éléments. Les identifiants d'éléments sont croissants et jamais réutilisés. Un fichier qui les répète, qui contient un tracé de moins de deux points ou une coordonnée non finie est refusé au chargement.
- **`Item`** : un tracé (`Shape`, points d'ancrage à poignées de Bézier absolues) ou un groupe (`Group`, avec masque d'écrêtage optionnel). Chaque élément a visibilité, verrou, opacité, fusion, transformation 2D, apparence et effets.
- **`Appearance`** : liste d'**états** jamais vide et état actif toujours valide. Chaque `State` porte un fond et un contour (`Paint` : couleur, dégradé ou source animée). Le style du trait (largeur, extrémités, jonctions, pointillés) est commun aux états.
- **Opérations** : `group` place le groupe à la place de l'élément le plus en avant (les éléments doivent avoir le même parent) ; `ungroup` rend les enfants à la place du groupe ; `move_item` avance ou recule parmi les frères ; `bounds_of` unit les boîtes des enfants, transformations comprises.
- **Fichier** : `Project.scenes`, absent du JSON tant qu'il est vide ; les chemins de médias des fonds suivent la règle des clips (relatifs dans le dossier du projet).
- **Géométrie** : `kurbo` 0.13 (MIT/Apache-2.0) pour les boîtes englobantes ; `lyon` viendra avec le rendu.

## Options écartées

- Réutiliser `Layer` et `Clip` : leur modèle est une grille, pas un arbre de formes.
- Partager les tracés entre scènes : l'utilisateur veut un dessin complet par scène.
- Un fond et un contour communs à tous les états : trop pauvre pour des états qui changent de contenu.

## Conséquences

- La grille, les colonnes, le crossfader et les clips restent compilables jusqu'à l'étape 9, qui les supprime et passe la version du fichier pour refuser les anciens projets.
- Aucun effet visible dans l'application à ce stade : le rendu et les outils arrivent aux étapes suivantes.
