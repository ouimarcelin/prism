# 0070 – Collage et import de dessins vectoriels

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Le presse-papier de Prism ne servait qu'à l'intérieur de l'éditeur. Pire, sur un vrai clavier, egui-winit ne transmet pas Cmd+C, Cmd+X, Cmd+V comme des touches mais comme les événements `Copy`, `Cut` et `Paste` : seul le menu Édition fonctionnait. Aucun fichier vectoriel n'était lu.

## Décision

- **Format : SVG** (spécification ouverte), lu par la crate `usvg` 0.48 sans ses options de texte et de polices (`default-features = false`) : dépendance MIT OR Apache-2.0, pas de code repris. Dans `vector/svg.rs`.
- **Lecture** : chaque `<g>` devient un groupe (nom = `id`, opacité), chaque tracé une forme avec ses points et poignées (courbes quadratiques élevées en cubiques, transformations appliquées), remplissage, dégradé (les arrêts et l'angle ; le radial est approché), contour (épaisseur, bouts, coins, tirets). Le dessin est **centré dans la scène**, et réduit s'il la dépasse.
- **Presse-papier** : `Copy` et `Cut` écrivent un SVG sur le presse-papier du système (les autres logiciels peuvent le coller) ; `Paste` reconnaît ce texte et recolle les éléments d'origine (effets, états, groupes complets, à leur place), sinon lit le SVG reçu et le colle au centre, sélectionné, groupes conservés. Le menu Édition > Coller lit le presse-papier avec `arboard`. Un texte qui n'est pas un dessin ne colle rien.
- **Import de fichier** : Fichier > « Importer un dessin vectoriel… » et glisser-déposer de fichiers `.svg`. Plusieurs éléments au sommet sont groupés sous le nom du fichier.

## Limites connues

- Seul le texte du presse-papier est lu. Les programmes qui y mettent du PDF ou un format propre (Illustrator par défaut, Figma dans son navigateur) ne passent pas ; il faut leur faire copier en SVG, ou exporter un fichier.
- Texte, images intégrées, filtres et masques sont ignorés ; un tracé de plusieurs sous-tracés (trous) devient un groupe de formes, sans trou.
- Les dégradés radiaux sont approchés par des dégradés linéaires.
- Les fichiers `.ai` et PDF ne sont pas lus.
