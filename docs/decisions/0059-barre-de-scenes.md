# 0059 – Barre de scènes et fondu entre scènes

- Date : 2026-12-16
- Statut : Acceptée

## Contexte

Chaque scène est un dessin complet et indépendant. Le travail vectoriel se passe d'une scène à l'autre en un clic, en direct, sans coupure sèche.

## Décision

- **Barre de scènes** en bas de la fenêtre : un bouton par scène (numéro de 1 à 9 devant le nom), `+` (nouvelle scène vide, même taille et même durée de fondu que la scène courante), `⧉` (copie, placée juste après), `−` (supprime ; la dernière scène reste), `◀ ▶` (ordre), nom et durée du fondu de la scène courante.
- **Rappel** : cliquer ou taper `1`–`9` (sans modificateur, hors champ de texte) montre la scène et la met en édition ; la sélection de la scène quittée est oubliée. Avec Cmd, `1` garde son sens de zoom à 100 %.
- **Fondu** : le moteur garde une copie de la scène quittée et dessine, dans une seule passe, l'ancienne à fond puis la nouvelle par-dessus avec une opacité qui monte de 0 à 1 pendant `transition_ms` de la nouvelle scène. Les sources animées de l'ancienne scène continuent de jouer pendant le fondu. Deux scènes de tailles différentes, ou le passage depuis ou vers la grille, se font en coupure. Une durée de 0 est une coupure.
- **Un seul appel de dessin** : le moteur de rendu écrit ses sommets à la soumission, il ne peut donc pas être appelé deux fois par soumission ; `VectorRenderer::encode_layers` assemble les couches (`Draw::append`, `Draw::fade`) avant d'écrire.
- **Pilotage** : `ControlTarget::Scene { index }` (touche MIDI, mode apprentissage sur les boutons de la barre, OSC `/prism/scene/<n>` compté depuis 1) et `CueTarget::Scene { index }` (repères du timecode). Ils n'agissent qu'en mode vectoriel ; les index se réfèrent à la place dans la barre.
- Les effets de la scène qui arrive s'appliquent à toute l'image pendant le fondu.

## Reporté

- **Vignettes** : un aperçu par bouton demande de relire des images du GPU ; à traiter avec l'aperçu de la sortie.
- **Sélection multiple (Cmd+clic)** : sans usage défini pour l'instant.
- Glisser-déposer des boutons pour réordonner (les flèches suffisent).

## Conséquences

Un index de scène dans un mappage ou un repère change de sens si l'on réordonne ou supprime des scènes : il suit la place, pas la scène. Le fondu garde un cache de maillages partagé entre deux scènes : deux scènes qui portent des identifiants identiques avec des tracés différents (copie modifiée) retessèlent à chaque image pendant le fondu seulement.
