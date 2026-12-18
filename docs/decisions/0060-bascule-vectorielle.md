# 0060 – Bascule vers le mode vectoriel, projets au format 2

- Date : 2026-12-16
- Statut : Acceptée

## Contexte

Les étapes 1 à 8 ont construit le mode vectoriel à côté de la grille de clips (colonnes, couches, fondu A/B). L'étape 9 fait de la scène vectorielle le seul mode de travail visible, comme demandé : « remplace tout d'un coup et fais en sorte que le logiciel fonctionne ».

## Décision

- **Format de projet 2.** `FORMAT_VERSION` passe à 2 et `OLDEST_PROJECT_VERSION` vaut 2. Un projet d'une version plus ancienne est refusé avec `ProjectError::BeforeVectors` : le message dit qu'il date d'avant le mode vectoriel, qu'il faut le recréer, et que les fichiers vidéo ne sont pas touchés. Aucune conversion. Les fichiers de scène (`.prism-scene`) restent lisibles en version 1.
- **Interface vectorielle seule.** Disparaissent de la fenêtre de contrôle : grille de clips, banque, navigateur de médias, inspecteur de clips, crossfader A/B et transitions de clips, éditeur nodal, éditeur de points clés (Timeline), bibliothèque de préréglages, menu Affichage, indicateur de mode et touche pour revenir à la grille. Restent : menus Fichier, Édition, Scène, Sortie, Contrôle, Audio, Aide ; l'éditeur vectoriel ; les macros ; la barre de scènes ; le tempo, le tap et le resync ; le journal d'état. Dépendance `egui-snarl` retirée.
- **Réglages de scène.** « Scène > Réglages… » modifie nom, taille et cadence de la scène courante (un seul pas d'annulation).
- **Médias.** Déposer ou importer vidéos, images et dossiers de séquence ajoute un rectangle de la taille du dessin par média, rempli avec ce média (`Paint::Source`), dans la scène courante. En ligne de commande, `prism a.mov b.mov` crée une scène par fichier.
- **Touches.** Chiffres `1`–`9` : rappel d'une scène (aussi dans la fenêtre de sortie). `T` et `R` (tap, resync) et `F`/`Échap` (sortie) restent dans la fenêtre de sortie. L'aide liste les touches de l'éditeur.
- **Repères du timecode.** Un repère vise une scène ; un repère d'ancien projet (colonne, couche) est affiché comme tel et n'agit plus. Un nouveau repère vise la première scène.
- **Projet neuf.** Une scène « Scène 1 » est créée au premier affichage sans compter comme modification (`Document::set_first_scenes`).

## Reporté (dit sans fard)

- Le **modèle de grille** reste dans `core` et dans le moteur (composition, couches, clips, colonnes, crossfader, API de clips de `Document`, préréglages, `Command::PreviewSlot`, flux de clips). Il n'est plus atteignable depuis l'interface. Le retirer demande un ticket de refonte du moteur à part.
- **Timeline à points clés, éditeur nodal, préréglages** : retirés de l'interface faute d'adaptation aux scènes ; à reprendre avec des cibles vectorielles. Les fonds « patch » ne peuvent plus être créés depuis l'interface.
- Effets au niveau d'un élément, vignettes de scènes, sélection par Maj dans le panneau Calques, masque de découpe par clip.
- Règles, repères, grille d'alignement et mode contour.

## Conséquences

Un projet des versions précédentes ne s'ouvre plus ; c'est voulu. Le code de grille restant dans `core` et le moteur est du poids mort testé mais inatteignable ; il est listé ci-dessus pour ne pas être oublié.
