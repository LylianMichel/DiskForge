# #116 P11-027 — Exclusions, purge et renommage abstraits (PENDING)

Dépend #115/#113. Policy sur identifiants parent constatés dans une fixture
de graphe, pas sur préfixe chaîne : Private exclut ses descendants, pas
PrivateOld/homonyme hors scope. Graphe invalide/cycle/root mismatch refusé.
`fixture_visit_trace` est une **fausse** trace de parcours abstraite :
aucun appel OS ; le moteur réel devra appliquer pruning avant ouverture
de sous-arbre, pas seulement retirer ses rows après scan. L'exemple
projection compose ScopeIndex #115, pas de deuxième base/worker.

Nouvelle revision d'exclusion ou purge fictive révoque visibilité,
désactive opt-in de fixture et invalide callbacks. Aucune destruction de
fichier ou cache historique DiskForge. L'effacement DB effectif et reopen
après erreur, sidecars/backup, RAM et retrait de consentement sont tests
futurs (migration #84 sur copie et validation DEV), non réalisés ici.

Renommage synthétique fichier uniquement : observe même entry ID et
résultat fictif publié, génération suivante, replace row atomiquement
en mémoire ; ancienne génération refusée, destination exclue retire
row sans inspection, parent inconnu invalide au lieu de prétendre état
live. Avant intégration, la preuve #113 réelle doit être fournie par
owner natif ; le booléen fixture ne donne aucune autorité. Dossier rename,
mutation externe, cache et race DB/OS restent à concevoir et vérifier,
sans retrait de source ni relance automatique.

## Placement de préparation dans DiskForge

Ce prototype est exclusivement testé par le harnais interne crates/diskforge-native/tests/p11_s12_search_fixture.rs, sans module enregistré dans le crate de production, sans autre crate/lockfile, worker, index, DB ou IPC. Les dépendances serde/serde_json existent déjà dans diskforge-native. Réutiliser #82 ScanIndexReader, domaine et politique de chemins #81 lors d’une intégration ultérieure. Aucun test de cette préparation ne prouve la visibilité UI native, l’accès effectif, la récursivité, la purge réelle ou la persistance ; ces critères et le gate #113 restent PENDING.

**Vérification ciblée sur parent exact** `da1cef522749b168fb37cfceb19409fe20bad22f` : compilation Rust 1.100.1 du harnais test-only avec les rlibs serde/serde_json déjà compilées du projet et exécution Linux **15/15 PASS**, 0 échec/ignoré. Le transport cloud a interrompu le premier Cargo exact après #114 ; aucune preuve perdue n’est revendiquée. Aucun code de production ni lockfile modifié. Préparation uniquement ; #112/#113, UI native, rename/prune/purge réels, consentement et décision DEV PENDING.
