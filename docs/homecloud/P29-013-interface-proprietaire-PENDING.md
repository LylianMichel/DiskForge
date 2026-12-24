# P29-013 (#326) — accès propriétaire et aperçu fichier vide

Entrée locale directe `LocalService` : login Argon2id -> bearer CSPRNG
-> résolution session actuelle -> requête SQLite paramétrée avec propriétaire
dérivé de la session. Le client ne choisit jamais le propriétaire. Un
dossier existant mais étranger et un dossier inconnu donnent le même
refus ; dossier vide retourné seulement après validation du token et ACL.
Révocation, logout et redémarrage ne laissent aucun fichier visible.
Les mutations de seeding sont internes et compilées seulement en test.

Tests réels : deux comptes artificiels avec identifiants distincts,
racines propre compte uniquement, propre dossier vide, IDOR par ID exact
et absent, mauvais bearer, fichier propre affiché avec taille 0, autre
dossier non visible, logout/révocation refuse toute lecture. Aucun accès
au système de fichiers utilisateur ou données personnelles.

L'aperçu React `HomeCloudFilesPreview` est dormant, non routé et
non relié à IPC ni fetch. États vide, refus, hors ligne, indisponible
séparés et aucune métadonnée précédente rendue en cas de refus ; taille
inconnue différente de 0. Le test frontend SSR vérifie ces états. DA
définitive / intégration volume FileForge et accessibilité réelle
clavier/Windows restent à valider. Aucun nouveau droit ni serveur actif.

Tests :
```sh
cargo test --release --offline --locked --manifest-path crates/diskforge-homecloud/Cargo.toml
node --test tests/frontend/homecloud-preview.test.mjs
npm run build
```
#85/#107/#159/#194 références. La préparation n'est pas une validation
serveur LAN ni V0.1 publiée. PostgreSQL, authentification persistante,
permissions et environnement réel restent PENDING.
