# FileForge — module DiskForge Ultimate

**Squelette documentaire P11-003 (#89)**, pas un nouveau projet Git. Référence : [P07-003](https://github.com/LylianMichel/DiskForge/issues/3). Le dépôt existant est unique ; garder son [README](../../README.md), son `.gitignore`, les lockfiles, sa CI et son architecture.

- [Objectif du module](objectif.md) — P11-001.
- [Setup réutilisé](setup.md) — P11-002.
- [Mini-exercice fictif](../../exercises/fileforge-fixture-demo/README.md) — P11-004.

## Organisation proposée, non créée à ce stade

```text
DiskForge/
  crates/diskforge-domain/      # types communs
  crates/diskforge-scanner/     # lecture et agrégats partagés
  crates/diskforge-native/      # index et opérations partagés
  src-tauri/                    # dialogue natif + frontière IPC unique
  src/                          # UI modulaire React/TypeScript + DA actuelle
  docs/fileforge/               # documentation propre au module
  exercises/fileforge-fixture-demo/  # exercice isolé, sans intégration réelle
  tests/                        # suites existantes + futures tests FileForge
  data/fileforge-fixture/       # emplacement fictif ignoré, si nécessaire
```

Cette proposition ne crée ni second dépôt, ni crate/app Tauri autonome, ni workflow parallèle. Les composants effectivement retenus seront précisés par P11-005/006 et les contrats #80–83.

## Protection des données

Le `.gitignore` existant exclut notamment `node_modules/`, `target/`, `data/`, `scans/`, `exports/`, `.env*` (hors exemple), `*.sqlite3`, `*.pem`, `*.key`. Placer tous les éventuels fichiers de travail et sidecars dans le dossier `data/fileforge-fixture/` ignoré plutôt que dans les sources. Un vrai secret ne doit jamais être introduit dans Git, même si le fichier est ignoré ; ne pas ajouter de snapshot de PC, de DB ou de logs utilisateur.

Contrôles en lecture seule après checkout :

```text
git status --short --branch
git rev-parse --show-toplevel
git check-ignore -v data/fileforge-fixture/sample.sqlite3 data/fileforge-fixture/sample.sqlite3-wal data/fileforge-fixture/sample.txt
git ls-files
```

Contrôler le diff des seuls fichiers concernés avant commit ; un contrôle par nom de fichier ou un gitignore n'est **pas** un audit complet des secrets. Les données de l'exercice sont des constantes fictives.

## Visibilité, licence et décisions

La présence d'un fichier `LICENSE` seul ne prouve pas une licence : au candidat 0a12c731, ce fichier est vide. Ne pas adopter une licence, changer la visibilité ni publier/open-sourcer le dépôt sans décision DEV.

- Dossier existant : DiskForge (confirmé dans le dépôt cloud de référence).
- Visibilité effective et licence souhaitée : EN ATTENTE de confirmation DEV.
- P11-001/002, gate #86 : à valider avant clôture de #89.
- Process : une branche par ticket, PR vers dev ; après validation du sprint, dev → main. Aucun push/PR/merge de cette préparation.

Le module ne remplace ni les associations de fichiers ni Windows Explorer ; installation et packaging restent communs à DiskForge.

## Preuve de préparation cloud

Le contrôle `git check-ignore -v --no-index` sur les trois chemins de fixture a retourné `.gitignore:23:data/` pour chacun, y compris le sidecar SQLite. `git ls-files -- README.md .gitignore LICENSE` a confirmé les trois fichiers suivis ; le contrôle de noms suivis pour `.env`, `.sqlite/.sqlite3/.db`, `.pem/.key/.pfx/.p12` n'a rien trouvé sur la copie consultée. Ce contrôle heuristique ne garantit pas l'absence de secrets dans le contenu et doit être rejoué sur le SHA final. Aucun fichier de données réelle n'a été ajouté ni lu.

## Démarrage du squelette intégré (P11-005 / #91)

Le module FileForge reste dans DiskForge Ultimate et réutilise le crate métier pur `diskforge-domain` ; aucune nouvelle application ni aucun dépôt, installateur, dépendance ou verrou de version autonome. Aucune commande IPC, capacité Tauri, interface ou flag existant(e) n'est modifié(e). La V2 n'est pas livrée.

Depuis la racine du dépôt, démarrage de l'exemple isolé :

```sh
cargo run --locked --offline --manifest-path crates/diskforge-domain/Cargo.toml --example fileforge_fixture
```

L'exemple affiche `FileForge` et indique clairement que les données sont fictives. Il ne consulte pas le système de fichiers de la personne, ni le réseau. Cargo peut créer des artefacts de compilation dans le répertoire de développement. Le manifeste existant et son Cargo.lock restent inchangés (aucune dépendance ajoutée). Référence des commandes : [Cargo Book](https://doc.rust-lang.org/cargo/commands/cargo-run.html).

Base de préparation locale : candidat DiskForge classique `1dcdf5b7`, en attente du socle S8 intégré. Le rattachement au contrat IPC et aux chemins autorisés #80–81 viendra avec les tickets suivants ; aucune route historique n'est remplacée.

## Navigation native partielle — DFU-013 (#107)

Voir [le branchement et la recette de navigation réelle](../ultimate/DFU-013-navigation-native.md).
Dans Tauri, l'Explorateur peut proposer FileForge en lecture seule après choix
natif explicite d'une racine locale. Les modules complets FileForge / SyncForge,
la recherche FileForge et les opérations restent hors release.
