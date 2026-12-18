# 0058 – États, effets de scène et macros

- Date : 2026-12-16
- Statut : Acceptée

## Contexte

Chaque élément porte plusieurs états (fonds) dont un seul montre ; une scène porte des effets et huit macros. Le rendu vectoriel (ADR 0054, 0057) ne lisait que l'état actif, sans effet ni macro.

## Décision

- **Changement d'état** : le moteur compare l'ancienne et la nouvelle scène à chaque `SetScenes` ; un élément dont l'état actif change (avec le même nombre d'états) se fond depuis l'ancien pendant `transition_ms` de la scène (0 = immédiat). Pendant le fondu, le rendu dessine l'ancien état en plein, puis le nouveau par-dessus, avec une opacité qui monte de 0 à 1 : sans « creux » pour des fonds opaques. Un groupe fait de même avec ses membres, deux fois.
- **Tous les états jouent** : `Scene::sources` compte les sources de tous les états des éléments visibles, pas seulement de l'actif, pour qu'un état déclenché en direct s'affiche sans attendre l'ouverture d'un flux. Le coût suit le nombre de sources, pas celui d'états qui partagent une source.
- **Effets de scène** : la scène est dessinée dans une image intermédiaire, la chaîne d'effets de la scène la traite et le résultat va au programme (même mécanique que les effets de la composition, qu'elle remplace quand une scène est montrée).
- **Macros** : `Scene::macros` (huit valeurs) alimentent les réglages liés des générateurs de fonds et des effets de la scène, comme le tableau de bord d'un clip (`links`). L'interface a huit potards sous le plan de travail, et chaque réglage a un menu pour suivre une macro ou une bande du son. Tourner un potard est un seul pas d'annulation par geste.
- **Interface** : bande d'états sous l'Apparence (un bouton par état, `+` copie l'état affiché, `−` le retire, nom modifiable) ; panneau « Effets de la scène ».

## Reporté

- **Effets sur un élément** : le modèle les porte (`Item::effects`), l'interface ne les propose pas et le rendu les ignore. Ils demandent de dessiner l'élément dans une image à part, de lui appliquer la chaîne (dans `engine`, qui possède le moteur d'effets) puis de la réintégrer : un chantier de rendu en plusieurs passes, à traiter seul.
- Lien d'une macro à un contrôleur MIDI/OSC (étape 8).
- Touches pour déclencher un état (les chiffres sont pris par les scènes).

## Conséquences

Les fondus d'état ne survivent pas à un changement du nombre d'états (ajout, retrait) : l'état change d'un coup.
