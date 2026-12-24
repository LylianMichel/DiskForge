# P29-007 (#320) — premiers tests et cycle Git

Depuis la racine :

```sh
cargo test --offline --locked --manifest-path crates/diskforge-domain/Cargo.toml --test homecloud_contract
cargo build --offline --locked --manifest-path crates/diskforge-domain/Cargo.toml --example homecloud_fixture
cargo fmt --manifest-path crates/diskforge-domain/Cargo.toml -- --check
git diff --check
git status --short
```

Linux cloud Rust 1.100.1 : 5 tests de contrat passés, build CLI et fmt propres.
Mini-exercice P29-004 indépendant 2/2. Tests négatifs : compte/volume étrangers,
propriétaire sans grant, labels et IDs invalides, révision, hors-ligne,
révocation/expiration, parent étranger/cycle, collision de casse et taille
inconnue. Pas de connexion, de validation réelle d'ACL ou de test Windows.

Utiliser une branche par ticket, vérifier les fichiers/stage et commiter
uniquement éléments fictifs. La branche de cette préparation reste sans
PR ni fusion jusqu'à validation ; les gates DEV et Windows restent ouvertes.
Le CI existant teste le crate commun, aucune autre pipeline ni trigger requis.
