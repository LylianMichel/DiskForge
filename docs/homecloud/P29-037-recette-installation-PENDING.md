# P29-037 (#350) — installation locale reproductible (fixture)

Commande à partir du dépôt : bash scripts/homecloud-reproduce-fixtures.sh
Rust/Cargo 1.100.1 observés, cache de dépendances verrouillées déjà
présent, Linux x86_64 et outils C/SQLite embarqué. Aucun argument,
aucun téléchargement par le script, ni installation, socket ou Docker ;
format check, build release lib, cargo test --offline --locked.
Exécution réelle cloud : fmt et build réussis, **40/40 tests Rust**,
argument supplémentaire refusé (exit 2). Cache manquant : arrêt non
vert, récupérer uniquement les dépendances publiques verrouillées
après autorisation de l'environnement de développement. Ne pas remplacer
par une maquette, ne pas installer de binaires sur PC/HDD utilisateur.

Périmètre : crate dormant HomeCloud dans DiskForge Ultimate, sans app
desktop indépendante. Image Docker, service API, stockage persistant,
TLS, comptes/admin, volumes dédiés, port LAN et arrêt/désinstallation
sur VM propre restent PENDING (travail d'intégration distinct).
Ni port public ni Docker lancé ou téléchargé. Aucune activation
automatique. #128/#179/#183.
