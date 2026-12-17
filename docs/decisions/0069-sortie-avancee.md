# 0069 – Sortie avancée

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

La barre du haut de la fenêtre Sortie avancée alignait une vingtaine de commandes à la suite, sur une seule ligne qui se coupait n'importe où : liste d'écrans, ajout, import, export, nom, taille, écran du système, quatre cases, suppression, simulation, recouvrement, gamma, répartition. Les boutons des découpes utilisaient des signes (⬆ ⬇ ×) d'une autre famille que le reste.

## Décision

Trois rangées dans la barre :
1. **Les écrans** en pastilles (une par écran, l'actif allumé), le « + » d'ajout, et à droite Importer / Exporter.
2. **L'écran choisi** : nom, taille, écran du système, puis les options en pastilles à bascule (Miroir H, Miroir V, Syphon ou Spout, Mire) ; la corbeille à droite.
3. **Plusieurs écrans** : Simulation, recouvrement, gamma (pendant la simulation), Répartir.

Les pastilles sont celles des Réglages de la scène (`choice`, `toggle`). Les boutons des découpes (ajouter, monter, descendre, supprimer) prennent les icônes du reste de l'interface. Rien ne change dans le modèle ni dans les actions.

## Reporté

Panneau gauche des découpes (entrées, coins, déformation, fondu), lecture à l'œil de l'onglet Lumière (DMX).
