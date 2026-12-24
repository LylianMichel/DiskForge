# #117 P11-028 — Filtres résultats sur métadonnées fictives (PENDING)

Reconstruction après rollback cloud, et non récupération des octets
identiques du premier patch. Dépend #116/#113. Filtre pure sur projection
existante, texte nom littéral insensible à la casse Unicode déterministe
(Rust lowercase, sans normaliser les identités ni assimiler
composé/décomposé, Straße et STRASSE restent distincts), extension, sans
extension, date UTC [from,before), taille min/max inclusive, unknown distinct
de 0. Contrôles/bidi et valeurs invalides/overflow refusés. Aucun
regex/glob/SQL/commande/chemin. Le champ texte nom seul est une proposition
FileForge, pas changement de legacy path_contains. Tri stable (ID
tie-break, unknown fin), pages de 100 et cursor lié au scope exact/révision/
filtres normalisés/tri. Compte des rows observées, provenance cached/partial
et complétude explicites ; ne prouve pas l'actualité disque ni une autorité.

Fixture JSON abstraite (2 roots, descendants exclus, 10 queries golden
et 7 invalides), tests Unicode, cursor et partial. Réutiliser FileFilters
et ScanIndexReader #82 au lieu de porter le prototype comme deuxième
index ; adaptation après gates et mesure coût O(n+m log m), comparer
pagination historique avant choix. UI réelle nécessite maquette Stitch
validée ; aucun écran, IPC, worker, DB ou index réel activé ici. #117 et
#118 restent PENDING.

## Placement de préparation dans DiskForge

Ce prototype est exclusivement testé par le harnais interne crates/diskforge-native/tests/p11_s12_search_fixture.rs, sans module enregistré dans le crate de production, sans autre crate/lockfile, worker, index, DB ou IPC. Les dépendances serde/serde_json existent déjà dans diskforge-native. Réutiliser #82 ScanIndexReader, domaine et politique de chemins #81 lors d’une intégration ultérieure. Aucun test de cette préparation ne prouve la visibilité UI native, l’accès effectif, la récursivité, la purge réelle ou la persistance ; ces critères et le gate #113 restent PENDING.

**Vérification ciblée sur parent exact** `e25d18022423f06bd353a391877862bd18f68206` : compilation Rust 1.100.1 du harnais test-only avec les rlibs serde/serde_json déjà compilées du projet et exécution Linux **20/20 PASS**, 0 échec/ignoré. Le transport cloud a interrompu le premier Cargo exact après #114 ; aucune preuve perdue n’est revendiquée. Aucun code de production ni lockfile modifié. Préparation uniquement ; #112/#113, UI native, rename/prune/purge réels, consentement et décision DEV PENDING.
