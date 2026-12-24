# P29-012 (#325) — socle de persistance privée Linux, recette PENDING

## Portée

Le serveur facultatif aura sa propre autorité. Le code fournit un point
d'entrée direct **Rust/Linux**, non raccordé à HTTP, Tauri IPC ou au cache
desktop : `DurableService::initialize(path)`, `reopen(path)`,
`provision_account` (opérateur explicite, aucun bootstrap implicite), puis
les méthodes authentifiées de `StorageService`. Le dossier doit exister,
être vide à l'initialisation, privé 0700, possédé par l'UID du service.
Ne jamais lui donner un dossier utilisateur général, monté en réseau ou partagé.

SQLite est ici un adaptateur local du **service**, et non le cache du desktop.
PostgreSQL reste la cible de la roadmap ; il n'est pas implémenté ou testé.
Aucun serveur actif, port, certificat, service système, firewall, partage
réseau, installateur ni activation des écrans n'est créé par cette tranche.

## Autorité et cohérence

* Migrations 001–005 du store durable neuf dans une transaction. Migration
  005 d'un schéma v4 exact vide autorisée; toute donnée de compte fixture
  ancienne sans credentials, version inconnue ou forme étrangère refusée.
  SQLite vérifie les FK, intégrité, schéma exact et cohérence des références.
* Provision explicite avec identifiant/quotas/root label et Argon2id (sel
  aléatoire et paramètres bornés) ; compte, hash PHC, quota et racine
  transactionnels. Aucun hash brut de mot de passe, bearer ou secret par
  défaut. Le PHC est un vérificateur sensible conservé dans la SQLite 0600,
  jamais renvoyé ni journalisé. Aucune inscription réseau.
* Le login durable relit la seule autorité SQL ; aucun stockage durable en
  mémoire de credentials ni seconde source. Sessions et grants de partage
  de durée bornée restent en mémoire et sont révoqués au restart. Audit des
  partages mémoire, non durable. Réutilisation des contrôles ACL, versions,
  quotas, upload et blob existants plutôt que duplication du moteur.
* Lock exclusif non bloquant sur fichier 0600, tenu dans StorageService
  jusqu'après fermeture DB/blobs. Racine 0700 et chaque ancêtre parcouru
  avec nofollow : UID root/service uniquement, aucun droit d'écriture
  groupe/autres sauf ancêtre sticky réellement root-owned. Fichiers
  réguliers, même device, nlink=1, identité inode/dev avant/après, mode 0600.
  VFS SQLite NOFOLLOW refuse volontairement les alias procfd ; chemin
  absolu fixe de l'opérateur, pré/post marche des ancêtres et comparaison
  d'identité sans fallback moins sûr. Liste bornée des types de FS locaux
  ext2/3/4/XFS/Btrfs/tmpfs/overlayfs ; FS inconnu ou réseau refusé.
  Les preuves actuelles sont sur tmpfs Linux isolé (restart de processus,
  **pas** persistance après extinction). Root/administrateur et processus
  malveillant même UID sont hors de cette frontière ; UID dédié, host
  et stockage local fiables sont obligatoires pour le déploiement.
* Rollback journal SQLite DELETE, synchronous FULL, aucune WAL/SHM ou
  sidecar étranger. Journal rollback régulier privé admis pour replay
  SQLite. À l'ouverture, chaque blob commis relu et vérifié SHA-256,
  inventaire exact. Toute réservation non terminée, blob manquant ou
  surnuméraire, corruption ou incohérence refuse le service et garde
  octets/quotas en place. `RecoveryRequired` est une indication bornée,
  pas une réparation. Aucun auto-delete, aucune réattribution, aucune
  annulation de réservation sur simple restart ; la maintenance réelle
  reste à concevoir et confirmer (#347/#350/#353).
* L'ancien format de backup v4 n'est **pas** autorisé sur le store durable
  v5 : ne jamais exporter les PHC avec le backup fixture. La sauvegarde
  durable devra avoir format/version/permissions/protection séparés
  (#345–349), restauration sans écrasement et nouveau login explicite.

## Recette reproductible

```sh
cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml
cargo fmt --manifest-path crates/diskforge-homecloud/Cargo.toml -- --check
```

Tests de la tranche : 2 comptes, vrais login/ACL/quota, données réellement
écrites/lues dans une fixture 0700, restart avec credentials persistants et
anciens tokens/grants refusés, collision de racine (rollback complet),
v4 vide migré et refus v4 compte non authentifiable, schema étranger,
mauvais modes/ancêtre writable et liens root/DB/lock, upload interrompu
réservé et sortie réelle d'un sous-processus de fixture sans destructeurs.
Le test enfant ignoré par le runner est lancé explicitement par le test
parent et doit sortir avec code 67.

## Garde-fous et suites

Les limites préparatoires restent **16 Mio/blob, 64 Mio/compte, 256 Mio
globaux et 128 réservations**, 64 comptes ; ne pas assimiler cette recette
à un NAS de production. Windows : aucun serveur durable compilé/activé
par ce changement. Préalables : test Linux hôte local réel / extinction
et redémarrage, protection sauvegarde/restauration v5, récupération
d'orphelins avec décision opérateur, limites configurables et streaming
réel borné, rôles/secret bootstrap CLI, PostgreSQL réel migrations
transactionnelles/ACL/quota parité, HTTP/TLS loopback puis validation LAN,
rate limit et audit durable, tests d'installation et GO du développeur.

Résultat de la recette isolée : Rust 1.100.1, Linux, release verrouillée et
offline : **43 tests réussis, 0 échec**, incluant les 6 nouveaux scénarios ;
1 helper ignoré par le runner principal mais effectivement lancé dans un
sous-processus par le test parent. Formatage et Cargo.lock inchangé.
Aucune validation réseau, physique ou Windows native par cette recette.
