# P14-020 (#158) — Préparation du canal TLS et de l’appairage

Le candidat réutilise Rustls 0.23.49, ring et tokio-rustls déjà verrouillés
dans le crate HomeCloud, le seul à porter les dépendances TLS actuelles.
Le module optionnel `sync_pairing` est une frontière de transport partagée,
pas une nouvelle fonction HomeCloud. Aucun changement de lockfile,
de graphe Tauri par défaut ni d’adaptateur de transfert SyncForge.

## Contrat du candidat hors réseau

- Deux approbations locales distinctes : nonce public de 256 bits généré
  avec l’entropie OS, empreintes SHA-256 DER de chaque certificat **vérifiées
  indépendamment hors du canal à approuver**, révision et durée de vie
  maximum 120 s. L’identité de serveur doit correspondre au SAN via WebPKI.
  Ni TOFU ni vérificateur de certificat permissif.
- Approvals non clonables/non sérialisées, utilisées au maximum une fois,
  même si une erreur ou une annulation interrompt le handshake.
  La révision atomique est relue avant et après l’échange ; la révocation
  pendant une tentative doit incrémenter cette révision. Aucune réutilisation
  d’une approbation consommée. L’horloge monotone borne la tentative à 8 s.
- Configurations neuves, TLS 1.3 uniquement, certificats clients
  obligatoires vérifiés WebPKI, CA explicites, ALPN `diskforge-sync-pair/1`,
  pas de ticket de reprise ni de 0-RTT. Après handshake, comparaison
  exacte du certificat feuille réellement observé aux deux extrémités.
- Trame fixe de 140 octets : version, nonce, révision, empreintes locales
  et distantes dans leur ordre, authentifiées par HMAC-SHA256 sur un
  export TLS lié au nonce de la connexion. Le destinataire refuse une
  trame étrangère, mutée, issue d’un autre export ou d’une direction
  incorrecte. Aucun assemblage de chemin, contenu de fichier ou octet
  de transfert transmis. Le résultat ne retourne pas la connexion.
  Un reçu est une observation locale de l’appairage ; **aucun droit
  fichier** et pas une preuve de consentement durable distant.

## Recette automatisée proposée (CI Linux et types Windows ARM64)

```sh
cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-client --lib sync_pairing::tests
cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-client --test sync_pairing_tls
```

Sous Linux, les tests génèrent des certificats privés éphémères ECDSA
via OpenSSL dans un répertoire temporaire 0700, puis effectuent le
handshake cryptographique réel via `tokio::io::duplex`, sans socket.
Ils ciblent les certificats mutuellement vérifiés, les nouveaux certificats
valides mais non épinglés, les CA étrangères des deux côtés, le client
anonyme, le nonce différent, la révision devenue périmée pendant la
connexion et l’interruption réelle d’une tentative. Les tests de politique
ciblent refus sans confirmation, expiration, révision, consommation,
révocation, direction, mutation et rejouement d’une trame avec un autre
export. Ni clé, secret ni sortie brute OpenSSL n'est publié.
La cible CI Linux exécute déjà les features TLS existantes ; Windows
ARM64 compile le module et exécute les tests de politique avec
`loopback-client`, mais cette recette de certificats dépend d’OpenSSL
Linux et n’est pas déclarée exécutée sur Windows.

Les commandes et assertions ci-dessus constituent la recette **à
vérifier par CI sur le SHA exact** ; pas de résultats revendiqués avant
observation des logs de cette PR.

## Ce qui reste volontairement bloqué

La future UI native doit gérer la confiance indépendante (affichage
d’empreinte, confirmation réelle, durée de vie et source des certificats),
un registre de nonces/révocations persistant si nécessaire, la gestion
du cycle de vie des identités et la relance explicite après refus.
Le module n’est pas relié aux mocks existants ni aux droits sur dossiers :
#159, #160, #161, #163 et les recettes LAN ne sont pas validés. Aucune
écoute réseau, IPC, activation de transport, ouverture de port, firewall,
service, partage de fichier, accès PC ou publication. #158 ne se clôture
qu’après réelle vérification et GO développeur.
