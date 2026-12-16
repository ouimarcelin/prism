# Prism vectoriel : plan d'exécution

> **Pour les agents :** sous-compétence obligatoire : `superpowers:executing-plans` (ou `superpowers:subagent-driven-development`). Les étapes utilisent des cases à cocher (`- [ ]`).

**But :** remplacer la grille de clips par des scènes de tracés vectoriels animés, avec l'expérience de dessin d'Illustrator.

**Architecture :** un nouveau modèle `prism_core::vector` (scènes → éléments : tracés et groupes), rendu GPU par triangulation (`lyon`, `kurbo`), outils d'édition dans `ui`. Le code de la grille reste compilable pendant la construction ; il est supprimé à l'étape 9, avant la fusion.

**Pile :** Rust 2024, egui, wgpu (existant), `kurbo` (géométrie), `lyon` (triangulation).

**Conception :** `docs/superpowers/specs/2026-12-16-vectoriel-design.md`. La conception fait foi ; ce plan l'argumente.

## Ce que ce plan couvre, et pourquoi pas tout

La conception compte neuf étapes. **Ce plan détaille l'étape 1 seulement** (modèle de données dans `core`). Les étapes 2 à 9 sont données en feuille de route, sans signatures : leurs interfaces dépendent des types que l'étape 1 fixe et du code de rendu et d'interface que personne n'a encore conçu. Chaque étape suivante reçoit son propre plan (`writing-plans`), écrit quand la précédente est terminée. Écrire les neuf en détail aujourd'hui produirait des signatures inventées.

« Tout remplacer d'un coup » est respecté ainsi : une seule branche de livraison, et la grille a disparu avant la fusion. À l'intérieur, on construit le nouveau modèle **à côté** de l'ancien, car supprimer d'abord laisserait l'application inutilisable pendant tout le chantier.

## Contraintes globales

- Clean room (`docs/CLEAN_ROOM.md`) : aucune source Resolume ; aucun nom de marque tiers dans le code ni l'interface ; toute source consultée a une ligne dans `docs/SOURCES.md` dans le même commit.
- Code, identifiants et commentaires en anglais ; docs, journal, ADR et messages de commit en français.
- Rust stable, édition 2024, `rust-version` 1.95. `cargo fmt --all --check` et `cargo clippy --workspace --all-targets -- -D warnings` propres. `missing_docs = "warn"` : tout élément public est documenté.
- `unwrap_used = "warn"` : pas de `unwrap()` hors tests.
- `core` n'a aucune dépendance GPU, média ni interface (`#![forbid(unsafe_code)]`).
- Les nouveaux types vivent dans `prism_core::vector` pour ne pas heurter `Node`, `NodeId`, `NodeKind`, `Group`, `GroupId` et `Point`, qui existent déjà.
- Dépendances nouvelles sous licence MIT/Apache-2.0 uniquement, avec une ligne dans `NOTICE` et dans `docs/SOURCES.md`.
- Un commit par tâche, `git commit -s`, jamais sur `main`. **Aucun commit tant que l'utilisateur ne l'a pas autorisé** (la clé de signature est indisponible) : les étapes « Commit » ci-dessous sont à sauter dans ce cas.
- Vérifications avant de conclure une tâche : `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.

## Review Focus

Entrées et situations que la conception implique et que les tests de tâche ne couvrent pas tous ; le relecteur final les vérifie une par une.

1. Un tracé à un seul point, ou à zéro point : doit être refusé ou rester inoffensif, jamais un panic ni une boîte englobante NaN.
2. Coordonnées non finies (`NaN`, infini) venant d'un fichier de projet : le chargement les rejette avec une erreur.
3. Identifiants d'éléments après annuler/rétablir et après dégroupage : jamais réutilisés pour un autre élément.
4. Groupe vide après suppression du dernier enfant : traité sans panic (supprimé ou conservé vide selon la règle de la tâche 3).
5. Scène sans aucun élément : sauvegarde, rechargement et rendu valides.

## Feuille de route (plans à écrire)

| Étape | Contenu | Livre |
| --- | --- | --- |
| 1 | Modèle `core::vector` + sauvegarde (ce plan) | Types, règles, JSON, tests |
| 2 | Rendu des tracés (`render`, `engine`) | Une scène s'affiche sur la sortie |
| 3 | Plan de travail et outils `V`, `A`, `M`, `L`, annuler | On dessine des rectangles et des ellipses |
| 4 | Plume `P`, `+`, `-`, `Maj+C`, modificateurs | Dessin de courbes complet |
| 5 | Groupes `Cmd+G`, panneau Calques, ordre, masques | Organisation à la Photoshop |
| 6 | Fonds animés (générateurs, vidéo, caméra, patch) | Un tracé porte un contenu animé |
| 7 | États par calque, effets, macros par scène | Déclenchement en direct |
| 8 | Barre de scènes, fondu, cues, MIDI, OSC | Passage d'une scène à l'autre |
| 9 | Suppression de la grille, bascule du format, ADR | Plus de code mort ; anciens projets refusés |

---

# Étape 1 : modèle de données `core::vector`

**Spec :** sections « Modèle de données » et « Tests » de la conception.

**Fichiers**

- Créer : `crates/core/src/vector/mod.rs`, `geometry.rs`, `appearance.rs`, `item.rs`, `scene.rs`
- Créer : `crates/core/tests/vector_io.rs`
- Modifier : `crates/core/Cargo.toml` (ajout de `kurbo`), `crates/core/src/lib.rs` (`pub mod vector;`), `crates/core/src/project.rs` (champ `scenes`)
- Documentation : `docs/decisions/0053-modele-de-scene.md`, `docs/SOURCES.md`, `NOTICE`, `CHANGELOG.md`, `docs/journal/2026-12-16-vectoriel-1.md`

## Types et signatures (référence pour toutes les tâches)

```rust
// vector/geometry.rs
pub struct Pos { pub x: f32, pub y: f32 }                    // pixels de la scène
pub struct Anchor { pub position: Pos, pub handle_in: Pos, pub handle_out: Pos, pub smooth: bool }
// handle_* sont des positions absolues ; égales à `position` = pas de poignée.
pub struct Bounds { pub min: Pos, pub max: Pos }

// vector/appearance.rs
pub enum Paint { Solid([f32; 4]), Gradient(Gradient), Source(MediaSource) }
pub struct Gradient { pub stops: Vec<(f32, [f32; 4])>, pub angle: f32 }
pub struct StrokeStyle { pub width: f32, pub cap: Cap, pub join: Join, pub dash: Vec<f32> }
pub enum Cap { Butt, Round, Square }
pub enum Join { Miter, Round, Bevel }
pub struct State { pub name: String, pub fill: Option<Paint>, pub stroke: Option<Paint> }
pub struct Appearance { /* states non vide, active valide */ }

// vector/item.rs
pub struct ItemId(pub(crate) u32);
pub enum ItemKind { Shape { anchors: Vec<Anchor>, closed: bool }, Group { children: Vec<Item>, clip: bool } }
pub struct Item { pub id: ItemId, pub name: String, pub visible: bool, pub locked: bool,
                  pub opacity: Unit, pub blend_mode: BlendMode, pub transform: [f32; 6],
                  pub appearance: Appearance, pub effects: Vec<Effect>, pub kind: ItemKind }

// vector/scene.rs
pub struct SceneId(pub(crate) u32);
pub struct Scene { pub name: String, /* id, root: Vec<Item>, resolution, frame_rate, tempo */
                   pub macros: [Unit; DASHBOARD_SIZE], pub effects: Vec<Effect>,
                   pub transition_ms: u32 }
pub enum VectorError { TooFewAnchors, NotFinite, UnknownItem(ItemId), NotSiblings, StateOutOfRange { index: usize, len: usize } }
```

Les noms exacts des champs privés restent au choix de l'implémenteur ; les signatures publiques ci-dessus et celles des tâches font foi.

---

### Tâche 1 : géométrie des tracés

**Fichiers :** `crates/core/Cargo.toml`, `crates/core/src/lib.rs`, `crates/core/src/vector/mod.rs`, `crates/core/src/vector/geometry.rs`

**Interfaces**
- Consomme : rien.
- Produit : `Pos::new(x, y)`, `Anchor::corner(Pos) -> Anchor`, `Anchor::smooth(position, handle_out) -> Anchor` (la poignée entrante est le symétrique de la sortante), `fn bounds(anchors: &[Anchor], closed: bool) -> Result<Bounds, VectorError>`, `fn segments(anchors: &[Anchor], closed: bool) -> Vec<[Pos; 4]>` (un segment cubique par paire de points voisins, plus le segment de fermeture si `closed`).

- [ ] **Étape 1 : ajouter la dépendance.** `cargo add kurbo -p prism-core`, puis noter licence et version dans `NOTICE` et `docs/SOURCES.md`. Utiliser `kurbo::CubicBez` et `ParamCurveExtrema::bounding_box` pour la boîte englobante (source : documentation du crate).
- [ ] **Étape 2 : écrire les tests qui échouent** dans `geometry.rs` (`#[cfg(test)]`) :
  - `bounds_of_straight_square_is_the_square` : quatre `Anchor::corner`, fermé, boîte exacte (0,0)–(10,10).
  - `bounds_include_the_bulge_of_a_curve` : deux points lisses dont la poignée sort de la ligne ; la boîte dépasse la boîte des seuls points.
  - `closed_path_has_one_more_segment_than_open` : `segments(.., true).len() == segments(.., false).len() + 1`.
  - `symmetric_handle_mirrors_the_outgoing_one` : `Anchor::smooth` met `handle_in` au symétrique de `handle_out` par rapport à `position`.
  - `fewer_than_two_anchors_is_rejected` : 0 et 1 point donnent `Err(VectorError::TooFewAnchors)`.
  - `non_finite_coordinate_is_rejected` : un `f32::NAN` donne `Err(VectorError::NotFinite)`.
- [ ] **Étape 3 : lancer, vérifier l'échec.** `cargo test -p prism-core vector::geometry` ; attendu : échec de compilation (types absents).
- [ ] **Étape 4 : implémenter** les types et fonctions ci-dessus. `bounds` convertit chaque segment en `CubicBez` (f64) et fusionne les boîtes.
- [ ] **Étape 5 : lancer, vérifier le succès.** Même commande ; attendu : 6 tests passent.
- [ ] **Étape 6 : commit** (si autorisé) : `git add crates/core NOTICE docs/SOURCES.md Cargo.lock` puis `git commit -s -m "feat: géométrie des tracés vectoriels"`.

---

### Tâche 2 : apparence, états et sources de fond

**Fichiers :** `crates/core/src/vector/appearance.rs`

**Interfaces**
- Consomme : `MediaSource` (`clip.rs`), `Unit`.
- Produit : `Appearance::new(fill: Option<Paint>, stroke: Option<Paint>) -> Appearance` (crée l'état 0 nommé « État 1 »), `Appearance::states(&self) -> &[State]`, `Appearance::active(&self) -> usize`, `Appearance::active_state(&self) -> &State`, `Appearance::set_active(&mut self, index: usize) -> Result<(), VectorError>`, `Appearance::add_state(&mut self, State) -> usize`, `Appearance::remove_state(&mut self, index: usize) -> Result<(), VectorError>` (refuse de retirer le dernier ; garde `active` valide).

- [ ] **Étape 1 : tests qui échouent** :
  - `new_appearance_has_one_state_and_it_is_active`.
  - `set_active_out_of_range_is_an_error` : `Err(StateOutOfRange { index: 3, len: 1 })`.
  - `removing_the_last_state_is_refused`.
  - `removing_a_state_before_the_active_one_keeps_the_same_state_active` : états A, B, C, actif C ; retirer A laisse C actif (index 1).
  - `removing_the_active_state_selects_a_neighbour` : jamais d'index hors limites.
  - `paint_round_trips_through_json` : `Solid`, `Gradient` et `Source(MediaSource::File { .. })`.
- [ ] **Étape 2 : lancer, vérifier l'échec.** `cargo test -p prism-core vector::appearance`.
- [ ] **Étape 3 : implémenter.** Invariants : `states` jamais vide, `active < states.len()`. `Deserialize` doit refuser un `Appearance` qui les viole (passer par une représentation intermédiaire, comme `CompositionRepr`).
- [ ] **Étape 4 : lancer, vérifier le succès.**
- [ ] **Étape 5 : commit** (si autorisé) : `feat: apparence et états des tracés`.

---

### Tâche 3 : éléments, groupes et arbre

**Fichiers :** `crates/core/src/vector/item.rs`, `crates/core/src/vector/scene.rs` (arbre et opérations)

**Interfaces**
- Consomme : `Anchor`, `bounds` (tâche 1), `Appearance` (tâche 2), `BlendMode`, `Unit`, `Effect`.
- Produit, sur `Scene` :
  - `Scene::new(name: impl Into<String>) -> Scene` (vide, résolution et cadence par défaut de `Composition`).
  - `fn add_shape(&mut self, parent: Option<ItemId>, name: &str, anchors: Vec<Anchor>, closed: bool) -> Result<ItemId, VectorError>` (au premier plan du parent ; refuse moins de deux points).
  - `fn group(&mut self, ids: &[ItemId]) -> Result<ItemId, VectorError>` : les éléments doivent avoir le même parent (`NotSiblings` sinon) ; le groupe prend la place de l'élément le plus en avant ; l'ordre relatif est conservé.
  - `fn ungroup(&mut self, id: ItemId) -> Result<Vec<ItemId>, VectorError>` : les enfants reprennent, dans l'ordre, la place du groupe ; renvoie leurs ids.
  - `fn move_item(&mut self, id: ItemId, to: Placement) -> Result<(), VectorError>` avec `enum Placement { Front, Back, Forward, Backward }` (Cmd+], Maj+Cmd+[, Cmd+], Cmd+[ dans la conception).
  - `fn remove(&mut self, id: ItemId) -> Result<Item, VectorError>`.
  - `fn find(&self, id: ItemId) -> Option<&Item>` et `find_mut`.
  - `fn items(&self) -> &[Item]` (racine, de l'arrière vers l'avant, comme `Composition`).
  - `fn bounds_of(&self, id: ItemId) -> Result<Bounds, VectorError>` (union des enfants pour un groupe).
- Les ids ne sont jamais réutilisés dans une scène (compteur croissant).

- [ ] **Étape 1 : tests qui échouent** dans `scene.rs` :
  - `group_then_ungroup_restores_the_original_order` : trois formes A, B, C ; grouper A et C ; dégrouper ; l'ordre et les ids des enfants sont ceux d'origine (le groupe est retiré).
  - `group_takes_the_place_of_the_front_most_member`.
  - `grouping_elements_with_different_parents_is_refused` : `Err(NotSiblings)`.
  - `ungroup_of_a_shape_is_refused`.
  - `ids_are_never_reused_after_removal` : supprimer puis ajouter ; le nouvel id est différent de l'ancien.
  - `group_bounds_are_the_union_of_children`.
  - `move_front_and_back_change_only_the_order`.
  - `removing_the_last_child_of_a_group_keeps_an_empty_group` : règle choisie (cas 4 du Review Focus) : le groupe reste, vide ; `bounds_of` d'un groupe vide renvoie `Ok(Bounds::EMPTY)` (constante à ajouter dans `geometry.rs`, min et max à zéro) ; le test fixe ce comportement.
  - `empty_scene_has_no_items_and_no_panic_on_bounds`.
- [ ] **Étape 2 : lancer, vérifier l'échec.** `cargo test -p prism-core vector::scene`.
- [ ] **Étape 3 : implémenter.** Arbre en `Vec<Item>` récursif. Une fonction privée trouve le parent et l'index d'un id ; `group` et `ungroup` s'appuient dessus. Un compteur `next_id: u32` dans `Scene` (non réutilisation).
- [ ] **Étape 4 : lancer, vérifier le succès.**
- [ ] **Étape 5 : commit** (si autorisé) : `feat: arbre de tracés, groupes et ordre`.

---

### Tâche 4 : scène complète, macros et fichier de projet

**Fichiers :** `crates/core/src/vector/scene.rs`, `crates/core/src/project.rs`, `crates/core/tests/vector_io.rs`

**Interfaces**
- Consomme : tout ce qui précède, `Project` existant.
- Produit : `Scene` sérialisable (`Serialize`, `Deserialize` avec validation : ids uniques, coordonnées finies, au moins deux points par tracé, apparence valide) ; `Project.scenes: Vec<Scene>` (`#[serde(default, skip_serializing_if = "Vec::is_empty")]`) ; `Project::scene(&self, index: usize) -> Option<&Scene>`.

- [ ] **Étape 1 : tests qui échouent** dans `tests/vector_io.rs` :
  - `a_scene_with_nested_groups_and_states_round_trips` : deux niveaux de groupes, trois états, un fond `Source(Generator)`, des macros non nulles ; `to_json` puis `from_json` donnent un projet égal.
  - `an_empty_scene_round_trips` (cas 5 du Review Focus).
  - `a_project_without_scenes_still_loads` : un JSON sans clé `scenes` charge, `scenes` vide.
  - `loading_rejects_duplicate_item_ids`.
  - `loading_rejects_a_shape_with_one_anchor`.
  - `loading_rejects_non_finite_coordinates` (cas 2) : un JSON contenant `1e999` ou `null` à la place d'un nombre échoue avec une erreur de modèle, pas un panic.
  - `loading_rejects_an_active_state_out_of_range`.
  - `macros_are_stored_per_scene`.
- [ ] **Étape 2 : lancer, vérifier l'échec.** `cargo test -p prism-core --test vector_io`.
- [ ] **Étape 3 : implémenter** la validation au chargement (représentation intermédiaire `SceneRepr`, puis `TryFrom`), le champ `scenes` de `Project`, les chemins de médias relatifs : réutiliser le code existant de `Project::to_json` / `from_json` pour réécrire aussi les `MediaSource::File` des fonds.
- [ ] **Étape 4 : lancer, vérifier le succès**, puis `cargo test --workspace` : l'ancien code reste vert (le champ `scenes` est ignoré par la grille).
- [ ] **Étape 5 : commit** (si autorisé) : `feat: scènes vectorielles dans le fichier de projet`.

---

### Tâche 5 : documentation de l'étape

**Fichiers :** `docs/decisions/0053-modele-de-scene.md`, `docs/SOURCES.md`, `NOTICE`, `CHANGELOG.md`, `docs/journal/2026-12-16-vectoriel-1.md`

- [ ] **Étape 1 : ADR 0053.** Décision : modèle de scène (éléments en arbre, apparence à états, ids stables), contexte (conception du 2026-12-16), options écartées (réutiliser `Layer`, partager les tracés entre scènes), conséquences (la grille reste jusqu'à l'étape 9 ; `core::vector` à côté de `Composition`).
- [ ] **Étape 2 : `SOURCES.md` et `NOTICE`.** Lignes pour `kurbo` (licence, version) et pour la documentation publique des raccourcis d'Illustrator (comportement documenté, aucun code ni asset repris).
- [ ] **Étape 3 : `CHANGELOG.md`.** Ligne « Ajouté » : modèle de scènes vectorielles (tracés, groupes, états, macros par scène) et leur sauvegarde, sans effet visible pour l'instant.
- [ ] **Étape 4 : journal.** Prompt, plan, résultat, problèmes ; l'empreinte de la transcription (`scripts/archive-session.sh`) reste à reporter.
- [ ] **Étape 5 : vérifier la fin d'étape.**
  Exécuter : `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && scripts/check-clean-room.sh`
  Attendu : tout passe, `clean-room: OK`.
- [ ] **Étape 6 : commit** (si autorisé) : `docs: ADR 0053, sources et journal de l'étape 1`.

---

## Vérification contre la conception

- Modèle de données : tâches 1 à 4 (`Anchor`, `Item`, `Appearance`/`State`/`Paint`, `Scene` avec macros et effets). Écart assumé : la conception range `fill` et `stroke` dans `Appearance` ; le plan les met dans chaque `State` (état 0 = fond de base), plus simple à garder cohérent. `StrokeStyle` (largeur, extrémités, jonctions, pointillés) reste commun à tous les états.
- Groupes `Cmd+G` / `Maj+Cmd+G` : règles de modèle en tâche 3 ; les touches arrivent à l'étape 5.
- Anciens projets refusés : l'étape 9 (changement de version de format). En étape 1, un projet sans `scenes` charge encore.
- Fonds mappés sur un groupe, rendu, interface, scènes en direct : étapes suivantes.
