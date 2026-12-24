# P29-025 (#338) — gate V0.3 organisation et corbeille

| Preuve locale | Résultat Linux |
|---|---|
| P29-021 (#334) création, renommage, déplacement par identité | ACL stricte, collision, cycle, révision et blobs préservés |
| P29-022 (#335) pagination et recherche | page bornée, recherche littérale, révision stable et compte exact |
| P29-023 (#336) nouvelle version et corbeille | deux blobs immuables, quota conservé, confirmation et masquage |
| P29-024 (#337) restauration sélectionnée | collision refusée, version ancienne réelle, destination opaque |
| P29-025 (#338) corruption/ACL | blob modifié refusé, état corbeille inchangé, fixture réparée restaurée octet pour octet |

Tests cloud réellement exécutés : cargo test --release --offline --locked
--manifest-path crates/diskforge-homecloud/Cargo.toml, 28/28.
Le scénario corbeille a utilisé une racine privée temporaire, deux
comptes de test et SQLite synthétique. Le test vérifie l'absence de
suppression de contenu et l'absence d'output en cas de refus. P29-022 :
1/1 test SSR ciblé et build Vite 2277 modules avant les modifications
Rust suivantes. Aucun serveur réel, route publique, compte personnel,
purge, remplacement, installation ou réseau activé.

Gate DEV : PENDING — scénarios physiques Windows ARM64/x64, PostgreSQL,
persistance et reprise après crash, intégration UI/IPC et validation
d'accessibilité, authentification/TLS LAN et politique de sauvegarde
non démontrées. #193–195 historiques, #122/#164/#165/#167 restent
références, aucun ticket clôturé. Pas de GO production.
