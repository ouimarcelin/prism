# Menu du haut

## Prompt

« Menu du haut. »

## Plan

1. Lire `menu_bar`. 2. Ajouter Édition complète, Objet, Affichage, branchés sur les touches du plan de travail. 3. Fermer les entrées d'action. 4. État de la sortie et nom du projet à droite. 5. Tests par clic sur le texte, capture, ADR 0067.

## Résultat

ADR 0067. `menus.rs` (nouveau). Deux tests d'intégration : Édition > Tout sélectionner puis Objet > Grouper, puis annuler ; Grouper sans sélection ne fait rien. fmt, clippy, tests OK ; capture du menu Objet vérifiée.

## Problèmes

- Les entrées des menus passent par une file de touches (`menu_keys`) : l'effet arrive à l'image suivante.
- Le menu Scène n'a pas reçu de commandes de scènes (voir l'ADR).
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
