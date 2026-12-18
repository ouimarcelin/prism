# Prism vectoriel, étape 2 : rendu des tracés

> **Pour les agents :** sous-compétence obligatoire : `superpowers:executing-plans`. Cases à cocher (`- [ ]`) pour le suivi.

**But :** une scène vectorielle (`prism_core::vector::Scene`) s'affiche sur la sortie de Prism, à la place de la grille, avec fonds et contours en couleur unie ou en dégradé.

**Architecture :** `lyon` transforme les tracés en triangles (CPU, avec cache) ; un `VectorRenderer` (crate `render`) dessine ces triangles dans une texture de travail ; le moteur (`engine`) dessine la scène active dans l'image de programme, après quoi le mapping existant (`StageRenderer`) fonctionne sans changement.

**Pile :** `lyon` (tessellation), `wgpu` 30 (existant), WGSL.

**Conception :** `docs/superpowers/specs/2026-12-16-vectoriel-design.md` (section « Rendu »). **Plan précédent :** `2026-12-16-vectoriel.md` (étape 1, terminée).

## Contraintes globales

- Mêmes règles que le plan de l'étape 1 : clean room, code en anglais et docs en français, `clippy -D warnings`, `missing_docs`, pas d'`unwrap` hors tests, un commit par tâche **seulement si l'utilisateur l'autorise** (signature SSH indisponible).
- Dépendance nouvelle : `lyon` (MIT OR Apache-2.0), ligne dans `docs/SOURCES.md`.
- Le rendu reste à 60 images/s sur le fil du moteur ; la tessellation est mise en cache par élément et ne se refait que si le tracé change.
- Les tests GPU suivent le modèle de `crates/render/tests/compositor.rs` : sans GPU, ils affichent un avis et passent.
- Format de travail : `WORKING_FORMAT` (`Rgba16Float`).

## Ce qui est hors de cette étape

Fonds `Source` (générateur, vidéo, caméra, patch : étape 6), modes de fusion autres que `Normal` et effets par élément (étapes 6 et 7), masques d'écrêtage (étape 5), pointillés du trait. Un fond `Source` ne dessine rien pour l'instant. Une scène avec ces réglages s'affiche sans eux, sans erreur.

## Review Focus

1. Tracé dégénéré (deux points confondus, aire nulle) : rien de dessiné, aucun panic ni triangle `NaN`.
2. Tracé énorme ou très loin de la zone visible : pas d'explosion du nombre de triangles (tolérance bornée).
3. Élément invisible, opacité 0, ou groupe invisible : rien dessiné, enfants compris.
4. Ordre de dessin : arrière vers avant, y compris à l'intérieur des groupes.
5. Scène sans élément, ou résolution minimale (1 × 1) : image transparente, pas de panic.

## Fichiers

- Créer : `crates/render/src/vector/mod.rs`, `tessellate.rs`, `draw_list.rs`, `renderer.rs`, `vector.wgsl`
- Créer : `crates/render/tests/vector.rs`, `crates/engine/tests/vector.rs`, `crates/core/examples/demo-scene.rs`
- Modifier : `crates/render/Cargo.toml`, `crates/render/src/lib.rs`, `crates/engine/src/engine.rs`, `crates/app/src/main.rs`
- Docs : `docs/decisions/0054-rendu-des-tracés.md`, `docs/SOURCES.md`, `CHANGELOG.md`, `docs/journal/2026-12-16-vectoriel-2.md`

## Types et signatures (référence)

```rust
// render/src/vector/tessellate.rs
pub struct Mesh { pub vertices: Vec<[f32; 2]>, pub indices: Vec<u32> }
pub const TOLERANCE: f32 = 0.25;                       // pixels de la scène
pub fn fill_mesh(anchors: &[Anchor], closed: bool) -> Mesh;       // vide si dégénéré
pub fn stroke_mesh(anchors: &[Anchor], closed: bool, style: &StrokeStyle) -> Mesh;

// render/src/vector/draw_list.rs
pub struct Draw { pub vertices: Vec<Vertex>, pub indices: Vec<u32> }   // sommets colorés, espace scène
#[repr(C)] pub struct Vertex { pub position: [f32; 2], pub color: [f32; 4] } // couleur prémultipliée
pub fn draw_list(scene: &Scene, cache: &mut MeshCache) -> Draw;
pub struct MeshCache { /* par ItemId : géométrie et empreinte des anchors */ }

// render/src/vector/renderer.rs
pub struct VectorRenderer { /* pipeline, tampons */ }
impl VectorRenderer {
    pub fn new(device: &wgpu::Device) -> Self;
    pub fn encode(&mut self, device: &wgpu::Device, queue: &wgpu::Queue,
                  encoder: &mut wgpu::CommandEncoder, scene: &Scene,
                  target: &wgpu::TextureView, resolution: Resolution);
}
```

---

### Tâche 1 : tessellation des tracés

**Fichiers :** `crates/render/Cargo.toml`, `crates/render/src/vector/mod.rs`, `crates/render/src/vector/tessellate.rs`, `crates/render/src/lib.rs`

**Interfaces**
- Consomme : `prism_core::vector::{Anchor, StrokeStyle, segments}`.
- Produit : `Mesh`, `TOLERANCE`, `fill_mesh`, `stroke_mesh` (signatures ci-dessus).

- [ ] **Étape 1 : dépendance.** `cargo add lyon -p prism-render` ; ligne dans `docs/SOURCES.md` (documentation de `lyon`, via Context7 `/nical/lyon` si disponible, sinon la doc de la crate).
- [ ] **Étape 2 : tests qui échouent** (dans `tessellate.rs`) :
  - `filled_square_covers_its_area` : carré de 10 × 10 fermé ; somme des aires des triangles = 100 (± 0,01).
  - `filled_curve_area_is_close_to_the_disc` : quatre points lisses approchant un cercle de rayon 10 ; aire entre 300 et 316.
  - `open_shape_fill_closes_implicitly` : un tracé ouvert de trois points se remplit comme le triangle fermé.
  - `stroke_of_a_line_has_the_area_of_a_rectangle` : segment de longueur 10, largeur 4, bouts plats ; aire = 40 (± 0,1).
  - `round_caps_add_area` : mêmes réglages avec `Cap::Round` ; aire > 40.
  - `closed_stroke_has_no_gap` : carré fermé, largeur 2 ; aire ≈ périmètre × 2 (± 5 %).
  - `degenerate_shapes_give_empty_meshes` : deux points confondus, `NaN`, un seul point : `Mesh` vide, pas de panic.
  - `huge_coordinates_stay_bounded` : tracé de 1e6 pixels de côté ; moins de 100 000 triangles.
- [ ] **Étape 3 : lancer, vérifier l'échec.** `cargo test -p prism-render vector::tessellate`.
- [ ] **Étape 4 : implémenter.** Construire un `lyon::path::Path` à partir de `segments` ; `FillTessellator` (règle non nulle) et `StrokeTessellator` avec `TOLERANCE` ; tout `NaN` ou tracé de moins de deux points donne `Mesh::default()`. Écraser la tolérance pour les grandes coordonnées si nécessaire (borne dans le test 8).
- [ ] **Étape 5 : lancer, vérifier le succès**, puis clippy du crate.
- [ ] **Étape 6 : commit** (si autorisé) : `feat: tessellation des tracés vectoriels`.

---

### Tâche 2 : liste de dessin d'une scène

**Fichiers :** `crates/render/src/vector/draw_list.rs`

**Interfaces**
- Consomme : `Scene`, `Item`, `ItemKind`, `Appearance::active_state`, `Paint`, `fill_mesh`, `stroke_mesh`.
- Produit : `Vertex`, `Draw`, `MeshCache`, `draw_list`.

Règles : parcours de l'arrière vers l'avant ; un élément ou groupe invisible est ignoré avec ses enfants ; l'opacité d'un groupe multiplie celle de ses enfants ; les transformations se composent du parent vers l'enfant ; le fond se dessine avant le contour ; `Paint::Solid` donne une couleur prémultipliée par l'opacité ; `Paint::Gradient` colore chaque sommet selon sa projection sur l'angle du dégradé dans la boîte du tracé (exact pour deux arrêts, approché au-delà) ; `Paint::Source` ne produit rien.

- [ ] **Étape 1 : tests qui échouent** :
  - `solid_fill_gives_premultiplied_vertices` : fond `[1, 0, 0, 1]`, opacité 0,5 ; chaque sommet vaut `[0.5, 0, 0, 0.5]`.
  - `back_to_front_order_is_kept` : deux carrés ; les indices du premier précèdent ceux du second ; ordre inversé après `move_item`.
  - `invisible_items_and_their_children_are_skipped` (cas 3).
  - `group_opacity_multiplies_children` : groupe 0,5, enfant 0,5 → alpha 0,25.
  - `transform_is_applied_and_composed` : translation du groupe et de l'enfant s'additionnent.
  - `source_fills_draw_nothing_yet`.
  - `two_stop_gradient_interpolates_across_the_shape` : sommet à gauche = premier arrêt, à droite = second.
  - `stroke_follows_fill_for_the_same_item`.
  - `unchanged_shapes_are_not_tessellated_again` : deux appels de suite ; le second ne retessèle rien (compteur dans `MeshCache`) ; changer un point de l'ancrage retessèle seulement cet élément.
  - `empty_scene_gives_an_empty_draw` (cas 5).
- [ ] **Étape 2 : lancer, vérifier l'échec.** `cargo test -p prism-render vector::draw_list`.
- [ ] **Étape 3 : implémenter.** `MeshCache` : `HashMap<ItemId, (u64 empreinte, Mesh fill, Mesh stroke)>` ; l'empreinte hache anchors, `closed`, `stroke_style`. Compteur public en test (`#[cfg(test)]`) du nombre de tessellations.
- [ ] **Étape 4 : lancer, vérifier le succès.**
- [ ] **Étape 5 : commit** (si autorisé) : `feat: liste de dessin d'une scène vectorielle`.

---

### Tâche 3 : dessin sur le GPU

**Fichiers :** `crates/render/src/vector/renderer.rs`, `crates/render/src/vector/vector.wgsl`, `crates/render/src/lib.rs`, `crates/render/tests/vector.rs`

**Interfaces**
- Consomme : `Draw`, `draw_list`, `MeshCache`, `WORKING_FORMAT`, `read_texture`.
- Produit : `VectorRenderer` (signatures ci-dessus), exporté par `prism_render`.

Détails : le sommet convertit la position scène (pixels) en coordonnées d'écran selon `resolution` ; le fragment renvoie la couleur prémultipliée ; mélange alpha prémultiplié ; la cible est vidée en transparent avant le dessin ; anticrénelage par multi-échantillonnage 4× avec résolution si le format de travail le permet (sinon : sans, et le noter dans le journal) ; tampons de sommets et d'indices recréés seulement quand ils grandissent.

- [ ] **Étape 1 : tests GPU qui échouent** (`tests/vector.rs`, modèle de `tests/compositor.rs`, résolution 64 × 64) :
  - `a_filled_square_shows_its_color_inside_and_nothing_outside` : pixel intérieur = rouge opaque (± `2e-3`), pixel extérieur transparent.
  - `half_opacity_gives_half_alpha`.
  - `a_curve_covers_the_expected_points` : cercle de quatre points lisses ; le centre est rempli, un coin de l'image est vide.
  - `stroke_is_drawn_over_the_fill` : fond rouge, contour blanc de 4 pixels ; un pixel du bord est blanc.
  - `front_item_covers_back_item`.
  - `empty_scene_clears_the_target` : cible préremplie en blanc, résultat transparent.
  - `one_by_one_resolution_does_not_panic` (cas 5).
  - `gradient_changes_across_the_shape`.
- [ ] **Étape 2 : lancer, vérifier l'échec.** `cargo test -p prism-render --test vector`.
- [ ] **Étape 3 : implémenter** `VectorRenderer::new` (pipeline, `vector.wgsl`) et `encode`.
- [ ] **Étape 4 : lancer, vérifier le succès**, puis `cargo clippy -p prism-render --all-targets -- -D warnings`.
- [ ] **Étape 5 : commit** (si autorisé) : `feat: rendu GPU des scènes vectorielles`.

---

### Tâche 4 : la scène sur la sortie (moteur)

**Fichiers :** `crates/engine/src/engine.rs`, `crates/engine/tests/vector.rs`

**Interfaces**
- Consomme : `VectorRenderer`, `Scene`, `ProgramOutput`, `StageRenderer`.
- Produit : `Command::SetScenes(Vec<Scene>)`, `Command::ShowScene(Option<usize>)`, méthodes `Engine::set_scenes`, `Engine::show_scene` (côté poignée, qui envoient les commandes) et `EngineState::set_scenes`, `EngineState::show_scene`, `EngineState::active_scene() -> Option<usize>`.

Comportement : tant qu'une scène est affichée, l'image de programme est celle du `VectorRenderer` (résolution et cadence de la scène) ; sinon, la composition comme avant. L'étage de mapping (`StageRenderer`) et les sorties ne changent pas. Un index hors limites vaut « aucune scène ».

- [ ] **Étape 1 : lire** `EngineState::tick` (autour des lignes 737 à 960 d'`engine.rs`) et repérer où le compositeur écrit dans `self.program.view` ; noter dans le journal l'endroit exact d'insertion.
- [ ] **Étape 2 : tests qui échouent** (`tests/vector.rs`, sans fil, image par image, modèle de `tests/engine.rs`) :
  - `a_scene_replaces_the_composition_image` : composition vide, scène avec un carré rouge ; après `tick`, le pixel du carré dans `program` est rouge.
  - `showing_no_scene_goes_back_to_the_composition`.
  - `an_out_of_range_scene_index_shows_nothing_vector`.
  - `the_program_follows_the_scene_resolution`.
  - `stage_slices_still_draw_from_a_scene` : une découpe de la scène (stage) donne le même rouge sur l'écran.
- [ ] **Étape 3 : lancer, vérifier l'échec.** `cargo test -p prism-engine --test vector`.
- [ ] **Étape 4 : implémenter** les commandes, l'état (`scenes`, `shown: Option<usize>`, `VectorRenderer`, `MeshCache`) et le branchement dans `tick`.
- [ ] **Étape 5 : lancer, vérifier le succès**, puis `cargo test -p prism-engine`.
- [ ] **Étape 6 : commit** (si autorisé) : `feat: le moteur dessine la scène vectorielle active`.

---

### Tâche 5 : l'application affiche la scène, démonstration

**Fichiers :** `crates/app/src/main.rs`, `crates/core/examples/demo-scene.rs`

**Interfaces**
- Consomme : `Project.scenes`, `Engine::set_scenes`, `Engine::show_scene`.
- Produit : à l'ouverture ou à la création d'un projet, `set_scenes` reçoit `project.scenes` et la première scène s'affiche si elle existe ; l'exemple `demo-scene` écrit `demo-vectoriel.prism` dans le dossier courant.

- [ ] **Étape 1 : exemple** : `cargo run -p prism-core --example demo-scene` écrit un projet avec une scène de trois tracés (rectangle rouge, cercle dégradé, étoile à contour blanc) et un groupe.
- [ ] **Étape 2 : brancher l'application.** Repérer où `main.rs` appelle `engine.set_composition` à l'ouverture d'un projet et ajouter l'envoi des scènes juste après.
- [ ] **Étape 3 : test d'application ou d'intégration** : un test dans `crates/app` (ou un exemple vérifié à la main si l'application n'a pas de harnais de test) qui charge `demo-vectoriel.prism` et vérifie que `scenes.len() == 1`.
- [ ] **Étape 4 : vérification manuelle** : lancer l'application, ouvrir `demo-vectoriel.prism`, voir les trois formes sur la sortie. À noter dans le journal avec ce qui a été vu.
- [ ] **Étape 5 : commit** (si autorisé) : `feat: l'application affiche la première scène du projet`.

---

### Tâche 6 : documentation et vérification de l'étape

**Fichiers :** `docs/decisions/0054-rendu-des-tracés.md`, `docs/SOURCES.md`, `CHANGELOG.md`, `docs/journal/2026-12-16-vectoriel-2.md`

- [ ] **Étape 1 : ADR 0054.** Décision : tessellation `lyon` avec cache par élément, `VectorRenderer` dans `render`, scène active branchée dans le moteur à la place de la composition ; options écartées (rasterisation CPU, shader d'évaluation de Bézier) ; limites connues (fonds `Source`, fusion, effets, masques, pointillés).
- [ ] **Étape 2 : changelog, journal, sources.**
- [ ] **Étape 3 : vérifier la fin d'étape.** Exécuter : `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && scripts/check-clean-room.sh`. Attendu : tout passe, `clean-room: OK`.
- [ ] **Étape 4 : commit** (si autorisé) : `docs: ADR 0054 et journal de l'étape 2`.

## Vérification contre la conception

- « `render` convertit chaque tracé en maillage (kurbo aplatit, lyon triangule), cache par tracé » : tâches 1 et 2 (`lyon` aplatit aussi les courbes ; `kurbo` reste pour les boîtes de l'étape 1).
- « La scène active alimente `Stage` à la place de la composition » : tâche 4.
- « Fonds `Source`, mélanges, effets, masques » : étapes 5 à 7.
- « Fondu entre scènes » : étape 8.
