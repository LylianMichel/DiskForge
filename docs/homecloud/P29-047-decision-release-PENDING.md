# P29-047 (#360) — décision release HomeCloud

**Recommandation : NO-GO V1.0, conserver préparation laboratoire /
future bêta à valider.** Aucun artifact externe, tag, publication,
installateur, nouvelle ouverture de port ni clôture. Le DEV décide
après intégration et recette réelle, pas sur la seule couverture fixture.

Critère original de #360 : « Vérifier tous les critères V1.0 de la
section 8. Tagger/publier V1.0 seulement si les résultats sont
satisfaisants ; sinon conserver une release candidate et ouvrir les
issues de correction. » Le texte exact de la section 8 de
29-homecloud.md n'a pas été relu dans cet environnement (source
locale non accessible) ; pas de reconstitution inventée. Les critères
des tickets originaux #314–360 et l'objectif #314 documenté sont
les preuves disponibles. Toutes les lignes non démontrées sont
explicitement ouvertes pour revue DEV.

| Critère disponible | Résultat et décision |
|---|---|
| Un seul desktop DiskForge Ultimate, HomeCloud facultatif | Architecture/contrats ; intégration UI/IPC, pack et validation cible PENDING |
| Auth sécurisée, comptes et ACL | Argon2id/session/SQLite direct & refus IDOR prouvés fixture ; vraie persistance/auth admin PENDING |
| Upload/download par flux, quota et hash | Tests réels Linux sous racine privée ; Windows, persistance crash et cible transport PENDING |
| Organisation, pagination, versions/corbeille | Tests local DB/immutable blobs, collisions ; UI/accessibilité cible PENDING |
| Partage temporaire révocable et audit | SHA token + expiry/revoke, aucun accès global, audit mémoire ; API/anti-abus/journal durable PENDING |
| Backup/restore instance neuve | Fixture 2 owners + versions/ACL/quota, archive et manifeste vrais, SQLite mémoire ; chiffrement, reçu signé et disaster recovery réel PENDING |
| Transport LAN TLS authentifié | Contrat TLS1.3 et rate limiter indépendant ; handshake réel, service/persistance/API et LAN de cette branche NON DÉMONTRÉS |
| Démonstration #356 utilisateur | Upload/version/share/restore direct réussi ; E2E UI/LAN réel PENDING |
| Installation propre #358 | Build lib cible temporaire neuve vert ; aucun installateur ou VM propre validé |
| Documentation, licences et release | README/changelog/version/guide préparatoires, LICENSE racine vide, licences et notices à approuver ; signature et artefacts finaux PENDING |
| Vérifications §8 exactes | PENDING lecture source et rapprochement après mise à disposition ; aucun GO |

Dernier rejeu cloud Linux Rust/Cargo 1.100.1 :
- `bash scripts/homecloud-reproduce-fixtures.sh` : format, build release
  lib, **46/46 tests Rust HomeCloud**.
- `cargo test --release --offline --locked --manifest-path crates/diskforge-domain/Cargo.toml` :
  **74/74 tests domaine partagé**.
- Précédents : script restauration 1/1, clean target neuf 46/46, 22
  warnings dead_code du chemin maintenance dormant ; aucun port,
  réseau public, compte/personne réelle ou HDD/PC utilisateur utilisé.

## Corrections et conditions avant reprise

Les tickets existants tracent déjà les travaux : #325 persistance,
#328 stockage Windows, #350 installation, #351 TLS, #352 rate limiting,
#355 LAN gate, #357 sécurité, #358 installation propre, #359 licence/docs.
Revue d'intégration des changements parallèles et tests complets sur
le même SHA, résoudre conflits avec contrats existants, puis recette
physique/VM et critères exacts §8. Si anomalies nouvelles, les ouvrir
avec preuve et sévérité sans effacer les anciens tickets. Aucun ticket
supplémentaire ni clôture effectué ici. #134/#185/#186/#195 restent
références historiques. Pas de GO ni date de sortie annoncée.
