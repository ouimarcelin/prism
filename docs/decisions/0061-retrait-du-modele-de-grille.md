# 0061 – Retrait du modèle de grille, projets au format 3

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

L'ADR 0060 a rendu le modèle de grille (colonnes, couches, clips, crossfader) inatteignable depuis l'interface mais l'a laissé dans `core`, `render`, `engine`, `control` et `ui`. La demande « Retirer la grille » le supprime du code.

## Décision

- **`core`** : `Composition` ne garde que le nom, la résolution, la cadence, le tempo, les effets (utilisés seulement quand aucune scène n'est montrée), les mappings, la scène physique (`stage`), l'éclairage et la timeline de repères. Disparaissent `Clip`, `Slot`, `Layer`, `Group`, `Column`, `Crossfader`, les préréglages et les identifiants associés. `BlendMode` vit dans `blend.rs`.
- **Format 3.** `FORMAT_VERSION` vaut 3, `OLDEST_PROJECT_VERSION` reste 2 : un projet v2 s'ouvre, ses champs de grille sont ignorés et disparaissent à l'enregistrement suivant. Avant la v2, refus (`ProjectError::BeforeVectors`).
- **Cibles de contrôle.** `ControlTarget` : `Scene`, `EffectParam`, `EffectBypass`, `Tap`, `Resync`. `EffectOwner` : `Composition`. `CueTarget` : `Scene`. Les mappings et repères d'anciennes cibles sont abandonnés en silence à la lecture. OSC : `/prism/scene/<n>`, `/prism/tap`, `/prism/resync`, retour `/prism/tempo`. L'API réseau publie le tempo et les noms des scènes.
- **Moteur.** `Command` : `SetComposition`, `SetScenes`, `ShowScene`, `AddOutput`, `RemoveOutput`, `Tap`, `Resync`. Plus de compositeur de couches, d'aperçus de cases, de lecture avec saut ou de timecode par clip. Le moteur dessine toujours via le rendu vectoriel ; sans scène montrée, la cible est vidée. Le statut expose `late_frames` et `source_problems` (média introuvable, caméra, Syphon, NDI absents) à la place de l'état par couche.
- **Interface.** Médias manquants relocalisés par chemin dans les scènes (`Document::relink`, un pas d'annulation). Plus de sélection de case ni d'import vers une grille.

## Reporté

- Le **son des médias** dans les scènes n'est pas branché : mixeur et `Command::SetSound` retirés ; `prism-audio` reste pour l'analyse des bandes.
- Les **macros de scène** ne sont pas pilotables en MIDI (le mapping agit sur `composition.effects`).
- Les effets de la composition ne servent plus que sans scène montrée.
- Le compositeur de `render` (transitions) reste, utilisé par les patchs et ses tests.
