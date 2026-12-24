# P29-009 (#322) — pipeline commun et suivi

**PENDING DEV / CI distante.** Vérification lecture seule du backlog GitHub
le 24/12/2026 : 47/47 tickets P29-001..047 (#314..360), 47 identifiants
distincts, 47 ouverts et assignés, 46 P0 et 1 P1 conditionnel (#340).
Jalon socle (ID 26) : 9 ; jalons suivants (28,29,30,31,32,33) :
5,6,5,6,5,11. Aucun doublon créé, aucune clôture ni changement de label.
#193–195 historiques conservés, #95/#144/#205 réutilisés.

## Vérification locale réellement exécutée (Linux x86_64, Rust 1.100.1)

```sh
cargo test --offline --locked --manifest-path crates/diskforge-domain/Cargo.toml
cargo fmt --manifest-path crates/diskforge-domain/Cargo.toml -- --check
cargo run --offline --locked --manifest-path crates/diskforge-domain/Cargo.toml --example homecloud_fixture
```

74 tests domaine passés, zéro échec, dont 7 spécifiques HomeCloud
(5 contrats et 2 intégrations artificielles) ; mini-exercice séparé 2/2,
build CLI et fmt verts, aucun lockfile changé. Pas de nouvelle dépendance.
La CI commune contient déjà les tests du crate domaine (Linux et Windows
ARM64), donc pas de workflow concurrent, runner/port ni déclencheur ajouté.
Ce socle n'a modifié ni UI, ni Tauri, ni API active ; build desktop et CI
GitHub non déclenchés par ces branches. Tests Linux ne prouvent pas la
compatibilité Windows ni le serveur et PostgreSQL réels.

Après validation DEV : revoir backlog/branches, ouvrir PR par ticket vers
dev, vérifier CI existante et tests Windows, choix serveur/DB/VM et
permissions, vérifier le mini-exercice et la licence. Pas de release
automatique. La suite P29-010..047 dépend de ces gates ; aucun nouveau
ticket par ce document.

## Mapping vérifié

| Issue GitHub | ID original | ID jalon | Labels |
|---|---|---:|---|
| [#314](https://github.com/LylianMichel/DiskForge/issues/314) | P29-001 | 26 | learning, P0, responsable: DEV |
| [#315](https://github.com/LylianMichel/DiskForge/issues/315) | P29-002 | 26 | P0, responsable: DEV, setup |
| [#316](https://github.com/LylianMichel/DiskForge/issues/316) | P29-003 | 26 | P0, setup, responsable: IA |
| [#317](https://github.com/LylianMichel/DiskForge/issues/317) | P29-004 | 26 | learning, P0, responsable: DEV |
| [#318](https://github.com/LylianMichel/DiskForge/issues/318) | P29-005 | 26 | P0, setup, responsable: IA |
| [#319](https://github.com/LylianMichel/DiskForge/issues/319) | P29-006 | 26 | P0, architecture, responsable: PARTAGÉ |
| [#320](https://github.com/LylianMichel/DiskForge/issues/320) | P29-007 | 26 | P0, responsable: IA, test |
| [#321](https://github.com/LylianMichel/DiskForge/issues/321) | P29-008 | 26 | P0, responsable: PARTAGÉ, research, sécurité |
| [#322](https://github.com/LylianMichel/DiskForge/issues/322) | P29-009 | 26 | P0, responsable: PARTAGÉ, project, CI |
| [#323](https://github.com/LylianMichel/DiskForge/issues/323) | P29-010 | 28 | P0, responsable: PARTAGÉ, sécurité |
| [#324](https://github.com/LylianMichel/DiskForge/issues/324) | P29-011 | 28 | P0, responsable: IA, backend, métier |
| [#325](https://github.com/LylianMichel/DiskForge/issues/325) | P29-012 | 28 | P0, responsable: IA, backend, data |
| [#326](https://github.com/LylianMichel/DiskForge/issues/326) | P29-013 | 28 | P0, responsable: PARTAGÉ, sécurité |
| [#327](https://github.com/LylianMichel/DiskForge/issues/327) | P29-014 | 28 | P0, responsable: DEV, QA, milestone |
| [#328](https://github.com/LylianMichel/DiskForge/issues/328) | P29-015 | 29 | P0, responsable: IA, backend, métier |
| [#329](https://github.com/LylianMichel/DiskForge/issues/329) | P29-016 | 29 | P0, responsable: IA, backend, métier |
| [#330](https://github.com/LylianMichel/DiskForge/issues/330) | P29-017 | 29 | P0, responsable: PARTAGÉ, sécurité |
| [#331](https://github.com/LylianMichel/DiskForge/issues/331) | P29-018 | 29 | P0, responsable: IA, backend, métier |
| [#332](https://github.com/LylianMichel/DiskForge/issues/332) | P29-019 | 29 | P0, responsable: IA, backend, métier |
| [#333](https://github.com/LylianMichel/DiskForge/issues/333) | P29-020 | 29 | P0, responsable: DEV, QA, milestone |
| [#334](https://github.com/LylianMichel/DiskForge/issues/334) | P29-021 | 30 | P0, responsable: PARTAGÉ, backend, métier |
| [#335](https://github.com/LylianMichel/DiskForge/issues/335) | P29-022 | 30 | P0, responsable: IA, frontend |
| [#336](https://github.com/LylianMichel/DiskForge/issues/336) | P29-023 | 30 | P0, responsable: IA, backend, métier |
| [#337](https://github.com/LylianMichel/DiskForge/issues/337) | P29-024 | 30 | P0, responsable: PARTAGÉ, sécurité |
| [#338](https://github.com/LylianMichel/DiskForge/issues/338) | P29-025 | 30 | P0, responsable: DEV, QA, milestone |
| [#339](https://github.com/LylianMichel/DiskForge/issues/339) | P29-026 | 31 | P0, responsable: PARTAGÉ, sécurité |
| [#340](https://github.com/LylianMichel/DiskForge/issues/340) | P29-027 | 31 | responsable: PARTAGÉ, backend, métier, conditionnel, P1 |
| [#341](https://github.com/LylianMichel/DiskForge/issues/341) | P29-028 | 31 | P0, responsable: PARTAGÉ, backend, métier |
| [#342](https://github.com/LylianMichel/DiskForge/issues/342) | P29-029 | 31 | P0, responsable: IA, backend, métier |
| [#343](https://github.com/LylianMichel/DiskForge/issues/343) | P29-030 | 31 | P0, responsable: IA, backend, métier |
| [#344](https://github.com/LylianMichel/DiskForge/issues/344) | P29-031 | 31 | P0, responsable: DEV, QA, milestone |
| [#345](https://github.com/LylianMichel/DiskForge/issues/345) | P29-032 | 32 | P0, responsable: PARTAGÉ, sécurité |
| [#346](https://github.com/LylianMichel/DiskForge/issues/346) | P29-033 | 32 | P0, responsable: IA, backend, data |
| [#347](https://github.com/LylianMichel/DiskForge/issues/347) | P29-034 | 32 | P0, responsable: PARTAGÉ, sécurité |
| [#348](https://github.com/LylianMichel/DiskForge/issues/348) | P29-035 | 32 | P0, responsable: IA, backend, métier |
| [#349](https://github.com/LylianMichel/DiskForge/issues/349) | P29-036 | 32 | P0, responsable: DEV, QA, milestone |
| [#350](https://github.com/LylianMichel/DiskForge/issues/350) | P29-037 | 33 | P0, responsable: PARTAGÉ, release, build |
| [#351](https://github.com/LylianMichel/DiskForge/issues/351) | P29-038 | 33 | P0, responsable: PARTAGÉ, backend, métier |
| [#352](https://github.com/LylianMichel/DiskForge/issues/352) | P29-039 | 33 | P0, responsable: IA, backend, métier |
| [#353](https://github.com/LylianMichel/DiskForge/issues/353) | P29-040 | 33 | P0, responsable: IA, test, qualité |
| [#354](https://github.com/LylianMichel/DiskForge/issues/354) | P29-041 | 33 | P0, responsable: IA, backend, métier |
| [#355](https://github.com/LylianMichel/DiskForge/issues/355) | P29-042 | 33 | P0, responsable: DEV, QA, milestone |
| [#356](https://github.com/LylianMichel/DiskForge/issues/356) | P29-043 | 33 | P0, responsable: PARTAGÉ, test E2E |
| [#357](https://github.com/LylianMichel/DiskForge/issues/357) | P29-044 | 33 | P0, responsable: PARTAGÉ, sécurité |
| [#358](https://github.com/LylianMichel/DiskForge/issues/358) | P29-045 | 33 | P0, responsable: PARTAGÉ, release |
| [#359](https://github.com/LylianMichel/DiskForge/issues/359) | P29-046 | 33 | P0, responsable: IA, docs, release |
| [#360](https://github.com/LylianMichel/DiskForge/issues/360) | P29-047 | 33 | P0, responsable: DEV, release |
