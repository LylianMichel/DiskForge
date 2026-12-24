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

## État de la préparation locale (P29-046, #359)

Le crate `crates/diskforge-homecloud` contient maintenant des services
réels **d'appel direct Linux/fixture**, pas un serveur prêt à ouvrir :
Argon2id, sessions hashées, métadonnées SQLite v4, ACL, upload/download
vérifiés, quota, version/corbeille, partage exact en lecture seule,
audit minimal, sauvegarde/restauration vers racine privée neuve.
Transport TLS/rate limiter : contrat et moteur indépendant ; voir
gates PENDING. Peuplement des comptes de test seulement, aucune
authentification admin ou réseau proclamée par ce SHA.

### Reproduire les preuves

Depuis le dépôt, Rust/Cargo 1.100.1 et cache verrouillé déjà disponible :

    bash scripts/homecloud-reproduce-fixtures.sh
    bash scripts/homecloud-restore-fixture.sh
    bash scripts/homecloud-clean-build-fixture.sh

Build lib release et tests locaux 46/46 ; script restauration 1/1,
nouveau target de build testé ; 22 warnings dead_code du chemin
maintenance dormant en build lib. Ces commandes ne démarrent pas
d'application/réseau. Pas de Docker, pas d'installation par ce module.
- [Guide admin préparatoire](P29-041-guide-admin-PENDING.md)
- [Gate LAN/NO-GO](P29-042-gate-lan-PENDING.md)
- [Recette finale métier](P29-043-parcours-final-PENDING.md)
- [Confidentialité et limites](P29-044-droits-confidentialite-PENDING.md)
- [Build local propre](P29-045-build-propre-PENDING.md)
- [Changelog préparatoire](CHANGELOG.md)
- [Version et statut](VERSION-PENDING.md)
- [État des 47 tickets](P29-046-etat-tickets.md)

### Licence et diffusion

Le fichier LICENSE racine observé est vide ; les crates DiskForge
ne déclarent pas de licence Cargo. Ne pas supposer open-source
ni choisir de licence à la place du propriétaire. Inventaire Cargo
verrouillé : 69 packages, 67 déclarent une licence SPDX selon
`cargo metadata --offline --locked`. Argon2/rand_core/sha2 MIT ou
Apache-2.0 ; rusqlite MIT ; zeroize Apache-2.0 ou MIT ; cap-std,
cap-fs-ext, rustix Apache-2.0 avec LLVM exception / Apache-2.0 / MIT.
Déclarations metadata seulement : notices, licences transitives,
assets/DA et analyse vulnérabilités à jour restent à vérifier.
Aucune diffusion/tag avant décision DEV.
