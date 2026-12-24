# P11-009 (#95) — Tableau de suivi et CI partagés

**Préparation, pas validation du sprint.** Dépend de P11-008 (#94) et de la porte S8 DFU-011 (#86). La roadmap Ultimate du 23 décembre (§7, §10.3, P11-009) réutilise la CI de P07-009 (#9). Ne pas créer un second projet Git, pipeline, installateur ou doublon d'issue.

## Inventaire GitHub du 24/12/2026

Dépôt vérifié en lecture seule : [LylianMichel/DiskForge](https://github.com/LylianMichel/DiskForge). Les 10 issues du sprint de préparation et le milestone ID 10 existent déjà. Toutes ces issues étaient ouvertes au relevé ; aucune n'est clôturée par ce document. Le numéro 10 est l'identifiant GitHub du milestone dont le libellé de roadmap est Sprint 9 — V2.0 — FileForge : préparation.

| Référence originale | Issue | Dépendance directe (en plus de #86) | Labels existants | Responsable |
|---|---|---|---|---|
| P11-001 | [#87](https://github.com/LylianMichel/DiskForge/issues/87) | — | learning, P0, responsable: DEV | DEV |
| P11-002 | [#88](https://github.com/LylianMichel/DiskForge/issues/88) | #87 | setup, P0, responsable: DEV | DEV |
| P11-003 | [#89](https://github.com/LylianMichel/DiskForge/issues/89) | #88 | setup, P0, responsable: IA | IA |
| P11-004 | [#90](https://github.com/LylianMichel/DiskForge/issues/90) | #89 | learning, P0, responsable: DEV | DEV |
| P11-005 | [#91](https://github.com/LylianMichel/DiskForge/issues/91) | #90 | setup, P0, responsable: IA | IA |
| P11-006 | [#92](https://github.com/LylianMichel/DiskForge/issues/92) | #91 | architecture, P0, responsable: PARTAGÉ | PARTAGÉ |
| P11-007 | [#93](https://github.com/LylianMichel/DiskForge/issues/93) | #92 | test, P0, responsable: IA | IA |
| P11-008 | [#94](https://github.com/LylianMichel/DiskForge/issues/94) | #93 | research, sécurité, P0, responsable: PARTAGÉ | PARTAGÉ |
| P11-009 | [#95](https://github.com/LylianMichel/DiskForge/issues/95) | #94 | project, CI, P0, responsable: PARTAGÉ | PARTAGÉ |
| DFU-012 | [#96](https://github.com/LylianMichel/DiskForge/issues/96) | #87–95 | architecture, intégration, P0, responsable: PARTAGÉ | PARTAGÉ |

P07-009 (#9) est fermé et reste inchangé. Le nouveau travail vérifie l'adaptation FileForge, pas la réouverture ou la duplication du ticket historique. [Vue milestone S9](https://github.com/LylianMichel/DiskForge/milestone/10) à utiliser pour le suivi du backlog. L'assignation aux PR et les transitions du tableau sont à confirmer sur GitHub au moment de publier chaque issue ; l'inventaire des issues ne prouve pas une colonne Project ni une validation.

Process prévu : une branche par ticket, PR vers `dev`, labels et milestone appropriés, assignation LylianMichel à la PR, revue/tests, puis clôture sur preuves et dev → main seulement après validation du sprint. Préparation locale sans push/PR/merge. Le développeur valide le carnet de tickets et autorise la création distante ; ne pas créer les issues déjà présentes.

## CI commune

Réutiliser `.github/workflows/ci.yml` et ses runners existants ; aucune permission ajoutée, aucune nouvelle action GitHub, aucun nouveau workflow. Les tests FileForge font partie de `diskforge-domain`, sans dépendance supplémentaire ni verrou autonome. La CI Linux exécute déjà les tests du domaine ; ajouter la commande de démonstration **purement fictive** (sortie FileForge). Windows ARM64 exécute également les tests du domaine et ce même exemple, en plus de conserver tous les tests scanner/natif/build Tauri existants. Vérifier le verrou existant du domaine. Ne jamais activer une opération native, lancer une modification du disque ou élargir les gardes des jobs de smoke.

Depuis le dépôt unique :

```sh
cargo fmt --manifest-path crates/diskforge-domain/Cargo.toml --all -- --check
cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml
cargo run --locked --manifest-path crates/diskforge-domain/Cargo.toml --example fileforge_fixture
cargo build --locked --manifest-path crates/diskforge-domain/Cargo.toml --all-targets
npm run build
npm run test:frontend
```

Hors réseau, utiliser `--offline` pour Cargo uniquement si le cache des dépendances verrouillées est disponible. Ne pas reconfigurer les lockfiles, ne pas introduire de dépôt ou installer FileForge à part. Les tests métier simulés n'ont aucune permission sur un vrai disque ; le dossier cible produit de Cargo est un artefact local de compilation.

## Preuves et portes

- Les issues #87–96 et #9 ont été consultées et leurs labels, priorités et milestone vérifiés au relevé.
- Le check local du domaine, du CLI de fixture et du formatage est décrit dans la preuve locale de cette préparation. Ce résultat ne prouve ni l'intégration du futur S8 ni le démarrage natif FileForge.
- CI réelle sur PR #95 après #86 et #87–94 : **à effectuer**. Joindre l'URL et SHA de la CI verte, ou expliquer le blocage. Les tests existants P07 doivent rester présents, y compris Windows et front.
- Vérification DEV des prérequis, de l'architecture cible, de la licence/visibilité (ne pas les modifier), des colonnes du tableau si nécessaire, et validation explicite du sprint : **en attente**.

### Contrôle local sur base exacte #94

Le 24/12/2026, reprise de #94 (commit distant ef02624235730a1196f0a2f33f17b0e2fa1c3f8b, arbre d98b56375cffcb9853e0301d85e2561fa8fd46ef) dans le cloud : 20/20 tests Rust du domaine (13 historiques + 7 FileForge), CLI fictive (4 entrées à la racine), build tous targets du crate et rustfmt réussis hors réseau. YAML CI valide, mêmes deux jobs et permissions contents: read ; les commandes PowerShell Windows vérifient explicitement leurs codes de sortie. CI réelle de la branche/PR et validations développeur restent en attente. Aucun lancement natif, changement de permission, accès PC ou action sur les issues.
