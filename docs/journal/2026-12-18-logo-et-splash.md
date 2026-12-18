# Nouveau logo et écran de démarrage

## Prompt

« Voici le nouveau logo de Prism et son nouveau splash screen, intègre-les puis mets à jour le logiciel dans une version compilée. On le pousse juste après ça. »

## Plan

Copier les deux SVG dans `assets/`, régénérer l'icône, remplacer l'animation de démarrage, passer la version à 1.0.0, construire `Prism.app`, pousser la branche.

## Résultat

ADR 0078. Tests de l'animation (grandit puis reste, fondu), fmt, clippy, tests et clean-room OK. Image de démarrage et icône vérifiées en PNG.

## Problèmes

- Le nouvel écran de démarrage écrit « solfware » au lieu de « software » : le dessin n'est pas modifié, à corriger par l'auteur.
- L'ancienne animation de dépliage est retirée.
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
