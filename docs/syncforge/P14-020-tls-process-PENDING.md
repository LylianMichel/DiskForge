# P14-020 (#158) — recette mTLS indépendante par processus

Complément de [#560 et #564](P14-020-tls-tcp-loopback-PENDING.md).
La recette de `sync_pair_process_tcp_tls13_success_refusal_expiry_and_interruption`
lance le binaire **du test**, non l'application, comme processus enfant
serveur. Le processus parent joue le client ; chacun effectue sa propre
validation et détient sa propre approbation en mémoire. Le test enfant
est ignoré sans lancement explicite par le parent.

```sh
cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-client --test sync_pairing_tls sync_pair_process_tcp_tls13_success_refusal_expiry_and_interruption -- --nocapture
```

Les identités ECDSA réelles et la CA restent des fixtures OpenSSL
éphémères. La clé privée du serveur (et uniquement celle-ci) est copiée
dans son sous-dossier 0700, avec les certificats attendus. Le parent connaît
les épingles avant toute connexion. Le nonce aléatoire du test est partagé
par le harnais ; aucune donnée d'appairage réelle ni clé dans la ligne de
commande ou les logs. Les deux processus appartiennent au même UID : ce
n'est pas une preuve d'isolation des droits ou d'une confiance native
indépendamment confirmée par des utilisateurs.

| Cas | Observation exigée |
|---|---|
| Accepté | Deux reçus mTLS 1.3, révision 7, épingles exactes et nonce partagé |
| Épingle étrangère | Certificat valide même CA/SAN mais empreinte différente, refus explicite client |
| Code/nonce différent | Liaison cryptographique refusée côté serveur, aucun reçu client |
| Expiration locale | Approbation du serveur expirée avant début, refus, aucun reçu client |
| Interruption TCP | Client suspend son handshake puis ferme la connexion réelle, serveur refuse |

Dans chaque cas, les deux instances contrôlent que l'approbation locale
est consommée (une nouvelle tentative est refusée), l'enfant se termine
et son contenu de fixture demeure identique. Un garde de processus
interrompt/récupère l'enfant en cas d'échec. Pas de second listener
persistant : adresse IPv4 littérale 127.0.0.1, port 0, un seul accept et
fermeture immédiate du listener. Pas de DNS ni LAN, pas de serveur réel,
pas de transfert de fichier ni autorité de fichier, pas de changement
de code de production, IPC applicative, firewall ou dépendance. Le tuyau
de contrôle du seul test communique le port éphémère et un marqueur
de succès, pas les clés ni les frames.

La suite intégrée ne réussit que si les cinq cas sont effectivement
exécutés et leurs assertions satisfaites. La commande ciblée avec
`--nocapture` affiche également `DF_PAIR_PROCESS_CASE_PASS` par cas.
Vérifier le résultat sur le SHA exact avant déclaration de succès.
Cette recette ne prouve pas une connexion sur deux PC, ni la persistance
des identités, une révocation durable ou le consentement UI réel.
La recette LAN de #177 demeure séparée. Le GO DEV de #158 reste requis.
