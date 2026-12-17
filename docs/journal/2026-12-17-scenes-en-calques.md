# Les scènes comme des calques

## Prompt

« Fais en sorte que les scènes fonctionnent aussi comme un système de calque, c'est-à-dire pouvoir les mettre les unes à côté des autres mais aussi les unes sur les autres, avec système de transparence, fusion, écrêtage. »

## Plan

Réglages de calque par scène, dessin de chaque scène dans son image, mélange par le compositeur existant, écrêtage par une passe à part, ensemble de scènes affichées piloté par l'interface.

## Résultat

ADR 0076. Tests : réglages enregistrés et anciens fichiers (core), six tests moteur sur GPU (côte à côte, opacité, fusion Addition, écrêtage, une scène seule avec réglages, indices ignorés), œil et échange de scène dans l'ensemble (ui). fmt, clippy, tests, clean-room OK. Capture vérifiée : barre avec une scène empilée et le menu du calque.

## Problèmes

- Écrêtage : l'opacité de la scène de base n'entre pas dans le masque (un seul masque par passe, sans paramètre).
- Les macros des fonds suivent la scène la plus en avant.
- Non vérifié à l'œil dans l'application : le rendu côte à côte et l'empilement avec effets de scène (les tests moteur couvrent les couleurs, pas les effets).
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
