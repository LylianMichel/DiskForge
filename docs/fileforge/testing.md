# P11-007 / #93 — Premier cycle de tests

Les tests unitaires du domaine FileForge se trouvent dans `crates/diskforge-domain/tests/fileforge_foundation.rs`. Ils valident uniquement des données artificielles en mémoire, sans IPC, stockage réel, réseau ni privilège. Les tests de régression du crate existant restent inclus.

Commandes depuis la racine :

```sh
cargo fmt --manifest-path crates/diskforge-domain/Cargo.toml --all -- --check
cargo test --locked --offline --manifest-path crates/diskforge-domain/Cargo.toml
cargo build --locked --offline --manifest-path crates/diskforge-domain/Cargo.toml --all-targets
cargo run --locked --offline --manifest-path crates/diskforge-domain/Cargo.toml --example fileforge_fixture
```

Cas : données fictives explicites, taille zéro vs inconnue, pagination bornée, Unicode, lien non navigable, racine étrangère, identifiants non conformes, mesures invalides, historique/favoris/index bornés, opérations systématiquement indisponibles. Ce test ne valide aucune navigation native, persistance, permissions Windows, synchronisation ou action sur fichier.

Le commit local de préparation isole le test du socle #91–92. Le pipeline du dépôt unique couvre déjà le crate domaine ; toute activation ou nouvelle commande exigera d'autres tests et validation Windows.
