# 0067 – Menu du haut

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Le menu comptait Fichier, Édition (annuler, rétablir seulement), Scène, Sortie, Contrôle, Audio, Aide. Les commandes de dessin (copier, grouper, ordre, verrou, zoom) n'existaient qu'au clavier, donc introuvables ; « Réglages… » et les entrées d'Aide laissaient le menu ouvert ; le mode clair vivait dans Fichier ; rien ne disait si une sortie était ouverte.

## Décision

- **Édition** : annuler, rétablir, couper, copier, coller, coller devant, coller derrière, supprimer, tout sélectionner.
- **Objet** (nouveau) : grouper, dégrouper, verrouiller, tout déverrouiller, masquer, tout afficher, ordre (premier plan, avancer, reculer, arrière-plan).
- **Affichage** (nouveau) : zoom avant, arrière, ajuster, taille réelle, mode clair (sorti de Fichier).
- Chaque commande de dessin envoie **la même touche** que le clavier au plan de travail (`ControlPanel::menu_keys`, lues par `vector_keys`) : un seul comportement, même annulation, même raccourci affiché. Les entrées sont grisées quand elles ne servent à rien (rien de sélectionné, rien à coller, pas de groupe).
- Les entrées d'action ferment le menu (Réglages…, Raccourcis clavier, À propos).
- À droite de la barre : le nom du projet avec un point orange tant qu'il porte des modifications non enregistrées, et l'état de la sortie (ouverte sur n écrans, publiée, fermée).
- Code des trois menus dans `menus.rs`.

## Reporté

Menu Scène avec nouvelle, copie et suppression (elles passent par la barre de scènes, qui tient son propre historique) ; touches rappelées en symboles (⌘) plutôt qu'en `Cmd+` ; bouton d'ouverture de sortie dans la barre.
