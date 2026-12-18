# Nouvelle disposition de la fenêtre de contrôle – conception

- Date : 2026-12-16
- Ticket : 115, branche `feat/115-nouvelle-disposition`
- Statut : approuvée par @ouimarcelin
- Remplace : ADR 0048 (structure de la fenêtre)

## Intention

@ouimarcelin a dessiné un nouveau plan de la fenêtre. Les calques passent en bas, près des doigts ; le rendu (sortie, aperçu) est en haut. Un bandeau de 8 potards rotatifs, les macros, couvre toute la largeur.

## Plan

```
┌──────────────────────────────────────────────────────┐
│ Macros : 8 potards                                   │
├───────────────┬───────────────┬──────────────────────┤
│ Sortie        │ Calque        │ Générateur           │
│               │ (aperçu clip) ├──────────────────────┤
│               │               │ Effet                │
├───────────────┴───────────────┼──────────────────────┤
│ Calques (grille de clips)     │ Paramètre            │
└───────────────────────────────┴──────────────────────┘
```

## Objectifs

- Redécouper la fenêtre selon le plan, sur le moteur de volets existant (`new_child`, contenu coupé au bord, séparations tirables, tailles en parts de fenêtre).
- Les macros sont les 8 curseurs du tableau de bord du clip (`DASHBOARD_SIZE = 8`), montrés en potards.

## Non-objectifs

- Pas de macros globales : elles restent par clip, comme les données actuelles. Un modèle global serait un autre ticket.
- Pas de dock libre (type `egui_dock`) ni de volets déplaçables.
- Le contenu des volets ne change pas, sauf ce qui est dit plus bas.

## Décisions

- **Bandeau** : 8 potards. Tirer vers le haut ou le bas change la valeur ; Alt affine ; double-clic remet à zéro. Chaque potard affiche son numéro et sa valeur 0–1. Ils pilotent les curseurs du clip sélectionné ; sans clip sélectionné, ils sont grisés. Le clic droit d'apprentissage MIDI reste (`learn.cover`, cible `ControlTarget::Dashboard`).
- **Section « Tableau de bord »** : retirée des réglages du clip, les potards la remplacent.
- **Menu « — » d'un réglage d'effet** : les choix « Curseur 1 à 8 » deviennent « Macro 1 à 8 ». Les données et les noms de fichier ne changent pas : les projets enregistrés s'ouvrent comme avant.
- **Milieu** : Sortie, Calque (aperçu du clip sélectionné, `Command::PreviewSlot`), puis Générateur au-dessus d'Effet. La banque est coupée en deux volets : les onglets Effets et Générateurs disparaissent, la recherche et les familles sont dans chacun. Glisser-déposer inchangé.
- **Bas** : Calques en large ; « Paramètre » à droite, avec les réglages (groupe, couche, clip) puis les effets de la sélection, empilés dans un seul défilement.
- **Tailles** : `Layout` est remplacé. Parts de fenêtre pour la hauteur du bandeau, la hauteur de la rangée du haut, les trois largeurs du haut (sortie, calque, colonne de droite), la part de Générateur dans la colonne de droite, et la largeur de « Paramètre ». Les anciennes valeurs enregistrées sont ignorées (`#[serde(default)]`), les valeurs par défaut s'appliquent.
- **Documentation** : ADR 0052 (remplace 0048), journal, `CHANGELOG.md`.

## Approches

1. **Redécouper l'existant** (choisie) : même moteur de volets, nouveau `Layout`, nouveau widget potard (`knob.rs`). Petit, testable, garde le glisser des séparations.
2. Dock libre avec `egui_dock` : volets déplaçables par l'utilisateur. Ne sert pas un plan fixe, ajoute une dépendance et des états à sauvegarder. Écartée.
3. Un seul ticket avec macros globales : modèle dans `core`, moteur, migration des projets. Plus risqué, sans demande derrière. Écartée.

## Laissé au réalisateur

- Taille et dessin exacts des potards (arc d'accent, repère, police), dans le thème existant.
- Valeurs par défaut des parts de `Layout`.
- Taille minimale des volets avant que le contenu coupé au bord devienne illisible.
