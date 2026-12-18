# 0074 – Raccourcis, Correspondances, À propos et panneau des découpes

- Date : 2026-12-17
- Statut : Acceptée

## Contexte

Quatre fenêtres gardaient l'ancien style (grilles, cases, petits boutons à signe). La liste des raccourcis était périmée : elle annonçait « + / − » et « Maj + C » (retirés avec la plume unique, ADR 0064) et ne disait rien de Cmd + V, Cmd + A, Suppr ni du zoom.

## Décision

- **Raccourcis** : `SHORTCUT_GROUPS`, par thème (Outils, Édition, Objet, Affichage, Scènes et sortie, Projet) à la place de `SHORTCUT_HELP`. Chaque touche est dessinée en capuchon, un champ filtre par touche ou par action. Un test vérifie qu'aucune touche n'est listée deux fois et qu'aucune ancienne touche ne revient.
- **Correspondances MIDI** : compteur, « Tout retirer », une ligne par correspondance (source → commande, « − » nu), commandes à apprendre en pastilles (allumée pendant l'attente du contrôleur).
- **À propos** : nom, version, licence, mention de non-affiliation.
- **Découpes** (Sortie avancée) : Entrée, Sortie, Déformation, Fondu des bords et Masque deviennent des sections repliables comme le panneau de droite ; miroirs et masque en pastilles à bascule. Le masque est replié par défaut.

## Reporté

Liste des objets 3D et onglet Lumière (DMX) de Sortie avancée ; fenêtre Timecode ; dialogues de confirmation.
