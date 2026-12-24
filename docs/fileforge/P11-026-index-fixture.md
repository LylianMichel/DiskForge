# #115 P11-026 — Index optionnel par dossiers (prototype pur)

Dépend #114/#113. ScopeIndex représente **une seule fixture de métadonnées**
pour un scope donné, jamais un index d'application autonome. Opt-in off,
activation simulée explicite pour exact ScopeStamp, validation atomique
des lignes (identifiants, metadata, bornes, duplicate et root mismatch),
partial refusé, cached marqué ancien, génération avancée invalide et
désactive. Aucune DB migrée, aucune persistance, aucun chemin réel, aucun
handle, aucune indexation ni permission automatique. Nouvelle portée
requiert une nouvelle décision native dans l'intégration future.

Réutiliser le vrai ScanIndexReader #82 et ses limites, pas de deuxième base.
Les garde-fous de fixture (250k lignes et 64 Mio de chaînes) sont des
bornes conservatrices de préparation, non capacité de production prouvée.
Le prototype ne prouve pas rattachement au catalogue #98 ou identité de
dossier, ni persistance. Tests réels/migration éventuelle app-owned #84
sur copie autorisée et opt-in/reopen à valider après #114. #115 PENDING.

## Placement de préparation dans DiskForge

Ce prototype est exclusivement testé par le harnais interne crates/diskforge-native/tests/p11_s12_search_fixture.rs, sans module enregistré dans le crate de production, sans autre crate/lockfile, worker, index, DB ou IPC. Les dépendances serde/serde_json existent déjà dans diskforge-native. Réutiliser #82 ScanIndexReader, domaine et politique de chemins #81 lors d’une intégration ultérieure. Aucun test de cette préparation ne prouve la visibilité UI native, l’accès effectif, la récursivité, la purge réelle ou la persistance ; ces critères et le gate #113 restent PENDING.

**Vérification ciblée sur parent exact** `316ce21d38b38806f76fc8af1af771c974795f59` : compilation Rust 1.100.1 du harnais test-only avec les rlibs serde/serde_json déjà compilées du projet et exécution Linux **9/9 PASS**, 0 échec/ignoré. Le transport cloud a interrompu le premier Cargo exact après #114 ; aucune preuve perdue n’est revendiquée. Aucun code de production ni lockfile modifié. Préparation uniquement ; #112/#113, UI native, rename/prune/purge réels, consentement et décision DEV PENDING.
