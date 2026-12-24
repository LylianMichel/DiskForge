# P29-020 (#333) — V0.2 stockage, recette locale PENDING

Critère original : **un fichier malveillant nommé ../ ne sort pas de la
zone de stockage**. Test réel Linux sur deux dossiers temporaires
artificiels distincts : noms ../, relatif/absolu vers sentinelle,
séparateurs, ADS, encodage, noms réservés/bidi refusés avant réservation
ou création ; sentinelle hors zone inchangée, zone initialement vide,
budget entier encore disponible. Prise en compte du lien symbolique
remplaçant un blob : téléchargement refusé sans writer, sentinelle hors
zone et original conservés. P29-017/018 tests hardlink, collision,
tamper et taille complètent la preuve.

## Rejeu effectif cloud Linux x86_64 Rust 1.100.1, 24/12/2026

```sh
CFLAGS=-O0 cargo test --release --offline --locked --manifest-path crates/diskforge-homecloud/Cargo.toml
cargo fmt --manifest-path crates/diskforge-homecloud/Cargo.toml -- --check
```

**24 tests crate HomeCloud passés**, 0 échec, dont 11 précédents du
jalon 25.1 et 13 du stockage. Compilation C SQLite bundled non optimisée
après reset cloud (code et assertions inchangés, Rust release) ; aucune
mesure de performance revendiquée. P29-015..016 testés auparavant avec
compilation release standard. Aucun changement de frontend, Tauri ou
domain dans ce jalon ; pas de build desktop/Windows, CI GitHub non
déclenchée. Aucune connexion réseau applicative ni compte réel.
Références : #155/#161/#163 historiques.

- #328 : flux temporaire exclusif, opaque ID, cap Dir, mode 0700/0600,
  nofollow, nlink, inode/volume, bornes.
- #329 : admission quota transaction SQLite, deux connexions concurrentes,
  une admise/une refusée, quotas distincts et réouverture.
- #330 : SHA-256 flux + relecture, collision renameat2 NOREPLACE,
  fsync descriptor relatif identity revalidée, SQL commit seulement après
  preuve, nom client malveillant refusé.
- #331 : download owner/session/version/committed exact, nom sûr,
  refus avant writer, buffer preuve 16 Mio maximum.
- #332 : pause, relecture préfixe et preuve/offset exacts, autre compte,
  logout, altération ou I/O en erreur refusés, pas de publication
  incomplète ; abandon explicite ne supprime pas automatiquement.
- #333 : sentinelle hors zone vérifiée, revérification session après
  publication physique avant commit des métadonnées.

## NO-GO activation/publication (DEV)

Preuves strictement locales synthétiques : façade directe en mémoire
avec DB SQLite et fichiers de test; vraie persistance SQLite de
métadonnées/quota testée séparément sur fixture. Aucun port, aucun
compte personnel, pas de nouveau IPC ni route active. Linux uniquement
pour blobs; Windows/ACL/reparse et publication locale sans écrasement
à implémenter et tester sur la cible (pas fallback). Le service requiert
répertoire dédié privé, aucun autre écrivain ; menace même UID/admin
non couverte. Plafonds logiques ne prouvent pas espace physique. Si
crash entre blob et SQL, échec ou révocation, orphelin/réservation non
visible et conservé ; réconciliation, persistance process, reprise
après crash, PostgreSQL, TLS LAN, authentification durable, timeout/
annulation réseau et contrôle concurrence réelle restent à valider.
N'activer, ne taguer, ne clore et ne publier V0.2 qu'après décision
DEV et validation des tickets dépendants. Les preuves synthétiques
n'autorisent jamais une opération sur le stockage personnel.
