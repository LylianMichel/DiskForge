# P14-020 (#158) — Recette TCP locale du candidat mTLS

Deux tests complémentaires du moteur déjà intégré dans #560 sont proposés
pour CI Linux uniquement avec les fonctionnalités TLS existantes :

```sh
cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-client --test sync_pairing_tls sync_pair_tcp_tls13
```

La recette utilise deux extrémités TCP du système, deux identités ECDSA
distinctes, deux approbations explicites propres à chaque rôle
et le même moteur Rustls mTLS 1.3 déjà intégré. Les empreintes
attendues sont déterminées à partir des certificats de fixture avant
le handshake; elles ne sont jamais apprises depuis la connexion.
Le consentement est représenté par une fixture, pas une validation
effectuée par un utilisateur réel.

- Succès des deux reçus locaux avec les deux identités et épingles
  attendues, puis refus d'un certificat serveur distinct mais signé
  par la même CA et doté du même SAN.
- Annulation d'une tentative suspendue et fermeture effective de sa
  connexion TCP; refus du côté serveur, absence de reçu, puis refus
  des deux approbations consommées malgré une nouvelle connexion.
- Adresse littérale IPv4 127.0.0.1, port 0 attribué par le noyau,
  vérification croisée des adresses de socket, un seul accept et
  suppression immédiate du listener. Aucun port externe, route LAN,
  nom DNS résolu, pare-feu, service ni accès à un PC.
- Identités privées éphémères de fixture uniquement dans un répertoire
  temporaire 0700, suppression en fin de test; aucune impression des
  clés, empreintes ou contenus. Aucun octet de fichier ni autorité de
  fichier, aucune modification du moteur, de l'IPC ou des dépendances.

Les deux extrémités exécutent leurs tâches de handshake dans le même
processus de test. Il ne s'agit pas encore d'une recette à deux processus,
deux machines, d'une intégration native, ou d'une UI d'appairage.
Les tests de TLS duplex précédents restent inchangés. Les résultats
ci-dessus ne sont à déclarer réussis qu'après CI du SHA exact.
Pas de clôture #158 : confiance native indépendante, cycle de vie des
identités, révocation durable et preuve LAN restent à valider.
