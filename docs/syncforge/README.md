# SyncForge — module DiskForge Ultimate

**Squelette documentaire P14-003 (#138), NON INTÉGRÉ.** Gate FileForge #135 et contrat frontières #145 PENDING. Référence [P07-003](https://github.com/LylianMichel/DiskForge/issues/3). Le dépôt DiskForge est unique : conserver son [README](../../README.md), .gitignore, CI, lockfiles, architecture, licence et tickets existants. Aucun nouveau dépôt, crate autonome ou installateur.

- [Objectif](objectif.md) — #136.
- [Setup réutilisé](setup.md) — #137.
- [Exercice pur](../../exercises/syncforge-fixture-demo/README.md) — #139.
- #140–145 préciseront squelette dormant, contrats et environnement fictif ; aucune création de route/IPC ni action réelle dans ce ticket.

## Organisation proposée (à confirmer par l'intégration future)

```text
DiskForge/
  crates/diskforge-domain/     # règles pures manifestes/versions/plans, futur
  crates/diskforge-scanner/    # scanner et agrégats communs, déjà existant
  crates/diskforge-native/     # index/contrôle de racine/opérations communs
  src-tauri/                   # frontière IPC existante, aucun nouveau droit
  src/                         # shell/DA Stitch, module SyncForge désactivé
  docs/syncforge/              # documentation dédiée
  exercises/syncforge-fixture-demo/  # exercice autonome sans E/S
  tests/                       # suites futures en fixtures, pas de réseau
  data/syncforge-fixture/      # emplacement fictif ignoré si nécessaire
```

Les composants sont proposés, pas créés ici. Ne dupliquer ni scanner, ni cache, ni moteur de transfert, ni FileForge. Les flags existants `syncforge`, `sync_pairing`, `sync_remote_delete`, `backup_versions` ont été confirmés OFF au commit de référence #90 8e5cfd59 ; ne pas les activer.

## Protection des données

Le `.gitignore` existant au même commit comporte `data/`, `scans/`, `exports/`, `.env*` (hors exemple), `*.sqlite3`, `*.pem`, `*.key`, `*.pfx`, `*.p12` et caches de compilation. Tous futurs fichiers de travail fictifs et sidecars doivent rester dans `data/syncforge-fixture/` ignoré. Ne jamais déposer une clé, un code d'appairage, une vraie base, un manifeste utilisateur, un fichier personnel, une IP réelle ou un rapport brut dans Git. Un gitignore ou une recherche de noms n'est pas un audit complet.

Contrôles en lecture seule, au moment du checkout validé :

```text
git status --short --branch
git rev-parse --show-toplevel
git check-ignore -v --no-index data/syncforge-fixture/sample.sqlite3 data/syncforge-fixture/sample.sqlite3-wal data/syncforge-fixture/sample.txt
git ls-files -- README.md .gitignore LICENSE
```

Le README FileForge #89 avait prouvé ces garde-fous sur son propre dossier de fixtures ; contrôle équivalent proposé pour SyncForge. Le fichier LICENSE au commit #90 est présent mais vide (vérifié) : licence souhaitée à décider par DEV, visibilité actuelle à confirmer ; aucun changement de visibilité, aucune publication ni licence ajoutée sans accord. Aucune branche, PR, merge ou clôture dans cette préparation.

## État

Documentation et exercice exclusivement synthétique. Vérification réelle du dépôt final et choix licence/visibilité : PENDING DEV. Pas de second dépôt, pas de synchronisation, réseau, appairage, partage, action réelle ni IPC.

## Preuve cloud de préparation

Le contrôle `git check-ignore -v --no-index` exécuté sur une copie de référence contenant le blob .gitignore exact `271074e7793bc24e0e1e6ed231529bd117112eb6` a retourné `.gitignore:23:data/` pour tous les trois chemins proposés, y compris sidecar SQLite. `git ls-files -- README.md .gitignore LICENSE` a retourné les trois noms suivis. Aucun fichier fictif ou réel n'a été créé dans cette copie. Ce contrôle ne remplace ni l'audit de secrets, ni la vérification du futur SHA intégré SyncForge, ni la décision de visibilité/licence DEV.

## Squelette CLI : vérification cloud P14-005 (#140)

Depuis la racine du dépôt, avec Rust stable et les dépendances verrouillées :

```sh
cargo run --locked --manifest-path crates/diskforge-domain/Cargo.toml --example syncforge_fixture
```

Le 24 décembre 2026, la commande équivalente `cargo run --offline --locked --example syncforge_fixture` a été exécutée dans le crate reconstitué à partir des 16 blobs source/manifeste/exemple exacts du merge synthétique initial de la PR #285 (`b3d4912bdc2b6a8d4e0e01de7853f62b3c4a6244`), avec Rust stable Linux x64. Code de sortie 0, résultat :

```text
SyncForge — Maquette dry-run : données fictives, aucune synchronisation.
```

Il ne s'agit pas d'une interface Tauri, d'une connexion réseau ni d'un mécanisme de synchronisation réelle. Les gates humaines et l'activation restent PENDING.
