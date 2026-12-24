# DFU-012 (#96) — Préparation intégrée de FileForge

**Préparation, porte non franchie.** DFU-011 (#86), P11-001 à P11-009 (#87–95) sont des dépendances obligatoires. Ce document trace les critères et les fichiers à intégrer dans le dépôt DiskForge existant ; il n'annonce pas une V2.0, une activation de FileForge ou une migration réelle. Une PR par ticket vers dev, conservation des individus et de l'historique, validation de sprint puis dev → main.

## Correspondance des critères P11 et P07

| Référence FileForge / issue | Réutilisation P07 | Adaptation et preuve à joindre |
|---|---|---|
| P11-001 / #87 | P07-001 / #1 | `docs/fileforge/objectif.md` : besoin explorateur, scénario fictif et exclusions ; choix DEV. |
| P11-002 / #88 | P07-002 / #2 | `docs/fileforge/setup.md` : Rust/Cargo, Node/npm, Tauri, MSVC ARM64/x64, SQLite, versions réelles à confirmer sur cible ; aucun second outillage. |
| P11-003 / #89 | P07-003 / #3 | README + .gitignore + Git existants et documentation module `docs/fileforge/README.md`, aucune donnée réelle ; visibilité/licence à valider DEV. Ne pas écraser le README module préparé par #89 lors de #91 : réunir sections. |
| P11-004 / #90 | P07-004 / #4 | `exercises/fileforge-fixture-demo/{README.md,main.rs}` : mini-exercice Rust fictif, explication par DEV, pas d'intégration système. |
| P11-005 / #91 | P07-005 / #5 | CLI de fixture sous `crates/diskforge-domain/examples/fileforge_fixture.rs`, bannière FileForge et données fictives ; pas de nouvelle application. |
| P11-006 / #92 | P07-006 / #6 | `crates/diskforge-domain/src/fileforge/{mod.rs,models.rs,fixture.rs}` + `docs/fileforge/contracts.md` : réemploi EntryKind, IDs d'observation, contrats de catalogue et intents sans autorité, pas d'IPC. |
| P11-007 / #93 | P07-007 / #7 | `crates/diskforge-domain/tests/fileforge_foundation.rs` + `docs/fileforge/testing.md` : happy path et invalides, formatage/build, cycle Git. |
| P11-008 / #94 | P07-008 / #8 | `crates/diskforge-domain/tests/fileforge_adapter_refusals.rs` + `docs/fileforge/integrations.md` : mocks et refus d'accès, annulation et indisponibilité, pas de réseau/API réelle. |
| P11-009 / #95 | P07-009 / #9 | `docs/fileforge/ci-backlog.md` : inventaire GitHub, CI et milestone existants. `.github/workflows/ci.yml` reste unique ; tests du domaine et CLI de fixture. |

La correspondance repose sur les issues GitHub et la roadmap `32-diskforge-ultimate.md` (R2 préparation, DFU-012, annexe P11-001–009). Ne supprimer, déplacer ni renuméroter aucun ticket ni Markdown original.

## Contrat et test de parcours

```mermaid
flowchart TD
    C[CLI exemple / tests FileForge] --> D[Crate métier commun diskforge-domain]
    D --> M[Types FileForge et EntryKind réutilisé]
    M --> F[FixtureCatalog : données stables fictives]
    M --> I[OperationIntent : indisponible]
    M -. Futur adaptateur validé .-> N[Frontière native / IPC S8]
    N -. Tickets postérieurs .-> P[Moteur partagé de chemins et tâches]
```

Le test `crates/diskforge-domain/tests/fileforge_preparation_gate.rs` relie pagination, métadonnées, références uniques, navigation de fixture, onglet et favori, index fictif et refus d'opérations. Il distingue zéro d'une mesure inconnue, refuse une racine étrangère et la navigation d'un lien, vérifie que les intentions de copie/suppression ne sont pas exécutées et que les observations restent identiques. Il ne consulte aucun fichier ni réseau. La future intégration native doit relier le catalogue à #80–81 (contrats et racines autorisées) puis #82–83 (index et moteur d'opérations), sans transformer les IDs en autorisations ni dupliquer le moteur. S8 doit être intégré et revu avant ce rattachement ; les flags restent désactivés.

## Recette sur la base intégrée

1. Vérifier DFU-011 ouverte/fermée selon la décision authentique du développeur ; ne pas fermer #96 si #86 ou l'un des P11 manque.
2. Appliquer et relire les PR #87–95 dans l'ordre, préserver la documentation du dépôt existant et le README module ; inscrire les SHA des PR réelles.
3. Vérifier `git status`, `git diff` et lockfiles. Aucun second dépôt, installateur, crate autonome, workflow ou permission. Préparer les tests du domaine et la CI de #95 ; ne pas élargir les gardes des scripts d'installation éphémères.
4. Exécuter depuis la racine :

```sh
cargo fmt --manifest-path crates/diskforge-domain/Cargo.toml --all -- --check
cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml --test fileforge_preparation_gate
cargo run --locked --manifest-path crates/diskforge-domain/Cargo.toml --example fileforge_fixture
cargo build --locked --manifest-path crates/diskforge-domain/Cargo.toml --all-targets
```

5. Rejouer le pipeline existant (front, Rust, scanner et frontières IPC, Tauri Windows ARM64), avec même SHA final. Aucun lancement de mutation utilisateur. Vérifier que les versions, dépendances et anciens parcours restent inchangés. L'exemple du domaine n'est ni une application native ni une mesure réelle d'un support.
6. Joindre les preuves DEV (objectif, environnement, mini-exercice, permission et revue) ; la CI verte ne remplace pas ces critères.

## Preuves à renseigner avant clôture

| Champ | État |
|---|---|
| PR intégrées P11-001–009 et issue #86 validée | EN ATTENTE |
| Tests cloud sur base intégrée / SHA final / CI réelle | EN ATTENTE |
| Commande CLI et fixture contractuelle sur base locale de préparation | Voir preuve de préparation ; ne couvre pas S8 ni le PC |
| Validation outils et apprentissage DEV / droits et intégrations | EN ATTENTE |
| Revue absence deuxième dépôt/packaging, licence et frontières | EN ATTENTE sur base intégrée |

La porte #96 prépare P11-010 et suivantes uniquement après validation du sprint. La validation des opérations réelles, de l'explorateur natif et de l'UX reste hors périmètre de la préparation.

### Résultat de préparation locale (cloud Linux, 24/12/2026)

Sur la copie isolée des quatre commits #91–94 (head local initial bd56618, candidat classique 1dcdf5b7) + #95 + ce test, **21/21 tests du domaine** réussis, dont 13 historiques et 8 FileForge (6 fondations, 1 mock de refus, 1 parcours). Formatage Rust et build tous targets du crate domaine réussis ; CLI a affiché « FileForge — Maquette locale : données fictives, aucune opération système. » et quatre entrées fictives. Vérification syntaxique YAML : CI unique, permissions contents: read, deux jobs historiques conservés. Aucun accès aux répertoires réels, IPC ou opération native, ni installation, migration ou appel distant. Aucune exécution Windows ni CI réelle #95/#96 sur le futur SHA S8/S9 à ce stade. Le décompte ne comprend pas les tests scanner, frontend et Tauri historiques non rejoués dans cette préparation isolée.

### Revalidation sur la chaîne préparatoire S8/S9 exacte

Le 24/12/2026, reprise cloud de #94 (ef02624235730a1196f0a2f33f17b0e2fa1c3f8b), puis #95 (44e255158cb4cd3dd7739785f47b2a652d5e43b2) et #96 : 21/21 tests du domaine réussis (13 historiques +8 FileForge), CLI fictive 4 entrées, build tous targets et formatage validés. Arbre parent #95 identique au dépôt distant. Il s'agit de preuves locales sur la chaîne préparatoire, pas d'une CI de PR ni d'une décision DEV. Les branches ont été préparées dans l'ordre demandé ; ne pas assimiler publication de branche et validation/fermeture de #86 ou #96, ni activation du module, ni autorisation de mutation. Aucune modification de dev/main.
