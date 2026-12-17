# 0062 – Refonte graphique : icônes, contrastes, états vides

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Audit de la fenêtre par capture : boutons d'outils réduits à une lettre, potards avec la valeur par-dessus l'arc, boutons de la barre de scènes en caractères de police (⧉ ◀ ▶), texte tertiaire à 3,6:1 (sous les 4,5:1 de WCAG AA), aucune indication sur une scène vide, texte d'état à 9 pt.

## Décision

- **Icônes dessinées au peintre** (grille 16 × 16, `vector/icons.rs`) : sans police d'icônes, nettes à toute échelle, couleur du thème. Outils groupés par séparateurs (sélection, plume, formes, vue). Boutons d'actions de la barre de scènes sur le même principe.
- **Contraste** : `text_tertiary` 0xa3a3a3 (sombre), textes du mode clair assombris ; un test impose 4,5:1 pour les trois textes sur les trois fonds, en sombre et en clair.
- **Potards** : plus de valeur au centre ; l'aiguille part du centre ; la valeur remplace l'étiquette pendant le geste.
- **Plan de travail** : message d'aide quand la scène est vide ; taille, cadence et zoom en bas à gauche.
- **Focus** visible (anneau accent) et nom accessible sur les boutons dessinés à la main.
- Texte « petit » : 10 pt.
- Les **sliders** ne changent pas (demande de l'utilisateur).

## Reporté

Le texte blanc sur l'accent (3,5:1) reste, pour ne pas modifier le bleu des sliders. Hiérarchie du panneau de droite, tailles de fenêtre minimales, mode clair non revus visuellement.
