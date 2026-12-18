# 0054 – Rendu des tracés vectoriels

- Date : 2026-12-16
- Statut : Acceptée

## Contexte

L'étape 1 du chantier vectoriel (ADR 0053) a posé le modèle de scènes. Il faut maintenant dessiner une scène sur la sortie, à 60 images/s, sans bloquer l'interface, avec une image de programme que le mapping existant (`StageRenderer`) sait déjà lire.

## Décision

- **Tessellation sur le processeur** avec `lyon` 1 (MIT OR Apache-2.0) : `fill_mesh` (règle non nulle) et `stroke_mesh` (largeur, extrémités, jonctions) transforment les points d'ancrage en triangles, tolérance de 0,25 pixel de la scène. Un tracé dégénéré ou à coordonnée non finie donne un maillage vide.
- **Liste de dessin** (`draw_list`) : parcours de l'arrière vers l'avant, éléments et groupes invisibles ignorés avec leurs enfants, opacité des groupes multipliée à celle des enfants, transformations composées, couleur prémultipliée. Les dégradés sont évalués par sommet (exact pour deux arrêts). Les fonds `Source` ne dessinent rien avant l'étape 6.
- **Cache** (`MeshCache`) : les triangles d'un tracé sont gardés d'une image à l'autre et recalculés seulement quand ses points, sa fermeture ou le style de son trait changent.
- **Rendu GPU** (`VectorRenderer`, crate `render`) : un seul appel de dessin indexé, mélange en alpha prémultiplié, cible vidée en transparent, anticrénelage 4× avec résolution quand l'adaptateur le permet pour `Rgba16Float` (sinon sans).
- **Moteur** : `Command::SetScenes` et `Command::ShowScene`. Tant qu'une scène est affichée, elle remplace le mélange de la grille dans l'image de programme, dont la taille suit celle de la scène. Découpes, écrans, 3D et sorties lisent cette image comme avant.
- **Application** : le projet ouvert envoie ses scènes au moteur et montre la première. `Document` garde les scènes et les enregistre ; elles ne sont pas encore dans l'historique d'annulation (étape 3).

## Options écartées

- Rasteriser les tracés sur le processeur : trop lent dès que les formes bougent.
- Évaluer les courbes dans un shader : plus complexe, et le contour demande de toute façon de la géométrie.

## Conséquences

- Hors de cette étape : fonds animés (étape 6), modes de fusion et effets par élément (étapes 6 et 7), masques d'écrêtage (étape 5), pointillés. Une scène qui les demande s'affiche sans eux, sans erreur.
- `MeshCache` ne purge pas les éléments supprimés : l'entrée reste jusqu'à la fermeture. À corriger avec l'édition (étape 3).
- La taille de l'image de programme change avec la scène affichée : les sorties qui dépendent d'une taille fixe devront la relire.
