# 0078 – Nouveau logo et écran de démarrage

- Date : 2026-12-18
- Statut : Acceptée

## Contexte

L'auteur de Prism a dessiné un nouveau logo et un nouvel écran de démarrage, qui porte le numéro de version 1.0.0. L'animation précédente (une grille carrée qui se déplie) reposait sur les sommets de l'ancien dessin et n'a plus de sens avec le nouveau.

## Décision

- `assets/logo.svg` (le logo tel que dessiné) et `assets/splash.svg` (le nouvel écran).
- `assets/icon-1024.png` est rendu du logo avec la marge habituelle des icônes macOS (le dessin occupe 824 px sur 1024), comme l'icône précédente.
- L'écran de démarrage apparaît en fondu et grandit de 94 % à 100 % en 0,7 s, reste, puis s'efface quand la fenêtre principale est prête (2 s au moins). L'image est lue une fois, plus à chaque image.
- La version du projet passe de 0.0.0 à **1.0.0**, celle que l'écran de démarrage affiche.
