# 0052 – Nouvelle disposition de la fenêtre et macros en potards

- Date : 2026-12-16
- Statut : Acceptée (remplace [0048](0048-structure-de-la-fenetre.md))

## Contexte

@ouimarcelin a donné un nouveau plan de la fenêtre : un bandeau de macros en haut ; au milieu la sortie, le calque et, à droite, les générateurs au-dessus des effets ; en bas les calques et les paramètres. Les macros sont les curseurs du tableau de bord du clip, montrés en potards. Choix faits avec lui : les macros restent par clip ; « Paramètre » empile les réglages puis les effets de la sélection.

## Décision

- **Sept volets** dessinés chacun dans une zone fixe (`pane`, contenu coupé au bord). Leur géométrie est calculée par `arrange` (`crates/ui/src/arrangement.rs`), une fonction pure : le bandeau en haut ; puis Sortie, Calque et la colonne de droite (Générateur au-dessus d'Effet) ; puis Calques et Paramètre. La colonne de droite a la même largeur dans les deux rangées, une seule séparation la porte.
- **`Layout`** devient : `macros` (part de la hauteur), `top` (part de la hauteur restante), `widths` (sortie, calque, colonne de droite), `generators` (part de la colonne de droite). Les anciennes valeurs enregistrées (`layers`, `columns`, `output`) sont ignorées : les valeurs par défaut s'appliquent. Aucun volet ne passe sous `PANE_MIN` (120 points), le bandeau sous 84 points, tant que la fenêtre le permet.
- **Macros** : les 8 curseurs du tableau de bord du clip sélectionné (`Clip::dashboard`, `ControlTarget::Dashboard`), dessinés en potards (`knob.rs`) dans le bandeau (`macros.rs`). Glisser vers le haut ou le bas sur 150 points, Alt pour affiner (÷ 10), double-clic pour revenir à zéro, flèches et molette par centièmes. Grisés sans clip. L'apprentissage MIDI reste (clic droit en mode apprentissage). Le format de projet ne change pas ; seuls les textes passent de « Curseur n » à « Macro n » (menu « — » d'un réglage, noms des commandes apprises). La section « Tableau de bord » des réglages disparaît.
- **Banque** coupée en deux volets, Générateur et Effet, chacun avec sa recherche et ses familles (`BankKind`, `filtered`). Glisser-déposer et double-clic inchangés.
- **Paramètre** : réglages (groupe, couche, clip) puis « Effets de la sélection », dans un seul défilement (`settings_body`, `effects_body`).
- **Calque** : l'aperçu du clip sélectionné (ex-« Aperçu ») ; **Sortie** : l'image du programme (ex-« Programme »).

## Conséquences

- Les tailles de volets enregistrées avant cette version sont perdues (une fois).
- Les deux banques tournent en permanence, comme l'unique banque avant elle (aperçus animés).
- Des macros globales (un jeu de huit pour tout le projet) demanderaient un autre modèle de données : hors de ce ticket.
