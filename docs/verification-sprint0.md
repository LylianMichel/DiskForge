# Vérifications P07-003 à P07-007

Environnement cloud Debian 13 x86_64 : Git 2.56.1, Rust/Cargo 1.100.1, Node 24.24.0, npm 11.21.3.

| Action | Résultat observé |
|---|---|
| git status et diff --check | dépôt et branches distinctes, pas d'erreur de whitespace |
| cargo run --locked --manifest-path exercises/size-demo/Cargo.toml | taille cumulée : 15 octets |
| cargo test --locked --manifest-path exercises/size-demo/Cargo.toml | 2 tests réussis : trois fichiers, chemin absent |
| cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml | 6 tests réussis : fixture, racine refusée, liens et dossiers exclus, taille inconnue, dépassement et chemin vide |
| cargo fmt --check (trois manifests) | réussi |
| npm ci | réussi |
| npm run build | réussi (TypeScript et Vite) |
| npm run check | réussi |
| npm run dev -- --host 127.0.0.1 | serveur Vite démarré, réponse HTTP réussie |
| npm run tauri info | WebKitGTK 4.1 et rsvg2 absents |

Le lancement Chromium headless a échoué car le binaire système était absent ; le téléchargement Playwright a retourné HTTP 403. Cela ne valide pas le rendu réel dans un navigateur. Le build frontend ne prouve pas le fonctionnement desktop Tauri ; le test Windows ARM64 et l’ouverture de l’application restent à effectuer.

Les opérations de fichiers réels et SQLite ne font pas partie de cette vérification ; les tests portent uniquement sur les fixtures et les règles pures. Il reste à choisir la licence, relire les contrats et exécuter personnellement l’exercice 004.
