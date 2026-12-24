# HomeCloud / DiskForge Ultimate

Module de stockage personnel, même dépôt, même application, même installateur.
Actuellement préparation OFF : aucun service ni connexion réseau réelle.

- [Objectif et scénario artificiel](objectif.md)
- [Prérequis et gate environnement](setup.md)

Les futures couches serveur facultatif, contrats, stockage et client
FileForge seront intégrées uniquement après revue DEV. Le Rust commun
reste l'autorité ; React/TypeScript présente un état réel, marqué
indisponible lorsque la connexion n'est pas validée.

Réutilisation du Git et du .gitignore racine (#3, #89, #138). Données,
clés, journaux et bases locales doivent rester hors dépôt ; aucun fichier
de paramètres réel ou compte dans les fixtures. Pas de second dépôt ni
installateur. Visibilité et licence héritées de DiskForge, licence finale
à confirmer par son propriétaire.

## Squelette CLI P29-005 (#318)

CLI d'exemple dans le crate métier commun (pas de serveur ni de second
desktop), aucune nouvelle dépendance. Exemple lancé hors réseau :

```sh
cargo run --offline --locked --manifest-path crates/diskforge-domain/Cargo.toml --example homecloud_fixture
```

Affiche le nom HomeCloud et le statut fictif. Le build cible Tauri et la
validation Windows restent PENDING ; Rust/Axum pour le futur service
facultatif, PostgreSQL côté métadonnées, React/TypeScript pour le client
intégré après choix DEV. Voir [Cargo examples](https://doc.rust-lang.org/cargo/reference/cargo-targets.html#examples).
