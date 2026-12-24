# P29-036 (#349) — gate V0.5 sauvegardes

| Ticket | Preuve locale Linux |
|---|---|
| #345 | capture SQLite/versions/blobs cohérente, SHA, stage NOREPLACE |
| #346 | vérification après réouverture, DB schema/FK, manifeste exact |
| #347 | script fixture, instance neuve, ACL/identités ré-provisionnées |
| #348 | espace réel fstatvfs, arithmétique bornée et préflight |
| #349 | trois blobs, deux comptes, versions et corbeille restaurés, quotas |

Test intégré V0.5 : un reçu incorrect refuse avant écriture ; instance
neuve récupère deux comptes, 3 blobs dont deux versions, corbeille
initiale, ACL positives/négatives, restauration v1 exacte, quotas
maintenus et source inchangée. Script bash fixture 1/1 + 40/40 Rust
exécutés en cloud Linux :
cargo test --release --offline --locked --manifest-path crates/diskforge-homecloud/Cargo.toml

Aucun dossier utilisateur, compte réel, réseau ou service activé.
DB restaurée en mémoire ; archive de fixture en racine privée,
non chiffrée, reçu séparé de confiance non signé. Pas de garantie
disaster recovery production : identité réelle, PostgreSQL, persistance
DB et journal crash, chiffrement et authenticité du reçu, gestion
pannes/saturation physique, Windows et accès UI/TLS restent DEV
PENDING. Pas de GO/tag/clôture. #174/#195 références historiques.
