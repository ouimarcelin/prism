# Changelog

Toutes les modifications notables de Prism sont listées ici.
Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/). Numérotation `0.x` pendant le développement (voir `docs/SPEC.md`, section « Versions »).

## [Non publié]

### Modifié

- Fenêtres (ADR 0074) : raccourcis groupés par thème, filtrables et mis à jour ; correspondances MIDI en lignes avec « Tout retirer » ; À propos ; panneau des découpes en sections repliables.
- Panneau États (ADR 0073) : une ligne par état (couleur, nom modifiable sur place, retrait), clic pour l'afficher sur la sélection.
- Effets de la scène (ADR 0072) : bouton « + » au catalogue, une ligne par effet (nom, réglages, œil, retrait) dans la disposition du panneau Apparence.
- Apparence (ADR 0071) : blocs Remplissage et Tracé (code hexadécimal et opacité dans une pastille, œil, retrait, type de peinture, épaisseur, tirets, bouts et coins dépliables).
- Dessins vectoriels (ADR 0070) : coller un SVG du presse-papier (groupes conservés, au milieu de la scène), copier en SVG pour les autres logiciels, importer des fichiers `.svg` (menu Fichier et glisser-déposer) ; Cmd+C, Cmd+X, Cmd+V marchent enfin au clavier.
- Sortie avancée (ADR 0069) : barre en trois rangées (écrans en pastilles, réglages de l'écran, simulation), options en pastilles à bascule, icônes sur les découpes.
- Réglages de la scène (ADR 0068) : formats nommés, proportions affichées et verrouillables, cadence en pastilles, fondu, application du format à toutes les scènes.
- Menu du haut (ADR 0067) : Édition complète (couper, copier, coller, supprimer, tout sélectionner), nouveaux menus Objet (grouper, verrou, masque, ordre) et Affichage (zoom, mode clair), commandes branchées sur les touches du plan de travail et grisées quand elles ne servent pas ; entrées d'action qui ferment le menu ; nom du projet avec point de modifications et état de la sortie à droite.
- Plan de travail (ADR 0066) : plus de texte au milieu d'une scène vide, couleurs du thème, ombre sous la planche, barre de zoom en bas à droite (réduire, 100 %, agrandir, ajuster).
- Barre du bas (ADR 0065) : scènes en pastilles avec leur touche et renommage par double-clic, actions et fondu à droite sans largeur codée ; point d'accent sur les macros qui pilotent un réglage, avec leur nombre en infobulle ; transport sur une ligne avec la santé du moteur à droite, les problèmes n'apparaissant que lorsqu'ils ont lieu.
- Plume unique et barre d'outils (ADR 0064) : un seul outil plume qui ajoute un point en cliquant un segment d'un tracé sélectionné, le supprime en cliquant le point, convertit avec `Alt` et crée un nouveau tracé ailleurs ; curseur et pastille qui annoncent l'action. Outils d'ajout, de suppression et de conversion et touches `+`, `−`, `Maj+C` retirés. Barre de gauche : nouvelles icônes (sélection, sélection directe, plume cohérentes entre elles, rectangle, ellipse), boutons plus grands, infobulles à deux lignes, couleurs du fond et du contour des prochaines formes.
- Panneau de droite, seconde passe (ADR 0063) : Calques avec mode de fusion et opacité en tête, miniatures des tracés, colonnes œil et cadenas, barre d'actions (grouper, dégrouper, dupliquer, avancer, reculer, supprimer), filtre par nom et hauteur de liste réglable ; Apparence avec résumé, échange fond / contour, bouts, coins et tirets du contour (l'opacité passe dans Calques) ; États en pastilles ; effets de la scène avec œil de pause et corbeille ; nombre d'éléments dans les en-têtes de section.
- Refonte graphique (ADR 0062) : outils et boutons de la barre de scènes en icônes vectorielles, contrastes de texte conformes à WCAG AA (testés), potards plus lisibles, message de scène vide, taille et zoom du dessin affichés.
- Panneau de droite façon Illustrator / Photoshop : sections repliables (Calques, Apparence, États, Effets de la scène) avec en-tête pleine largeur, état ouvert/fermé mémorisé, colonne d'étiquettes alignée, largeur bornée entre 260 et 480 points.

### Supprimé

- Modèle de grille (ADR 0061) : colonnes, couches, groupes, clips, crossfader et préréglages retirés de `core`, du rendu, du moteur, du contrôle et de l'interface. Format de projet 3 : les projets v2 s'ouvrent, la grille est ignorée. Cibles MIDI/OSC/repères sur la grille abandonnées ; il reste scènes, effets, tap et resync. Son des médias dans les scènes et macros mappables en MIDI : reportés.

### Ajouté

- Nouveau logo et nouvel écran de démarrage ; version 1.0.0 (ADR 0078).
- Clic droit sur une valeur (opacité, épaisseur du contour, opacité d'une couleur, angle d'un dégradé) : « Aléatoire » donne à chaque élément sélectionné sa propre valeur (ADR 0077). Le menu est aussi sur tous les curseurs et les boutons de macros.
- Les scènes se comportent comme des calques : affichées ensemble côte à côte ou empilées, avec opacité, fusion et écrêtage (ADR 0076).
- Plusieurs fonds et plusieurs tracés par élément, ordonnés et repliables comme des calques (ADR 0075). Les anciens projets se lisent toujours.
- Choix d'un générateur dans une grille d'images de tous les générateurs, avec recherche ; la carte sous le pointeur s'anime (ADR 0075).
- Bascule vers le mode vectoriel (ADR 0060) : « Scène > Réglages… », import de médias en formes remplies, `prism a.mov b.mov` crée une scène par fichier, repères du timecode sur des scènes, touches 1–9 pour rappeler les scènes.

- Barre de scènes (ADR 0059) : ajout, copie, suppression, ordre, nom et durée du fondu ; rappel au clic ou avec les touches 1–9, fondu entre scènes, pilotage par MIDI, OSC (`/prism/scene/<n>`) et repères du timecode.
- Éditeur vectoriel, états, effets de scène et macros (ADR 0058) : plusieurs états par élément avec fondu, effets sur toute la scène, huit macros par scène qui pilotent les réglages des générateurs et des effets (potards sous le plan de travail), liens aux bandes du son.
- Éditeur vectoriel, fonds animés (ADR 0057) : fond et contour d'un tracé ou d'un groupe peuvent être un générateur, une caméra ou un fichier ; un flux par source, partagé entre les tracés ; panneau Apparence avec couleur, dégradé, générateur et réglages.
- Éditeur vectoriel, groupes et calques (ADR 0056) : `Cmd+G` / `Maj+Cmd+G`, ordre `Cmd+]` `Cmd+[`, verrou `Cmd+2`, masque `Cmd+3`, copier-coller, isolation d'un groupe par double-clic et `Échap`, panneau Calques (arbre, œil, cadenas, renommer, glisser-déposer, opacité, mode de fusion).
- Éditeur vectoriel, plume (ADR 0055) : `P` (clic, glisser, `Alt`, `Maj`, fermeture, reprise d'un tracé ouvert, aperçu du segment), `+`, `-` et `Maj+C`, `Alt+clic` pour convertir un point, `Cmd` pour la sélection directe.
- Éditeur vectoriel, première partie (ADR 0055) : plan de travail (zoom, déplacement), outils sélection `V`, sélection directe `A`, rectangle `M`, ellipse `L`, main `H`/Espace, zoom `Z` ; déplacer, redimensionner, pivoter, copier avec Alt, cadre de sélection, flèches, suppression ; points et poignées ; annuler/rétablir par geste ; panneau Apparence. Menu Affichage pour revenir à la grille.
- Rendu des scènes vectorielles (ADR 0054) : le moteur dessine la scène active (couleurs unies et dégradés, contours, groupes, opacité, transformations, anticrénelage) à la place de la grille, et l'application montre la première scène du projet ouvert. Exemples : `demo-scene` (écrit un projet de démonstration) et `vector-png` (dessine une scène en PNG). Les fonds animés, la fusion et les effets suivent.
- Modèle de scènes vectorielles (ADR 0053) : une scène est un arbre de tracés de Bézier et de groupes, avec états de fond et de contour, huit macros et un fondu ; elle est enregistrée dans le projet (`scenes`). Pas encore visible dans l'application : le rendu et les outils de dessin suivent.
- Nouvelle disposition de la fenêtre (ADR 0052) : bandeau de macros en haut (les huit curseurs du tableau de bord du clip sélectionné, en potards : glisser, Alt pour affiner, double-clic pour zéro, apprentissage MIDI) ; sortie, calque, générateurs et effets au milieu ; calques et paramètres en bas. La banque devient deux volets ; les réglages et les effets de la sélection sont empilés dans « Paramètre ». Les tailles de volets enregistrées repartent des valeurs par défaut. Recherche et famille tiennent sur une ligne, les aperçus s'adaptent à la largeur du volet, les potards se répartissent sur toute la largeur du bandeau, et l'en-tête de couche tient sur deux lignes (cases de clips moins hautes).
- Objets 3D (ADR 0051) : chaque écran a un projecteur virtuel (position, visée, champ, décentrement) et des objets (cube, plan ou fichier OBJ) couverts par la composition selon leurs coordonnées de texture, dessinés avec profondeur par-dessus les découpes.
- Éditeur nodal (ADR 0050) : un clip « patch » est un graphe de générateurs, d'effets et de mélanges câblés jusqu'à une sortie ; onglet « Nodal », bouton « Patch… » d'une case vide.
- Timeline à points clés (ADR 0049) : onglet « Timeline » ; chaque réglage du clip sélectionné et de sa couche peut devenir une piste de points clés (courbes linéaire, douce, entrée ou sortie lente, palier), en boucle ou une fois, au tempo ou en secondes.
- Nouvelle structure de la fenêtre (ADR 0048) : calques en haut ; en bas, moniteurs (programme et aperçu de la case sélectionnée avant lancement), réglages de la sélection, effets de la sélection, banque d'effets et de générateurs ; séparations tirées à la souris, tailles gardées. Banque : familles d'effets, aperçus animés, glisser-déposer sur les cases, les couches et les chaînes d'effets, double-clic vers la sélection.
- Sélecteur de générateurs (ADR 0047) : fenêtre « Générateurs » avec recherche, huit familles, aperçus animés de chaque générateur dessinés par le moteur et grande vue du générateur survolé ; ouverte par « Générateur… » d'une case vide ou par le bouton du générateur dans l'inspecteur.
- Mémoire d'image des générateurs (ADR 0046) et ses quatre générateurs : réaction-diffusion (Gray-Scott), fluide 2D, particules dans un flux, feux d'artifice ; pas par image et résolution (pleine, demie, quart) réglables ; mémoire libérée à l'arrêt du clip.
- Banque de générateurs, tous ceux sans mémoire d'image (33) : bruit tourbillonnant, grain, bruit rose / brun, bruit de Gabor ; ondes stationnaires, Lissajous, balayage radar, océan, oscilloscope ; caustiques, fumée, feu, aurore, nuages, marbre / bois, métaballes ; tunnel, vortex, Truchet, pavage, rayons, grille déformée, polygones répétés ; Mandelbrot, Julia, pli fractal, Sierpinski ; mire, signal analogique, blocs numériques ; champ d'étoiles, pluie / neige, points en grille.
- Inspecteur scindé : l'inspecteur occupe 42 % de la fenêtre au lancement et l'image du programme toute sa largeur ; bordure avec la grille tirée à la souris, qu'elle suit exactement ; l'image reste en haut, à la taille choisie en tirant la ligne qui la sépare des réglages ; les réglages défilent dessous sans la déplacer ; l'image s'adapte à la place sans se déformer.
- Changer le générateur d'un clip : menu « Générateur » de l'inspecteur ; entre générateurs de la banque, les réglages d'espace, de temps et de couleur sont gardés (avec animations et liens) ; un clip encore nommé d'après son générateur prend le nom du nouveau.
- Banque de générateurs, vagues : « Onde plane », « Ondes concentriques », « Interférences » (2 à 8 sources), « Plasma », « Moiré » (lignes, cercles, grille), « Spirale » (Archimède, logarithmique) et « Vagues de lignes » (sinus ou bruit, perspective) ; formes sinus, triangle, carré et dents de scie avec rapport cyclique.
- Chaîne d'effets : chaque effet se replie par sa flèche (état gardé dans le projet) et change de place par glisser-déposer sur sa poignée ; les boutons monter et descendre disparaissent.
- Banque de générateurs procéduraux (ADR 0045, feuille de route `docs/generateurs.md`) : socle commun de 16 réglages (espace, temps, palette et couleur) et bibliothèque de bruits ; « Bruit fractal » (valeur, Perlin, simplex ; fBm, turbulence, crêtes, gonflé), « Cellules » (Worley, Voronoï) et « Distorsion » (distorsion de domaine). Les effets ont jusqu'à 32 réglages.
- Bandes LED courbes (ADR 0044) : case « Courbe (Bézier) » d'un luminaire, deux poignées pour plier la bande sur l'image ; pixels également espacés le long de la courbe.
- Déformation par Bézier (ADR 0044) : troisième tracé de la grille de déformation, en carreaux de Bézier ; le point choisi montre ses poignées, à tirer pour courber l'image ; passer en Bézier garde la forme.
- Double clic sur le nom d'une couche ou d'un groupe : champ pour le renommer sur place, nom entier sélectionné ; Entrée ou clic ailleurs garde le nom, Échap rend l'ancien, un nom vide aussi.
- Glisser-déposer dans la grille (ADR 0043) : couches et groupes déplacés par leur poignée ; une couche déposée au milieu d'une autre forme un groupe avec elle, sur l'en-tête d'un groupe elle le rejoint ; trait ou cadre bleu pour montrer où elle ira.
- Groupes de couches (ADR 0043) : couches voisines mélangées dans une image à elles, qui passe par les effets du groupe puis se mélange au reste avec l'opacité et le mode de fusion du groupe ; bypass et solo du groupe ; en-tête repliable au-dessus de ses couches, « Grouper avec la couche du dessus » et « Retirer du groupe » dans le menu d'une couche, section « Groupe » dans l'inspecteur.
- Fenêtre de démarrage animée : une grille carrée se déplie en 2 s (départ très lent, accélération tardive, arrivée en douceur) jusqu'au dessin de `assets/splash.svg`, puis la fenêtre principale s'ouvre ; elle se prépare, cachée, pendant l'animation. Dessin rendu à chaque image par `resvg`, sur un fil à part pendant que le démarrage bloque la boucle d'événements.
- Mode clair (ADR 0042) : interrupteur « Mode clair » dans le menu Fichier, retenu dans les préférences ; palette claire du kit UI3.
- Curseurs redessinés (ADR 0041) : piste aux coins arrondis, remplissage bleu depuis l'origine (bord gauche, zéro ou milieu pour les réglages centrés), poignée en capsule blanche logée au bout du remplissage ; points magnétiques là où c'est utile (25, 50, 75 % des opacités et volumes, valeur par défaut des réglages d'effet, vitesse 1 ×, rotation ±90°, gamma 2,2), Alt pour s'en affranchir ; flèches du clavier.
- Charte graphique (ADR 0040) : thème sombre unique d'après le kit d'interface UI3 de Figma (surfaces grises, accent bleu, police Inter embarquée, contrôles de 24 points, coins arrondis), grille de clips en cartes avec le type de source, éditeur de scène, lumière et page de télécommande aux mêmes couleurs ; exemple `capture` qui dessine l'interface hors écran en PNG.
- Installeurs (ADR 0039) : `scripts/make-dmg.sh` (image disque macOS, signature et notarisation si un Developer ID est configuré, binaire universel en option), `scripts/make-installer.ps1` (installeur Windows Inno Setup), workflow `release.yml` vers une version brouillon.
- Portage Windows (non essayé sur un PC, ADR 0037) : compilation vérifiée pour `x86_64-pc-windows-msvc`, priorité temps réel et minuteur à 1 ms du thread de rendu, écran gardé allumé, Spout en sortie (programme et écrans de la scène) et en entrée, NDI ; vidéos (H.264, HEVC…), son des clips, caméras et cartes de capture par Media Foundation (ADR 0038).
- `engine-run --effects N` : mesure du moteur avec des effets sur chaque couche ; rapport `docs/benchmarks/2026-10-18-phase-6.md`.
- Plugins : les shaders ISF déposés dans le dossier `Plugins` (à côté des préférences) apparaissent dans « Ajouter un effet… » et « Générateur… » ; « Ouvrir le dossier des plugins » (ADR 0036).
- API réseau (Contrôle > API réseau, désactivée par défaut, port 8080, code d'accès) : état en JSON, commandes HTTP et WebSocket avec les adresses `/prism/…` de l'OSC, page de télécommande pour tablette (ADR 0035).
- Fenêtre de démarrage : le logo s'affiche sur fond transparent au centre de l'écran pendant que le moteur démarre ; le GPU ouvert pour elle sert ensuite à l'application. Nouveau logo.

### Modifié

- Format de projet 2 (ADR 0060) : un projet d'une version plus ancienne est refusé avec un message clair, sans conversion. Le mode vectoriel est le seul mode de la fenêtre.

- Fenêtre de démarrage : nouvelle image (`assets/splash.svg`, rendue en PNG de 2048 px par `scripts/svg-to-png.swift`), fenêtre de 640 points.
- Menus Sortie, Contrôle et Audio : cocher une case ou choisir une option (Art-Net, sACN…) ne les ferme plus ; un clic dehors ou une action les ferme.
- Sortie avancée : masques lus dans une image de couverture et sommets des découpes gardés sur le GPU ; deux écrans 1080p en environ 1 ms par image quels que soient les réglages (avant : jusqu'à 24 ms). Outil `stage-bench`, rapport `docs/benchmarks/2026-10-17-sortie-avancee.md`.
- Flou : 7 lectures par passe au lieu de 13 (filtrage linéaire), de 2,16 à 0,88 ms en 1080p sur M1, même courbe.
- README : état des phases 1 et 2 et mode d'emploi des effets, générateurs, animations et du son.
- Le crossfader occupe toute sa longueur dans la barre du bas.
- L'application garde les actions de toutes les passes d'egui dans une image : un raccourci ou un clic ne se perd plus quand egui refait la mise en page.
- La ligne d'état (cadence, saccades, images sautées, images en retard) a sa propre ligne sous le crossfader.
- Thread de rendu en ordonnancement temps réel sur macOS : réveillé à l'heure même quand d'autres processus occupent les cœurs ; threads de décodage en classe « initiée par l'utilisateur » (ADR 0012).
- Trames envoyées au GPU par des tampons réutilisés d'une image à l'autre : plus d'allocation de mémoire GPU pendant la lecture ; travail moyen par image de 3,5 à 2,3 ms avec 4 couches HAP 1080p (ADR 0012).
- Au plus 3 images en attente sur le GPU : au-delà, le moteur saute un tour au lieu d'empiler des images et leurs tampons ; images sautées et latence du GPU dans l'état du moteur (ADR 0012).
- Mixage de quatre couches par passe, écrit directement dans l'image programme : temps GPU d'une image de 3,7 à 2,2 ms avec 4 couches HAP 1080p, empreinte mémoire réduite de 40 Mo (ADR 0013).
- Barre d'état de la fenêtre de contrôle : saccades, images sautées (GPU occupé) et images en retard (décodage), avec une infobulle.
- Interface allégée au repos (30 images/s) : de 67 % à 50 % d'un cœur avec 4 couches HAP 1080p.
- Plus de menu macOS standard (Masquer, Cmd+H) : Cmd+Q passe par l'interface.
- Le thread de décodage ne décode plus deux fois une image déjà livrée.
- Noms par défaut des couches et des colonnes en français.
- `cargo-deny` ne vérifie que les plateformes livrées (macOS, Windows).
- wgpu 30 au lieu de 26, Rust 1.95 minimum, en vue de l'interface egui 0.36 (ADR 0005).
- CI : seules les exécutions de pull request remplacées sont annulées ; chaque push sur `main` garde sa propre exécution complète.

### Corrigé

- Dépendances : `url` 2.5.9 (faille RUSTSEC-2026-0592).
- Windows : les chemins relatifs d'un projet reprennent au chargement les séparateurs du système.
- Horloge MIDI : des impulsions horodatées au même instant (pilote qui les livre ensemble) ne remettent plus la mesure du tempo à zéro.
- CI : test de chemins valable sous Windows ; `clipboard-win` retiré de crates.io remplacé par 5.4.3.
- Contenu de l'inspecteur plus large que son volet (les sources d'une case vide) : toute la mise en page s'élargissait hors de la fenêtre et la bordure grille / inspecteur ne suivait plus la souris. Grille et inspecteur ont désormais chacun une zone fixe ; les sources d'une case vide passent sur deux lignes.
- Banque de générateurs : l'axe vertical était inversé (feu et fumée vers le bas, Sierpinski pointe en bas, horizon de l'océan en bas) ; il monte désormais.
- Palettes arc-en-ciel, néon et coucher de soleil de la banque : 0 et 1 donnaient la même couleur, une onde carrée devenait unie ; elles ne parcourent plus que 80 % de leur cycle.

### Ajouté

- Pixel mapping : gamma par luminaire, pour les LED aux tons moyens trop clairs.
- Clips calés sur le timecode : la lecture suit le timecode reçu à partir d'une heure de départ (inspecteur, « Timecode : Calé »).
- Timecode audio (LTC) lu sur l'entrée audio, au choix avec le timecode MIDI dans la fenêtre Timecode.
- Timecode MIDI (MTC) et repères : colonnes et clips lancés quand le timecode reçu passe leur heure (Composition > Timecode…) ; le pad virtuel envoie du timecode (ADR 0034).
- Réception DMX d'une console lumière (Art-Net ou sACN, menu Contrôle) : chaque canal s'apprend comme un fader MIDI pour déclencher clips et réglages.
- Pixel mapping DMX : bandes de LED et luminaires posés sur la composition (onglet « Lumière (DMX) » de la fenêtre Sortie avancée), couleurs prises sur l'image et envoyées en Art-Net ou sACN (ADR 0033).
- Crate `prism-dmx` : paquets Art-Net et sACN (E1.31), envoi d'univers DMX sur le réseau (ADR 0033).
- Pad MIDI virtuel : horloge MIDI au tempo réglé, avec Start et Stop.
- Tempo suivi de l'horloge MIDI (menu Contrôle > Suivre l'horloge MIDI) : le tempo d'un logiciel de musique ou de DJ, son Start commence une mesure (ADR 0032).
- Écrans de la scène publiés sur Syphon (case « Syphon » de la fenêtre Sortie avancée), sous « Prism – » et le nom de l'écran.
- Icône de l'application (cristal à facettes), dessinée par `scripts/make-icon.swift` et posée par `scripts/make-app.sh`.
- « Répartir » (fenêtre Sortie avancée) : la composition étalée sur plusieurs projecteurs côte à côte avec leur recouvrement et le fondu des bords réglé.
- Fondu des bords : niveau de noir, pour égaler le noir hors du recouvrement à celui, plus clair, de deux projecteurs.
- Fichiers de scène (`.prism-scene`) : les écrans et découpes d'une salle exportés puis importés dans un autre projet.
- Annuler et rétablir (Cmd+Z, Cmd+Maj+Z, menu Édition) : toute modification de l'interface, gestes rapprochés regroupés ; ce qui joue continue de jouer (ADR 0031).
- Sortie avancée : le dernier point touché se déplace au pixel près avec les flèches (Maj : 10 pixels).
- Transformations : rotation et miroirs de la zone lue par une découpe, miroirs de tout un écran (projection par l'arrière, projecteur à l'envers).
- Simulation des projecteurs dans la fenêtre « Sortie avancée » : écrans côte à côte, lumière additionnée dans la zone de recouvrement, pour régler le fondu des bords sans projecteur.
- Fondu des bords des découpes (largeur par côté, courbe, gamma) pour les recouvrements de projecteurs, et mire de réglage par écran (ADR 0030).
- Masques des découpes : polygone sur l'écran, inversion, bord adouci en pixels, points glissés dans la fenêtre « Sortie avancée » (ADR 0029).
- Déformation des découpes par une grille de points (1 à 32 cellules par côté), droite ou lissée par des courbes passant par les points, réglée dans la fenêtre « Sortie avancée » (ADR 0028).
- `scripts/make-app.sh` : application `Prism.app` (non signée) installée dans `~/Applications`, avec les autorisations caméra et micro ; option `--ndi`.
- Fenêtre « Sortie avancée » (menu Sortie) : écrans de la scène (nom, taille, écran du système), découpes glissées à la souris dans la composition et sur l'écran, coins déplacés pour la perspective, aperçus en direct, valeurs en pixels.
- Scène de sortie (début de la phase 4) : écrans et découpes enregistrés dans le projet, chaque découpe prend un rectangle de la composition et le pose en perspective par ses quatre coins ; le moteur dessine chaque écran, la fenêtre de sortie montre l'écran de la scène réglé sur son écran système (ADR 0027). Interface au ticket suivant.
- NDI® (option de compilation `ndi`, désactivée par défaut) : image programme publiée sur le réseau sous le nom « Prism » (menu Sortie), source du réseau reçue comme clip (« NDI®… » sur une case vide) ; bibliothèque NDI installée par l'utilisateur et chargée au lancement, non livrée (ADR 0026).
- Pad MIDI virtuel (exemple `midi-pad`, macOS) : 32 pads, 8 boutons, 8 faders et un crossfader sur des ports MIDI virtuels « Pad virtuel », allumés et déplacés par le retour de Prism, pour jouer sans contrôleur ; test de bout en bout de l'entrée et du retour MIDI par des ports virtuels.
- Sortie plein écran sur plusieurs écrans à la fois : une case à cocher par écran dans le menu Sortie, `F` rouvre les écrans de la dernière fois, `Échap` ferme toutes les sorties (ADR 0025).
- Entrée Syphon (macOS) : l'image qu'une autre application publie devient un clip (« Syphon… » sur une case vide), reconnecté si l'application redémarre (ADR 0024).
- Sortie Syphon (macOS) : l'image programme publiée sous le nom « Prism » pour les autres applications du Mac (menu Sortie > Publier sur Syphon) ; code de Syphon repris dans `third_party/syphon` (BSD), crate `prism-io-video` (ADR 0024).
- Caméras en direct : une caméra USB, intégrée ou une carte de capture vue comme caméra devient un clip (« Caméra… » sur une case vide), avec effets et tableau de bord (ADR 0023).
- Retour MIDI : les pads des clips qui jouent s'allument, bypass, solo et effets actifs aussi ; faders motorisés et bagues suivent les valeurs (menu Contrôle, ADR 0021).
- Raccourcis clavier assignables : une touche s'apprend comme une commande MIDI et agit aussi depuis la sortie plein écran (ADR 0021).
- OSC : écoute UDP (port réglable) avec adresses fixes `/prism/…` et apprentissage comme le MIDI ; envoi des valeurs (crossfader, tempo, couches) vers une tablette ; menu Contrôle (ADR 0022).
- Contrôle MIDI : apprentissage (menu Contrôle > Apprentissage MIDI, cliquer une commande puis bouger le contrôleur), fenêtre des correspondances, entrées MIDI à écouter ; clips, colonnes, couches (opacité, bypass, solo, arrêt), crossfader, tap, resync, tout arrêter, curseurs du tableau de bord, réglages et activation des effets ; correspondances enregistrées dans le projet (crate `prism-control`, ADR 0021).
- Outil `fx-bench` : temps GPU de chaque effet et générateur en 1080p ; rapport `docs/benchmarks/2026-10-17-phase-2-effets.md`.
- L'opacité d'une couche peut suivre une bande du son (menu à côté de « ~ »), aussi enregistrée dans les préréglages de couche.
- Son des clips : la piste son des vidéos est jouée sur la sortie du système, calée sur la tête de lecture (vitesse, sens, boucles, scratch), au volume du clip multiplié par l'opacité de sa couche ; fondu pendant les transitions ; « Son des clips » et volume général dans le menu Audio, volume par clip dans l'inspecteur (ADR 0020).
- Préréglages : une chaîne d'effets ou les réglages d'une couche (opacité, fusion, crossfader, transition, effets) enregistrés sous un nom et réutilisés dans tout projet (menus « Préréglages… »), fichiers JSON dans le dossier `Préréglages` à côté des préférences.
- Entrée audio (menu Audio : appareil, sensibilité) mesurée en quatre bandes (niveau, graves, médiums, aigus), vumètres à côté du tempo ; tout réglage d'effet peut suivre une bande (« Son : graves »…) sur toute sa plage (crate `prism-audio`, ADR 0019). Exemple `audio-meter`.
- Shaders ISF : un fichier `.fs` ajouté comme effet ou comme générateur (« Shader ISF… »), ses entrées devenues réglages animables ; fichier relu dès qu'il est enregistré ; deux exemples dans `examples/isf` (ADR 0018). Jusqu'à 16 réglages par effet.
- Générateur de texte : texte sur plusieurs lignes saisi dans l'inspecteur, police Ubuntu Light ou Hack, alignement, taille, position et couleur réglables et animables (ADR 0017).
- Enveloppes : une animation réglée « une fois » joue un seul cycle à chaque lancement du clip, puis garde sa dernière valeur (montée avec la rampe, aller-retour avec le triangle ou le sinus).
- Tableau de bord de 8 curseurs par clip ; un réglage d'effet du clip ou de sa couche (et d'un générateur) peut suivre un curseur sur toute sa plage. Opacité des couches animable (« ~ »).
- Générateurs : clips dessinés par le GPU sans fichier (couleur unie, dégradé, lignes, cercles, damier, bruit), créés depuis une case vide de l'inspecteur, réglables et animables comme les effets ; lignes, cercles, damier, bruit et dégradé peuvent bouger au tempo ; un réglage modifié ne relance pas le clip.
- Animation des réglages d'effet (bouton « ~ ») : sinus, triangle, rampe, carré ou aléatoire, période en temps au tempo ou en secondes, entre deux valeurs ; calculée depuis la position en temps, sans dérive (ADR 0016).
- Douze effets de plus, 18 en tout : pixellisation, postérisation, seuil, contours, décalage RVB, glitch, vague, tourbillon, mosaïque, vignette, stroboscope, colorisation ; glitch, vague et stroboscope suivent le tempo. Exemple `gallery` : planche de tous les effets sur une mire.
- Réglage des effets dans l'inspecteur : sections repliables pour la composition, la couche et le clip ; activer, monter, descendre, retirer, ajouter un effet du catalogue ; curseurs et listes de réglages, clic droit pour la valeur par défaut.
- Outil `ui-snapshot` : la fenêtre de contrôle dessinée dans une image PNG, pour vérifier la mise en page.
- Moteur d'effets (crate `prism-fx`) : chaînes d'effets GPU sur le clip, la couche et la composition, enregistrées dans le projet ; six premiers effets : couleur, inversion, transformation, miroir, kaléidoscope, flou (ADR 0015). Réglage dans l'interface au ticket suivant.
- Tempo de la composition (20 à 999 BPM, enregistré dans le projet), tap tempo (bouton et touche T), resync (bouton et touche R), voyants des temps de la mesure ; horloge de tempo sans dérive dans le moteur (crate `prism-clock`) ; fondu automatique du crossfader en temps, au tempo (ADR 0014).
- Outil `gpu-bench` : temps GPU d'une image du moteur, sans fenêtre.
- Benchmark et test d'endurance de la phase 1 (`docs/benchmarks/`) : `engine-run` tient la durée voulue, note chaque incident (saccade, images en retard) avec la pagination de la machine, relève l'empreinte mémoire et le nombre de tampons GPU, et écrit un rapport Markdown ; état du moteur enrichi (pire écart entre deux images, saccades, durée de chaque étape d'une image) ; clips de bruit HAP et HAP Q, le contenu le plus lourd, dans `make-test-clip`.
- Cmd+Q avec confirmation des modifications, écrans maintenus allumés pendant la sortie, préférences (projets récents, écran de sortie, durée du fondu), crossfader automatique vers A ou B (ADR 0011).
- Lecture H.264, ProRes et des autres codecs de macOS par AVFoundation, décodage matériel, conversion YUV sur le GPU ; 4 couches H.264 1080p60 tenues sur Apple M1 (ADR 0010). Outil `decode-speed`.
- Images fixes (PNG, JPEG) et séquences PNG (dossier joué dans l'ordre des numéros, fréquence réglable) : import par dialogue, glisser-déposer ou ligne de commande ; tous les formats passent par une même interface de source d'images (ADR 0009).
- Six modes de fusion : éclaircir, assombrir, différence, soustraction, incrustation, exclusion.
- Interface de contrôle egui (crate `prism-ui`) : grille de clips, déclenchement à la souris et au clavier, réglages des couches, crossfader, propriétés du clip (sens, vitesse, fin, entrée et sortie, scratch, points de repère), aperçu du programme, réglages de la composition, choix de l'écran de sortie, fichiers de projet, import par dialogue ou glisser-déposer, médias manquants (ADR 0008).
- Application `prism` : fenêtre de contrôle avec aperçu, sortie plein écran sur un second écran, vidéos ou projet passés en ligne de commande, raccourcis clavier (colonnes 1 à 9, Espace, F, Échap) ; sorties présentées par le thread de rendu avec synchronisation verticale (crate `prism-output`, ADR 0007).
- Moteur de lecture (crate `prism-engine`) : thread de rendu à la fréquence de la composition, lecture avant, arrière, aléatoire, pause, vitesse, boucle, aller-retour, une fois, points d'entrée et de sortie, scratch, points de repère ; un thread de décodage par clip ; fondu entre clips ; état publié pour l'interface (ADR 0006).
- Outil `engine-run` : lecture de 1 à 4 fichiers HAP en 1080p60 sans fenêtre, avec verdict de fluidité.
- Lecture des fichiers HAP, HAP Alpha, HAP Q et HAP Q Alpha (crate `prism-media`) : lecteur QuickTime/MP4 avec accès direct à toute image, décodeur de trames selon la spécification publique HAP.
- Envoi des trames HAP au GPU sans décompression sur le processeur (textures BC), conversion en texture de couche ; lecture d'un fichier HAP jusqu'au compositeur.
- Outils de test manuel : `make-test-clip` (génère des mires HAP) et `hap-check` (propriétés, vitesse, capture PNG).
- Crate `prism-render` : mixage des couches sur le GPU (wgpu, Metal), opacité, modes normal, add, multiply et screen, crossfader appliqué via la composition ; images intermédiaires en 16 bits flottants ; tests GPU comparés à une référence CPU (ADR 0004).
- Workspace Cargo et crate `prism-core` : composition (résolution, fréquence), grille couches × colonnes, crossfader A/B à trois courbes, réglages de couche (opacité, mode de fusion, solo, bypass, transition), réglages de lecture des clips, déclenchement d'un clip ou d'une colonne.
- Fichier projet `.prism` en JSON versionné : chemins relatifs au dossier du projet, écriture atomique, détection des médias manquants (ADR 0002).
- ADR 0003 : lecture vidéo native (HAP en Rust, VideoToolbox pour H.264), sans FFmpeg.
- Mise en place du dépôt : cahier des charges (`docs/SPEC.md`), règles pour Claude Code (`CLAUDE.md`), double licence MIT / Apache 2.0, `NOTICE`, `README.md`.
- Politique et attestation clean room (`docs/CLEAN_ROOM.md`), registre des sources (`docs/SOURCES.md`), dossiers `docs/observations/`, `docs/decisions/` et `docs/journal/`.
- Guide de contribution avec DCO, modèles de pull request et de tickets.
- CI GitHub Actions : contrôle clean room, vérification DCO, format, clippy, tests et compilation release sur macOS, `cargo-deny`.
