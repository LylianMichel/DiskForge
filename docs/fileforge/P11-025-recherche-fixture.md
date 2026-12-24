# #114 P11-025 — Recherche locale récursive annulable (modèle de préparation)

Dépend #113 et #112 (gates non validées). Ce modèle n'est ni scanner ni
UI/IPC. Il distingue filtre sur snapshot existante et intention de
recherche live fictive, scope/révision/génération, demande d'annulation
vers owner puis observation d'ack, résultats tardifs rejetés, partial,
cached, zéro complet et état incertain. Aucun effet réel ; booléen
`explicit_fixture_intent` simule seulement une action, jamais consentement
natif. Les résultats d'une génération/révision différente sont stale ;
après demande annulation, compte tardif refusé, completion tardive marquée
besoin de revue. Les totaux observés sont bornés et monotones.

À intégrer seulement sur la vraie FileForge validée : #82 scanner unique,
token de cancellation et permissions root existants, #80 corrélation
JobRef adaptée sans inventer nouveau contrat, maquette recherche #78.
Une recherche live exige sélection native et opt-in/confirmation
appropriés ; le modèle pur n'autorise aucun scan. #114 reste PENDING.

## Placement de préparation dans DiskForge

Ce prototype est exclusivement testé par le harnais interne `crates/diskforge-native/tests/p11_s12_search_fixture.rs`, sans module enregistré dans le crate de production, sans autre crate/lockfile, worker, index, DB ou IPC. Les dépendances serde/serde_json existent déjà dans diskforge-native. Réutiliser #82 ScanIndexReader, domaine et politique de chemins #81 lors d’une intégration ultérieure. Aucun test de cette préparation ne prouve la visibilité UI native, l’accès effectif, la récursivité, la purge réelle ou la persistance ; ces critères et le gate #113 restent PENDING.

**Preuve du déplacement test-only** : compilation Rust 1.100.1 du harnais cumulé avec les bibliothèques serde déjà compilées du projet, **5/5 tests purs cumulés réussis**, aucun échec/ignoré. Le futur SHA parent #113 et les tests Cargo intégrés restent PENDING ; aucune UI/DB/scan réel ni clôture.

**Vérification Cargo sur parent #113 exact** `bc980c14818c1ee41e98e82bca893b99a2b66c3f` : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p11_s12_search_fixture --offline` Linux **5/5 PASS**, 0 échec/ignoré. Aucun code de production ni lockfile modifié. Préparation uniquement ; #112/#113, UI native et consentement DEV PENDING.
