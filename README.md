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

## Démarrage

Installer les [prérequis officiels Tauri 2](https://tauri.app/start/prerequisites/) : Rust stable, Node.js LTS (22.12+ ou 24), npm et les outils natifs de l’OS. Sous Windows ARM64 : WebView2 et Visual Studio Build Tools avec développement Desktop C++, MSVC ARM64, SDK Windows. Redémarrer le terminal après installation.

Le squelette officiel a été généré avec :

```sh
npm create tauri-app@4.7.5 diskforge-scaffold -- --template react-ts --manager npm --identifier com.diskforge.app --yes
```

Puis, dans le dépôt :

```sh
npm ci
npm run build
npm run dev
npm run tauri dev
npm run tauri build -- --no-bundle
```

`npm run dev` ouvre uniquement l’aperçu web (à l’adresse http://localhost:1420). `npm run tauri dev` démarre l’application desktop. Les versions exactes des dépendances sont verrouillées dans package-lock.json et src-tauri/Cargo.lock.

Vérifié en Linux x86_64 : Node 24.24.0, npm 11.21.3, Rust stable 1.100.1 ; npm ci et npm run build réussis. L’application native nécessite WebKitGTK côté Linux (absent de l’environnement cloud) et reste à ouvrir et valider sur Windows. Aucun scan ni transfert réel.

## Vérifier avant une pull request

```sh
npm run check
git diff --check
git status
```

La commande vérifie la compilation React/TypeScript, le formatage Rust des trois crates et les tests Rust verrouillés. La compilation desktop complète doit être exécutée sur l’OS cible avec les prérequis Tauri installés. Voir [preuves de vérification](docs/verification-sprint0.md).
