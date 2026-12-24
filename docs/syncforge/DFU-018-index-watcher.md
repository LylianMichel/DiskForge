# DFU-018 (#151) — Intégration préparatoire index et watcher

**Gate #145 et #150 PENDING, pas de V0.1/V3 ni synchronisation active.** Dépend de P14-010 à P14-014 (#146–150), sans clôture fictive. Ce lot ne branche pas un vrai watcher ni un vrai dossier ; il relie seulement les contrats communs et résultats des fixtures.

```mermaid
flowchart TD
    G[Portée fixture S15] --> S[Adaptateur test Cursor SHA P07]
    S --> O[Instantané complet validé #146/#149]
    E[Évènement ou tick synthétique #148] --> W[État sale / ticket de rescan]
    O --> I[FixtureIndexSession DFU-018]
    W --> I
    I --> V[Versions mémoire #147]
    I --> C[Manifest S15 réconcilié si propre]
    I -. refus / événement nouveau .-> U[Ancien index obsolète, pas de manifeste frais]
```

La session associe un scope synthétique et une observation locale ; sortie d'index fraîche uniquement quand le reducer est propre et sa révision correspond exactement au journal de versions. Nouveau changement, débordement, ordre incertain ou tick périodique manuel rend l'ancien manifeste obsolète. La réconciliation vérifie le ticket en cours et l'instantané complet, puis construit les deux états candidats. Remplacement mémoire conjoint uniquement après les deux validations ; collision, erreur, annulation, lien interdit, scope étranger ou événement pendant la mesure ne produit pas de manifeste frais et n'efface rien. Historique du nom ancien conservé, nouveau nom ne constitue pas une preuve de filiation de fichier ; modifications de contenu au même nom créent une nouvelle version. Aucune propagation de suppression.

Le module domain est pur et réutilise le contrat S15. Le hash streaming du parcours est testé sur Cursor synthétique par le helper exact P07 sous un module Rust compilé uniquement en test, aucun nouveau crate, lockfile, permission, lecture disque réelle, timer, IPC ou réseau. S17 peut préparer un diff de manifestes synthétiques versionnés via le contrat S15 ; ne pas présenter un ancien manifeste de diagnostic issu d'une session sale comme preuve de contenu actuel. Aucune autorisation d'application n'émane de la session.

## Tests attendus

```sh
cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml --lib syncforge
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --lib transfer::sync_fixture_scan
```

Scénarios intégrés : observation/hash réelle sur bytes fictifs, modification puis renommage et débordement, rejet du ticket périmé, nouveau rescan et révisions explicites avec SHA connu ; refus lien sortant/annulation de rescan laissant dernier index historique et sale, puis rescan valide. Scope et versions restent bornés, aucun fichier réel. Le DEV doit tester des changements réels et périodicité sur fixtures autorisées uniquement après revue native et gates, avec preuve et CI sur SHA livré.

### Preuves de préparation du 24/12/2026

Sur la copie cloud S9 préparatoire + contrats S15 #141/#145 temporaires et patches #146–151 : **32/32 tests du domaine** (20 historiques +12 SyncForge, dont 3 portée S15 et 9 nouveaux S16), **5/5 natifs ciblés fixture SHA/index** (3 scan +2 parcours intégrés) ; 85 natifs hors cible non exécutés. Formatage domaine/natif réussi. Les tests intégrés utilisent la véritable fonction hash_exact P07 et aucun fichier réel. Aucun test de réseau, watcher OS, persistance SQLite, disque physique ou CI de PR exécuté. Ce résultat ne valide pas DFU-017, P14-014 ou DFU-018 sur un SHA intégré et ne clôt aucun ticket.

### Intégration exacte #145 (préparation, non GO)

- Base #145 `7a0865df737139faa87ddb929dbbf3b25d491f91`, arbre `eb10b47f47ce91f45f9a331bc8601762fd23cbb5`, cycle S16 préparé sans changement de scope.
- Exécution locale cloud Linux : suite domaine 67/67, tests natifs S16 ciblés 5/5, harness S12 20/20 ; formatage global domaine/native vérifié. Le seul écart hérité de S12 concernait l’ordre de déclarations de modules de son harness test-only, corrigé ici sans changement logique.
- Le reste des tests natifs (dont 97 unitaires filtrés) n’a pas été exécuté ; aucune preuve Windows/CI ou IO réelle, garde DEV PENDING.
