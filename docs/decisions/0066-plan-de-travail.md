# 0066 – Plan de travail

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Une scène vide affichait au milieu du plan « Scène vide, Dessinez avec la plume (P)… ou déposez une vidéo ». L'utilisateur veut un plan nu. Le fond, la planche et son cadre utilisaient des gris codés en dur, le zoom ne se réglait qu'au clavier ou à la molette.

## Décision

- Texte central supprimé. L'aide à l'outil reste dans l'état vide du panneau Calques (ADR 0063).
- Couleurs du plan prises à la palette (`canvas`, `border`) : le thème clair est suivi. La planche reste noire (c'est la sortie) avec une ombre douce.
- Taille et cadence du dessin en bas à gauche, sans le zoom.
- Barre de zoom en bas à droite : réduire, zoom actuel (un clic revient à 100 %), agrandir, ajuster à la fenêtre.

## Reporté

Règles et repères, grille d'aimantation, damier sous la transparence, bascule d'aperçu de la sortie.
