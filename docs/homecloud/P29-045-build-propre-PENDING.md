# P29-045 (#358) — build propre et installation

Script : bash scripts/homecloud-clean-build-fixture.sh, sans arguments.
Crée un répertoire temporaire privé de build (CARGO_TARGET_DIR neuf),
rejoue format check, build release lib, tests --offline --locked,
puis supprime uniquement son propre target. Aucune installation
sur machine utilisateur, container ou service ; aucun artifact diffusé.

Exécution cloud Linux nouvelle compilation : Rust/Cargo 1.100.1,
build lib réussi, **46/46 Rust**, 22 warnings dead_code du chemin
maintenance/backup volontairement dormant constatés en build lib,
ne pas les masquer ni présenter ce build comme packaging final.
Cache dépendances existe ; cible de build est neuve, pas une VM
ou une machine propre complète.

Installation propre réelle : PENDING — desktop unique ARM64/x64,
service facultatif signé, installation/arrêt/désinstallation
sans perdre données, migration/recovery et tests persistence,
TLS LAN, PostgreSQL, permissions Windows et licences. Tester sur
VM/instance neuve autorisée après intégration du serveur et
validations de sécurité. #132/#183. Pas de release.
