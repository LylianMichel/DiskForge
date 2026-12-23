# DiskForge

Projet 07/31 — application de gestion et d’analyse du stockage.

DiskForge a pour objectif de repérer les gros fichiers et les doublons, visualiser l’espace occupé et préparer des transferts vérifiés. Le développement commence par des données fictives, en lecture seule.

## Périmètre

- Stack cible : Rust, Tauri 2, React/TypeScript et SQLite.
- Cible initiale : Windows 11 ; les autres systèmes ne sont pas encore validés.
- Aucune suppression automatique, modification système, ni migration forcée de jeux.

Le [cahier des charges](docs/07-diskforge.md) et les [objectifs](docs/Objectif.md) détaillent le projet. Le produit est en préparation (Sprint 0), pas une application prête à l’emploi.

## Collaboration

Une branche `feat/P07-NNN-description` par ticket et une pull request vers `dev`. À la fin du sprint, une PR `dev` vers `main` après validation.
Ne versionner ni données personnelles, ni secrets, ni résultats de scans réels.

La licence reste à choisir explicitement par le propriétaire du dépôt ; le fichier LICENSE actuel est vide.
