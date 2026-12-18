# Nouvelle disposition de la fenêtre – plan d'implémentation

> **Pour les agents :** sous-compétence requise : `superpowers:subagent-driven-development` ou `superpowers:executing-plans`. Les étapes utilisent des cases `- [ ]`.

**But :** redécouper la fenêtre de contrôle selon le plan de @ouimarcelin et montrer les 8 curseurs du tableau de bord du clip en potards (macros) dans un bandeau.

**Architecture :** même moteur de volets (`pane`, `splitter`, `follow_drag` dans `crates/ui/src/panel.rs`), nouveau `Layout`, géométrie calculée par une fonction pure testable. Un widget `Knob` (nouveau fichier) et un bandeau `macros_bar`. La banque se coupe en deux volets, « Paramètre » empile réglages et effets.

**Stack :** Rust 2024, `egui`, crate `prism-ui` (`crates/ui`).

**Spec :** `docs/superpowers/specs/2026-12-16-nouvelle-disposition-design.md`

## Contraintes globales

- Code, identifiants, commentaires en anglais ; docs, journal, messages de commit en français.
- `git commit -s` (DCO), petits commits qui compilent et passent les tests ; branche `feat/115-nouvelle-disposition`, jamais `main`.
- Aucun nom ni élément de marque Resolume dans le code, l'interface, les assets.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `scripts/check-clean-room.sh` passent à la fin de chaque tâche.
- Le moteur de rendu n'est jamais bloqué par l'interface : on ne touche qu'à `crates/ui`.
- Format de projet inchangé : `Clip::dashboard` et `ControlTarget::Dashboard` gardent leurs noms ; seuls les textes de l'interface changent (« Curseur n » → « Macro n »).
- Stager des chemins nommés, jamais `git add -A` (des fichiers de travail traînent dans le dossier).

## Points de vigilance

- Aucun clip sélectionné, ou case vide : les 8 potards sont grisés et ne changent rien (test dans la tâche 3).
- Fenêtre très petite : aucun volet ne passe sous `PANE_MIN` et les rectangles ne se chevauchent pas, même avec des parts enregistrées absurdes (test dans la tâche 1).
- Ancien fichier de préférences (champs `layers`, `columns`, `output`) : s'ouvre sans erreur, tailles par défaut (test dans la tâche 1).
- Clic droit sur un potard : l'apprentissage MIDI de `ControlTarget::Dashboard` marche encore (test dans la tâche 3).
- Un clip de type caméra ou patch a lui aussi un tableau de bord : ses potards fonctionnent (test dans la tâche 3).

## Plan des fichiers

- `crates/ui/src/preferences.rs` : nouveau `Layout`.
- `crates/ui/src/arrangement.rs` (nouveau) : `Rects` et `arrange`, géométrie pure.
- `crates/ui/src/knob.rs` (nouveau) : widget `Knob`.
- `crates/ui/src/macros.rs` (nouveau) : `ControlPanel::macros_bar`.
- `crates/ui/src/bank.rs` : deux banques.
- `crates/ui/src/inspector.rs`, `crates/ui/src/effects.rs` : « Paramètre » empilé, section « Tableau de bord » retirée, menu « Macro n ».
- `crates/ui/src/panel.rs` : `panes` utilise `arrange`.
- `crates/ui/src/lib.rs` : déclare les nouveaux modules.
- `docs/decisions/0052-nouvelle-disposition.md`, `docs/decisions/0048-structure-de-la-fenetre.md` (statut), `docs/journal/2026-12-16-115.md`, `CHANGELOG.md`.

---

### Tâche 1 : `Layout` et géométrie pure

**Fichiers :**
- Modifier : `crates/ui/src/preferences.rs`, `crates/ui/src/lib.rs`
- Créer : `crates/ui/src/arrangement.rs`

**Interfaces :**
- Produit, dans `preferences.rs` :
  `pub struct Layout { pub macros: f32, pub top: f32, pub widths: [f32; 3], pub generators: f32 }`
  - `macros` : part de la hauteur de la fenêtre pour le bandeau.
  - `top` : part de la hauteur restante pour la rangée Sortie / Calque / colonne de droite.
  - `widths` : parts de la largeur pour Sortie, Calque, colonne de droite. La largeur de la colonne de droite est aussi celle de « Paramètre » (une seule séparation verticale à droite, alignée sur les deux rangées).
  - `generators` : part de la colonne de droite du haut pour Générateur, sur Effet.
  - Défauts : `macros 0.12`, `top 0.5`, `widths [0.3, 0.4, 0.3]`, `generators 0.5`.
- Produit, dans `arrangement.rs` :
  `pub(crate) struct Rects { pub macros: Rect, pub output: Rect, pub layer: Rect, pub generator: Rect, pub effect: Rect, pub layers: Rect, pub parameter: Rect }`
  `pub(crate) fn arrange(area: Rect, layout: &Layout, min: f32) -> Rects`
- Consommé par la tâche 5.

- [ ] **Étape 1 : tests de `arrange`** dans `arrangement.rs` : `rects_tile_the_area` (union des 7 rectangles = `area`, aucune paire ne se chevauche, avec la disposition par défaut sur 1600×900), `panes_never_shrink_below_min` (parts `0.0` et `1.0`, fenêtre 700×500 : chaque rectangle fait au moins `min` en largeur et en hauteur, tant que la fenêtre le permet), `layer_row_and_layers_share_the_right_edge` (`layer.right() == generator.left()` et `layers.right() == parameter.left()` et ces deux x sont égaux).
- [ ] **Étape 2 : tests de `Layout`** dans `preferences.rs` : `old_layout_file_falls_back_to_default` (désérialiser `{"layers":0.4,"columns":[0.2,0.2,0.3,0.3],"output":0.6}` donne `Layout::default()`, sans erreur), `layout_round_trips`.
- [ ] **Étape 3 : lancer** `cargo test -p prism-ui arrangement preferences` ; attendu : échec de compilation (types absents).
- [ ] **Étape 4 : remplacer `Layout`** dans `preferences.rs` par la forme ci-dessus (`#[serde(default)]` conservé, rustdoc en anglais). Les anciens champs disparaissent ; `serde` ignore les clés inconnues, donc l'ancien fichier se lit.
- [ ] **Étape 5 : écrire `arrange`.** Hauteurs : bandeau, puis rangée du haut, puis le reste en bas. Largeurs : normaliser `widths` par leur somme. Appliquer `min` en dernier, en donnant la priorité à la rangée du bas ; si la fenêtre est trop petite pour tout, répartir à parts égales plutôt que de produire un rectangle négatif.
- [ ] **Étape 6 : déclarer** `mod arrangement;` dans `lib.rs`. Faire compiler `panel.rs` avec une adaptation minimale (les anciens usages de `layout.layers/columns/output` sont remplacés à la tâche 5 ; en attendant, utiliser les nouveaux champs sans changer le rendu n'est pas demandé : si la compilation exige un état intermédiaire, fusionner les tâches 1 et 5 dans un seul commit).
- [ ] **Étape 7 : vérifier** `cargo test -p prism-ui` : tout passe. Commit : `feat: nouvelle forme de Layout et géométrie des volets`.

### Tâche 2 : widget `Knob`

**Fichiers :**
- Créer : `crates/ui/src/knob.rs`
- Modifier : `crates/ui/src/lib.rs`

**Interfaces :**
- Produit :
  `pub(crate) struct Knob<'a> { … }`
  `Knob::new(value: &'a mut f32) -> Self` (valeur dans `0.0..=1.0`)
  `.label(impl Into<String>) -> Self` (numéro affiché sous le potard)
  `Knob::ui` via `impl Widget` : renvoie la `Response` du potard.
  `pub(crate) fn drag_value(start: f32, dy: f32, fine: bool) -> f32` : valeur après un glisser de `dy` points vers le bas (positif = bas ; monter augmente la valeur) ; `fine` divise la vitesse par 10 ; résultat borné à `0.0..=1.0`.
  `pub(crate) const DRAG_SPAN: f32 = 150.0` : points de glisser pour couvrir toute la plage.
- Consommé par la tâche 3.

- [ ] **Étape 1 : tests de `drag_value`** : `drag_up_raises_value` (`drag_value(0.5, -75.0, false) == 1.0`), `drag_down_lowers_value` (`drag_value(0.5, 75.0, false) == 0.0`), `fine_drag_is_ten_times_slower` (`drag_value(0.5, -15.0, true) ≈ 0.51`), `value_is_clamped` (`drag_value(0.9, -300.0, false) == 1.0`), `nan_offset_keeps_start` (`dy = NAN` rend `start`).
- [ ] **Étape 2 : lancer** `cargo test -p prism-ui knob` ; attendu : échec (fonction absente).
- [ ] **Étape 3 : écrire `drag_value`**, puis le widget. Dessin : un arc de fond et un arc d'accent (`theme::palette(ui).brand`) de 270°, un repère à l'angle de la valeur, la valeur 0.00–1.00 au centre, l'étiquette dessous. Grisé quand `ui.is_enabled()` est faux. Glisser : suivre le pointeur depuis la pression avec `follow_drag` et `drag_offset` (`crates/ui/src/panel.rs`, à rendre `pub(crate)` s'ils ne le sont pas déjà) ; Alt maintenu → `fine`. Double-clic : valeur `0.0`. Molette et flèches : pas de `0.01`, comme `slider.rs`. `widget_info` avec le libellé et la valeur, pour l'accessibilité.
- [ ] **Étape 4 : vérifier** `cargo test -p prism-ui knob` passe ; `cargo clippy -p prism-ui -- -D warnings` sans avertissement. Commit : `feat: widget potard`.

### Tâche 3 : bandeau des macros

**Fichiers :**
- Créer : `crates/ui/src/macros.rs`
- Modifier : `crates/ui/src/effects.rs`, `crates/ui/src/inspector.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/labels.rs`

**Interfaces :**
- Consomme : `Knob` (tâche 2), `ControlPanel::selected: Option<Slot>`, `Clip::dashboard: [Unit; DASHBOARD_SIZE]`, `Learn::cover(ui, rect, ControlTarget)`.
- Produit : `impl ControlPanel { pub(crate) fn macros_bar(&mut self, ui: &mut egui::Ui) }`. Appelée par la tâche 5.
- `pub(crate) fn macro_label(index: usize) -> String` dans `macros.rs` : `"Macro {index + 1}"`. Utilisée par le menu « — » de `effects.rs` et par `labels.rs`.

- [ ] **Étape 1 : tests** dans `macros.rs` (avec un `ControlPanel` et un `Document` de test, comme les tests de `panel.rs`) :
  - `macro_label_is_one_based` : `macro_label(0) == "Macro 1"`, `macro_label(7) == "Macro 8"`.
  - `knobs_are_disabled_without_a_clip` : sans sélection puis avec une case vide sélectionnée, `macros_bar` ne change aucune valeur et ne produit aucune action.
  - `knob_writes_the_dashboard_of_the_selected_clip` : clip sélectionné, simuler une valeur 0.75 sur le potard 3 (fonction interne `set_macro(&mut self, slot, index, value)`), `clip.dashboard[2].get() == 0.75`, les autres inchangés.
  - `macros_follow_the_selection` : changer de clip sélectionné change les valeurs lues.
  - `generator_and_patch_clips_have_macros` : la même écriture marche sur un clip généré et sur un clip patch.
  - `learn_target_is_dashboard_slider` : la cible d'apprentissage du potard `i` du slot `s` est `ControlTarget::Dashboard { slot: s, slider: i }`.
- [ ] **Étape 2 : lancer** `cargo test -p prism-ui macros` ; attendu : échec (module absent).
- [ ] **Étape 3 : écrire `macros_bar`** : titre « Macros » à gauche, 8 `Knob` en ligne, étiquettes `1`…`8`, `learn.cover` sur chaque potard avec `ControlTarget::Dashboard { slot, slider }`. Valeurs lues et écrites par `set_macro`/lecture du clip, validées par `Unit::new`.
- [ ] **Étape 4 : retirer l'ancienne section.** Supprimer `dashboard_section` de `effects.rs` et ses 4 appels dans `inspector.rs`. Dans `link_menu` (`effects.rs`), les entrées « Curseur n » deviennent `macro_label(n)` et l'infobulle dit « macro » au lieu de « curseur du tableau de bord ». Chercher les autres occurrences du mot : `grep -rn "Curseur\|tableau de bord" crates/ui/src` (le raccourci `labels.rs:124` pour `ControlTarget::Dashboard` aussi).
- [ ] **Étape 5 : vérifier** `cargo test -p prism-ui` et `cargo clippy -p prism-ui --all-targets -- -D warnings`. Commit : `feat: bandeau de macros en potards`.

### Tâche 4 : banque en deux volets

**Fichiers :**
- Modifier : `crates/ui/src/bank.rs`

**Interfaces :**
- Consomme : `EFFECT_CATEGORIES`, `GENERATOR_CATEGORIES`, `CATALOG`, `GENERATORS`, `BankItem`.
- Produit :
  `impl ControlPanel { pub(crate) fn generator_bank(&mut self, ui: &mut egui::Ui, previews: Option<egui::TextureId>); pub(crate) fn effect_bank(&mut self, ui: &mut egui::Ui, previews: Option<egui::TextureId>) }`
  `pub(crate) struct BankState` devient deux états (`ControlPanel::bank: [BankState; 2]` ou deux champs `generator_bank_state` / `effect_bank_state`, au choix de l'exécutant) sans le champ `generators`.
  `fn filtered(kind: BankKind, state: &BankState) -> Vec<BankItem>` pure, testable. `BankKind` : `Effects` ou `Generators`.
- Consommé par la tâche 5. `bank_panel` disparaît.

- [ ] **Étape 1 : tests** de `filtered` : `search_is_case_insensitive`, `family_filters_by_kind`, `empty_search_and_family_returns_all` (le nombre d'éléments égale `CATALOG.len()` pour les effets et `GENERATORS.len()` pour les générateurs), `generator_items_are_flagged` (`item.generator` vrai pour les générateurs seulement).
- [ ] **Étape 2 : lancer** `cargo test -p prism-ui bank` ; attendu : échec.
- [ ] **Étape 3 : extraire** de `bank_panel` le corps commun (recherche, famille, tuiles, glisser, double-clic → `bank_to_selection`) dans une fonction privée paramétrée par `BankKind`, puis écrire `generator_bank` et `effect_bank` qui l'appellent avec un titre de volet (« Générateur », « Effet ») et sans les onglets. Glisser-déposer et infobulles inchangés.
- [ ] **Étape 4 : vérifier** `cargo test -p prism-ui`. Commit : `refactor: la banque en deux volets, générateurs et effets`. (`panel.rs` appelle encore `bank_panel` jusqu'à la tâche 5 : garder un `bank_panel` qui aiguille sur les deux fonctions pour que chaque commit compile.)

### Tâche 5 : assembler la fenêtre

**Fichiers :**
- Modifier : `crates/ui/src/panel.rs`, `crates/ui/src/inspector.rs`

**Interfaces :**
- Consomme : `arrange`, `Rects`, `Layout` (tâche 1), `macros_bar` (3), `generator_bank`, `effect_bank` (4), `settings_panel`, `effects_panel`, `preview_monitor`, `output_monitor`, `grid`, `keyframes_panel`, `nodal_panel`.
- Produit : `ControlPanel::panes` réécrit. Nouvelles fonctions `pub(crate) fn settings_body(&mut self, ui, frame)` et `pub(crate) fn effects_body(&mut self, ui)` dans `inspector.rs` : le contenu de `settings_panel` et `effects_panel` sans leur `ScrollArea`.

- [ ] **Étape 1 : tests** dans `panel.rs` : `parameter_pane_stacks_settings_then_effects` (rendre un `ControlPanel` avec un clip sélectionné dans un `egui::Context` sans tête, vérifier que les textes « Effets du clip » et le titre des réglages existent et que celui des réglages est au-dessus), `dragging_the_right_edge_keeps_both_rows_aligned` (appliquer un `Layout` modifié, `arrange` garde `layer.right() == layers.right()`… couvert par la tâche 1 ; ici : le glisser d'une séparation met `layout_drag` puis l'enregistre à la fin du glisser).
- [ ] **Étape 2 : lancer** `cargo test -p prism-ui panel` ; attendu : échec.
- [ ] **Étape 3 : réécrire `panes`** avec `arrange`. Volets : `pane(ui, "macros", r.macros, …)` → `macros_bar` ; `output` → `output_monitor` ; `layer` → `preview_monitor` (titre « Calque » à la place d'« Aperçu ») ; `generator` → `generator_bank` ; `effect` → `effect_bank` ; `layers` → onglets Calques / Timeline / Nodal comme aujourd'hui ; `parameter` → une seule `ScrollArea` avec `settings_body`, un séparateur, le titre « Effets de la sélection », puis `effects_body`. Séparations tirables : bandeau/rangée du haut, rangée du haut/bas, deux entre Sortie, Calque et colonne de droite, Générateur/Effet. Chaque glisser passe par `follow_drag`, borne la part, et l'enregistre quand il s'arrête (`save_preferences`), comme aujourd'hui.
- [ ] **Étape 4 : vérifier** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`. Lancer l'application (`cargo run --release`, ou `scripts/make-app.sh --ndi` pour `Prism.app`), regarder à 1280×720, 1920×1080 et fenêtre réduite : rien ne déborde, les séparations bougent, les tailles reviennent au redémarrage, les potards répondent. Commit : `feat: nouvelle disposition de la fenêtre de contrôle`.

### Tâche 6 : documentation et clôture

**Fichiers :**
- Créer : `docs/decisions/0052-nouvelle-disposition.md`, `docs/journal/2026-12-16-115.md`
- Modifier : `docs/decisions/0048-structure-de-la-fenetre.md`, `CHANGELOG.md`, `docs/decisions/README.md` si l'index y est tenu à la main

- [ ] **Étape 1 : ADR 0052** (Contexte : le plan de @ouimarcelin ; Décision : les 7 volets, `Layout`, macros = tableau de bord du clip en potards, banque en deux volets, « Paramètre » empilé ; Conséquences : ancien fichier de préférences remis aux défauts, tableau de bord retiré des réglages). ADR 0048 : statut « Remplacée par 0052 ».
- [ ] **Étape 2 : `CHANGELOG.md`** : ligne sous « Non publié ».
- [ ] **Étape 3 : journal** : prompt, plan, résultat, problèmes (dont la signature SSH des commits bloquée sans agent), empreinte de la transcription après `scripts/archive-session.sh`.
- [ ] **Étape 4 : vérifier** `scripts/check-clean-room.sh`, `cargo deny check`, toute la liste de commandes du `CLAUDE.md`. Commit : `docs: ADR 0052, journal et changelog du ticket 115`.
- [ ] **Étape 5 : après la fusion**, reconstruire `Prism.app` avec `scripts/make-app.sh --ndi` (prévenir de quitter Prism avant) et vérifier le CI avec `gh run list`.

---

## Auto-vérification

- Couverture de la conception : bandeau et potards (3, 2), section « Tableau de bord » retirée et menu « Macro n » (3), milieu avec Sortie / Calque / Générateur / Effet (4, 5), bas avec Calques et Paramètre empilé (5), `Layout` et anciennes valeurs ignorées (1), ADR / journal / `CHANGELOG` (6).
- Choix de l'auteur du plan, à relire : la colonne de droite a la même largeur en haut et en bas (une seule séparation), ce que la conception disait en deux parts distinctes ; la hauteur du bandeau est une part de fenêtre bornée par `PANE_MIN` ; le glisser du potard est vertical sur 150 points.
