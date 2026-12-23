# P07-009 — Tableau de suivi et intégration continue

Le backlog GitHub DiskForge comporte 44 issues P07-001 à P07-044, réparties entre sept sprints (Sprint 0 à 6) et un jalon de contrôle final, avec les priorités P0/P1, les catégories et les responsabilités. Les dépendances sont inscrites dans chaque issue.

- Issues : https://github.com/LylianMichel/DiskForge/issues
- Jalons : https://github.com/LylianMichel/DiskForge/milestones
- Exécutions : https://github.com/LylianMichel/DiskForge/actions

## Règles Git

- Une branche `feat/P07-NNN-description` par issue.
- Chaque PR de ticket vise `dev`. Quand un sprint est validé, ouvrir une PR `dev` vers `main`.
- Pour des tickets dépendants préparés avant fusion, les branches peuvent être empilées : fusionner les PR dans l'ordre des identifiants. Ne pas fusionner un ticket avant validation de ses dépendances.
- Ne pas clôturer ni tagger automatiquement un jalon sans preuves du résultat.

## Pipeline de vérification

Le workflow `.github/workflows/ci.yml` exécute les vérifications frontend, formatage Rust, mini-exercice et tests du domaine sur Linux, puis compile le squelette Tauri sur un runner standard Windows ARM64. Les permissions GitHub sont limitées à la lecture du dépôt ; aucune release, aucun déploiement, aucun secret et aucun déplacement de fichiers utilisateur ne sont nécessaires. La compilation `--no-bundle` ne produit pas d'installateur final.

Déclenchements : PR vers dev/main, push sur ces deux branches et déclenchement manuel. Vérifier les journaux Actions et les résultats des deux jobs avant toute fusion ; un résultat non exécuté est un blocage de validation, pas un succès.

Rejouer les vérifications depuis la racine :

```powershell
npm ci
npm run build
cargo fmt --manifest-path exercises/size-demo/Cargo.toml -- --check
cargo fmt --manifest-path crates/diskforge-domain/Cargo.toml -- --check
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo test --locked --manifest-path exercises/size-demo/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml
cargo check --locked --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --no-bundle
```

Sur Windows, le dernier contrôle nécessite MSVC ARM64, le SDK Windows et WebView2. Sur le PC de développement, la fenêtre graphique et les performances réelles restent à vérifier. L'intégration continue ne remplace pas ces tests de validation manuelle.

Sources officielles : [Tauri prérequis](https://v2.tauri.app/start/prerequisites/), [Tauri CI GitHub](https://v2.tauri.app/distribute/pipelines/github/), [runners standard GitHub](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), [workflows GitHub](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax).
