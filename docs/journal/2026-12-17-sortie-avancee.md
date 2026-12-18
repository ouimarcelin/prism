# Sortie avancée

## Prompt

« Sortie avancée. »

## Plan

1. Lire `stage.rs`. 2. Barre en trois rangées, pastilles, icônes. 3. Test par clic, capture, ADR 0069.

## Résultat

ADR 0069. Test d'intégration `tests/stage.rs` (choisir un écran, basculer son miroir sans toucher l'autre). fmt, clippy, tests OK ; capture vérifiée.

## Problèmes

- Le panneau des découpes à gauche reste dans son état d'avant, hors icônes.
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
