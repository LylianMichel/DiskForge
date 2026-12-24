# P29-037 (#350) : point d'entrée de service privé

Le binaire Rust facultatif `homecloud-service` administre **uniquement**
un store Linux privé explicitement choisi (racine 0700, UID dédié). Aucune
entrée desktop, installation automatique, listener, serveur public ou port.
Pas de modification de pare-feu, ni de service système. #351 ajoute ensuite
le transport HTTPS loopback protégé, jamais une API HTTP sans TLS.

## Commandes de recette (dans une fixture)

```sh
cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml
cargo build --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --bin homecloud-service
```

Sous Linux, l'opérateur crée **lui-même** un nouveau dossier vide privé;
appelle `homecloud-service init ROOT`, puis `provision ROOT ACCOUNT LABEL
QUOTA_BYTES` avec le mot de passe transmis dans un pipe stdin privé fermé
après transmission (aucun argument de mot de passe ni variable
d'environnement lue, mot de passe de 12–128 octets, stdin terminal refusé).
Ne pas inclure un mot de passe réel dans une commande saisie ou un script
versionné. Pour le diagnostic volontaire, `check ROOT` ouvre et vérifie
le store, et ne renvoie ni identifiant ni métadonnées.

Les tests d'intégration démarrent le binaire réel avec deux comptes
artificiels, échouent sur doublon, secret manquant/argument invalide et
commande réseau hors portée, rouvrent le store avec le code durable et
contrôlent ACL et authentification. Sorties statiques sans mots de passe,
tokens, chemins ou identifiants. Le choix d'une installation finale,
sauvegarde v5 protégée, PostgreSQL, système service et TLS LAN est encore
PENDING (#351–360).

Recette réelle Linux release/offline, Rust 1.100.1 : 43/43 noyau et 2/2
intégration binaire, 0 échec ; helper crash exécuté dans son test parent.
Aucun changement des dépendances ou Cargo.lock.
