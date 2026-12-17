# Réglages de la scène

## Prompt

« Réglages de la scène. »

## Plan

1. Lire la fenêtre. 2. Extraire dans `scene_settings.rs`. 3. Formats nommés, proportions verrouillables, cadence, fondu, application à toutes les scènes. 4. Tests, capture, ADR 0068.

## Résultat

ADR 0068. Trois tests unitaires (proportion, calcul de l'autre côté avec bornes, application à toutes). fmt, clippy, tests OK ; capture vérifiée.

## Problèmes

- Pas de test d'intégration par clic sur les pastilles : couverts par la logique pure.
- Empreinte de la transcription : à reporter après `scripts/archive-session.sh`.
