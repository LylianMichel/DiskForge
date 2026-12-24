# DFU-031 (#194) — connecteur lecture seule, scénario hors réseau

**PENDING**, dépend de #193 et #186. Cette branche ajoute uniquement un
adaptateur en mémoire dans `crates/diskforge-native/tests/support/homecloud`.
Il ne peut pas se connecter, télécharger, ouvrir une URL, enregistrer un
secret ou envoyer une requête. Pas de nouvel IPC, flag ou dépendance. Le
compte fictif et son grant ne constituent jamais une authentification réelle.

## Modèle testé

- Catalogue de 64 objets maximum, 128 Kio/objet et 256 Kio cumulés ; aucune
  résolution de chemin. Chemins relatifs guidés par la politique SyncForge,
  préfixe exact, fichiers ancêtres et collisions de casse refusés.
- Metadata de fichiers enfants directs, lecture d'une tranche explicite de
  16 Kio maximum. Version opaque identique exigée à chaque tranche.
- 128 tentatives max, quota session en octets au plus 256 Kio, octets relus
  comptés. Contrôle avant copie de données. Le meter n'expose que les compteurs.
- Reprise explicite seulement après nouvelle vérification exacte du grant,
  version, plage, quota et connectivité. Expiration ou révocation bloque les
  lectures ultérieures, indépendamment de la connectivité. Pas de réessai ni
  de remise à zéro automatique.

## Validation

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test homecloud_preparation
```

Hors réseau : cas valides, reprise, refus de révocation/expiration/offline,
quota/rejeu, plage débordante, version incorrecte, scope, catalogue hostile,
taille inconnue non représentée et limites. Aucun secret n'est stocké ni
journalisé ; les identifiants sont fictifs, les retours d'erreur sont des enums.
Pas de promesse de liste exhaustive : répertoires, Unicode, pagination et
identité serveur réelle ne sont pas représentés par cette maquette.

## Restant

DEV approuve et ouvre le compte/serveur dédié avec droits serveur en lecture
seule vérifiés ; intégrer un vrai coffre et TLS/origine, parser les réponses
hostiles sans entités externes, traiter quotas/réponses partielles, limites
temps/mémoire, authentification/révocation effective puis tester les API
réelles. Aucune activation ni opération d'écriture. La preuve fixture n'est
pas celle du serveur. Aucun compte distant et aucun transfert jusqu'au GO.
