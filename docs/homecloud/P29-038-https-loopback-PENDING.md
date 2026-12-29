# P29-038 (#351) — HTTPS loopback protégé, LAN PENDING

## Tranche effectivement implémentée

Feature Cargo optionnelle `loopback-server` Linux seulement dans le service
séparé `homecloud-service`. Aucun changement desktop/IPC, aucun lancement
automatique, aucun port permanent/public. La seule adresse possible est
`127.0.0.1:0` (port choisi par l'OS et annoncé au démarrage). Le service
ne peut pas recevoir une adresse d'écoute depuis un argument, variable,
requête ou fichier. Un seul binaire serveur facultatif, pas de duplication
du moteur ACL/quotas/stockage. Ni LAN, ni PostgreSQL, ni NAS de production.

Le sous-programme explicitement compilé avec la feature :

```sh
cargo build --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-server --bin homecloud-service
homecloud-service serve ROOT CERT_PEM KEY_PEM
```

ROOT est le store privé déjà initialisé par l'opérateur. Les fichiers de
certificat et clé doivent être des fichiers réguliers 0600 dans des dossiers
privés 0700 sous des ancêtres vérifiés (UID dédié, aucun lien, nlink=1).
Aucune génération de certificat ni installation de CA implicite en service.
Le serveur affiche seulement l'adresse loopback (sans secret) et s'arrête
sur Ctrl+C. TLS 1.3, suite cryptographique classical ring/rustls ; **pas**
de promesse de post-quantique. Le client doit vérifier chaîne et SAN/IP
127.0.0.1 contre sa CA choisie explicitement ; pas de désactivation de
validation et pas de fallback HTTP clair. Le test génère une CA et une
paire clé/certificat valides éphémères avec OpenSSL dans un dossier
synthétique privé, ne les commite jamais et ne modifie aucun trust store.

## API expérimentale versionnée

| Méthode | Route | Accès |
|---|---|---|
| GET | /v1/health | uniquement status minimal |
| POST | /v1/login | JSON compte/mot de passe dans TLS, renvoie bearer aléatoire |
| POST | /v1/logout | bearer, révocation |
| GET | /v1/roots | bearer, owner déduit en Rust |
| GET | /v1/folders/{id} | bearer, contrôle owner existant |
| GET | /v1/files/{id} | bearer, octets vérifiés SHA-256, aucune extension de chemin |
| POST | /v1/upload | bearer et octets bornés + headers x-homecloud-folder/label/sha256 |

Le transport ne reçoit jamais de racine ou de chemin OS du client. L'ID
opaque ne confère pas d'accès : le service revalide le token et les droits
avant chaque opération. Auth header strict, un seul bearer hex 64 chars,
pas de cookie, pas de query, aucun Origin navigateur/CORS, Host exact
loopback:port ; réponses `no-store`, `nosniff`. Aucun log de requête,
champ secret, URL d'auth, identifiant, token, mot de passe ou clé privée.
Les seules réponses contenant un bearer sont les login HTTPS réussis ;
elles doivent rester en mémoire du client, jamais dans URL ou logs.

4 connexions maximum, 1 worker blocking de stockage (pas de file de
mutations illimitée), budget login global 12/minute ; 5 s handshake et
headers, 15 s durée de la connexion, 32 headers / 16 Kio buffer, login
512 octets, upload expérimental **1 Mio max** (taille exacte et hash
prévalidés, puis moteur natif revalide quota/hash) ; téléchargement
borné aux 16 Mio du store. Le POST upload reçoit maintenant les frames
par file bornée et vérifie sur inode anonyme avant la copie interne par
flux (voir P29-015). Le client et le download emploient encore des buffers
bornés ; pas de streaming NAS haute capacité. Toute requête interrompue
peut avoir déjà engagé une opération native : la réponse réseau ne vaut
pas preuve de rollback, ne pas réessayer automatiquement. La fermeture
arrête l'écoute et attend les connexions bornées. Les mutations natifs
restent sous les garanties du store, verrou maintenu par l'opération.
Restauration, versions complexes/partages distants, audit durable et
gestion du restart après orphelin : pas exposés par ces routes.

## Dépendances et contrôle exact

Versions directes non-yank épinglées à partir de l'index officiel crates.io :
Axum 0.8.9, Tokio 1.55.0, Tokio-rustls 0.26.6, Rustls 0.23.49 (ring),
rustls-pki-types 1.16.0, Hyper 1.13.1, Hyper-util 0.1.22, Serde 1.0.230,
Serde-json 1.0.157. Documentation officielle :
https://docs.rs/axum/latest/axum/extract/struct.DefaultBodyLimit.html
https://docs.rs/tokio-rustls/latest/tokio_rustls/server/struct.TlsAcceptor.html
https://docs.rs/rustls/latest/rustls/struct.ConfigBuilder.html
https://docs.rs/hyper-util/latest/hyper_util/service/struct.TowerToHyperService.html
Le Cargo.lock inclut 53 nouvelles entrées registry avec checksums ;
les 69 anciennes versions et checksums sont identiques. Cargo-audit
non disponible dans cette recette : audit de vulnérabilités à faire
avant toute diffusion. Feature désactivée par défaut, code réseau
compilé uniquement sous Linux avec choix explicite.

```sh
cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-server
cargo fmt --manifest-path crates/diskforge-homecloud/Cargo.toml -- --check
```

Linux isolé : test réel sur le socket éphémère avec deux comptes,
certificat/CA éphémères, SAN/IP exact, mauvais SAN/CA refusés,
plaintext sans réponse HTTP, contrôle Host/Origin/query, login incorrect,
ACL intercomptes, hash incorrect, upload/download exact, logout/reopen
durable. Test du binaire lui-même et clé world-readable/symlink refusée.
Recette LAN, certificat de déploiement, tests de charge/DoS, navigateur,
TLS réseau distant, PostgreSQL, audit, sauvegarde durable, véritable
service système et GO DEV restent PENDING (#352–360).

**Résultats réellement observés sur Rust 1.100.1/Linux isolé :** release
verrouillée/offline avec feature : **47/47** (43 noyau, 2 CLI réel, 2
HTTPS réel dont binaire et shutdown SIGINT) ; sans feature : **45/45**
(43 noyau + 2 CLI), aucune écoute dans ce build. Helper de crash marqué
ignored pour le runner direct mais exécuté par son test parent. Formatage
et diff check réussis. CLI provision exige désormais UTF-8 valide 12–128
octets (transport login JSON). Cette preuve est de loopback, pas de LAN
ou d'installation Windows/VPN/Docker.

## Maintenance du parseur PEM (RUSTSEC-2025-0134)

Le wrapper non maintenu `rustls-pemfile` est remplacé par le parseur sous-jacent officiel `rustls-pki-types` déjà verrouillé en 1.16.0. L’adaptateur conserve les catégories reconnues précédentes dans leur ordre (y compris les catégories reconnues non autorisées pour certificats/clefs, qui sont donc refusées par les consommateurs), le traitement historique des étiquettes non exposées, et retourne les erreurs de parsing à la couche de décision statique. Aucun filtre de type susceptible de masquer une clef dans un paquet de CA, aucune dérogation TLS, ni changement de limites, de lecture privée, de règles de permission ou de transport. Les contrôles chaîne, clé unique, CA maximum 4, TLS 1.3 et localhost restent identiques. La recette synthétique couvre chaîne valide, type mélangé, clef dupliquée, malformation finale et nombre excessif. Elle ne valide pas LAN, distribution ou GO.

**Protection complémentaire des DER temporaires :** les types de clef de rustls-pki-types 1.16.0 implémentent `Zeroize` mais pas `Drop` automatique. Chaque section décodée est désormais enveloppée immédiatement dans un propriétaire opaque `Zeroizing<Vec<u8>>`, sans duplication ni Debug. Les sections refusées et toute première clef abandonnée sur doublon, section mélangée ou malformation finale sont effacées à leur destruction. La clef acceptée est transférée à rustls seulement après validation complète de la sélection, par déplacement de la même allocation (test d'identité du pointeur sans lecture post-libération). L'effacement des buffers internes du parseur/tls et de la clef après transfert à rustls n'est pas attesté par cette protection. Les refus et règles de parsing restent ceux de la migration précédente.


## Candidat de revue LAN privé — décision du 27/12/2026

Le périmètre choisi est désormais **LAN privé uniquement** ; aucun
accès WAN, publication publique, relais/VPN, découverte automatique,
redirection de port ou modification automatique du pare-feu. Ce choix
autorise la préparation du contrat, pas l'écoute réseau ni le déploiement.

Le contrat existant `transport_policy::review_transport` reste inchangé.
Le candidat plus étroit `review_private_lan_pair` exige une proposition
explicite : adresse d'interface IPv4 RFC1918 et port précis, un seul hôte
client RFC1918 distinct, préfixe IPv4 choisi dans le bloc RFC1918,
hôtes non réseau/non broadcast du même sous-réseau, identité IP TLS
attendue égale à l'adresse choisie et empreinte CA SHA-256 indépendante
attendue non nulle. L'IPv6, les adresses mappées, link-local et les
préfixes /31 ou /32 restent exclus de cette première recette bornée.
Le résultat positif est exclusivement `LanReviewRequired`, identique
au statut de revue existant. Les champs sont des intentions de
configuration, pas des observations fiables ni des attestations d'identité.

Les quatre tests ajoutés au module pur couvrent :
- revue seulement, sélection explicite et refus du mode non vérifié ;
- adresses ambiguës, hors périmètre, identiques, réseau/broadcast,
  client dans un autre sous-réseau ou sur une autre famille IP ;
- préfixes impossibles, IP TLS différente, digest CA absent ;
- cas valides et frontière de chacun des blocs privés IPv4.

Aucune modification de `LoopbackServer::bind`, des routes, du client,
de l'IPC, des features Cargo ou des permissions ; aucun socket créé par
ces tests. Aucun résultat de test n'est revendiqué avant CI exacte.

Pour un futur candidat LAN réellement connecté, ce contrôle de dossier de
revue doit être suivi d'un inventaire OS fiable de l'interface et de son
préfixe, validation de l'interface exacte et des limites d'écoute,
comparaison du véritable pair accepté à l'adresse client autorisée
(ni DNS ni en-têtes HTTP ne prouvent cette identité), TLS 1.3 avec
validation cryptographique de la chaîne, SAN IP exact, empreinte CA
indépendamment confirmée et nouvelle confirmation native distincte.
Le serveur conserve authentification, ACL par compte/dossier, quotas et
limites, révocation, confidentialité des logs, aucun fallback HTTP ;
une IP autorisée ne confère **aucun** droit applicatif. Ne jamais
réutiliser le retour du contrat comme permission durable ou preuve TLS.

La recette cible #351 exige deux appareils/VMs isolés sur un réseau
privé déjà autorisé, identités et dossiers fictifs distincts, CA reçue
par canal indépendant sans modification du trust store OS, vérification
de l'adresse/du certificat et des droits réels, refus d'un pair différent,
chaîne/SAN/CA erronés et jeton expiré/révoqué, contenu et empreinte
SHA-256 vérifiés sur les deux extrémités, arrêt sans listener résiduel.
La vérification d'interface/du pare-feu est un prérequis, jamais une
autorisation implicite de les modifier. Le jalon #355 ajoute le rejeu
des tests précédents, permissions et plan de restauration sur la cible,
plus la décision DEV. La recette loopback réussie #579 reste une preuve
locale uniquement. **#351 et #355 restent PENDING / NO-GO.**

### Confrontation d'observations (candidat pur, sans activation)

Le contrat `review_private_lan_socket_observation` réutilise la revue de
paire existante, puis confronte l'interface et le préfixe sélectionnés à
une seule correspondance dans l'inventaire local, l'adresse/port réellement
rapportés par le listener et le côté local d'une connexion acceptée, et
l'IP exacte du client accepté (port source non nul mais non fixé). Un
changement d'adresse, de préfixe, une interface absente/ambiguë, une
écoute wildcard, un autre port ou pair, y compris voisin du même
sous-réseau, sont refusés. Les octets de CA sélectionnés séparément sont
bornés à 64 Kio et leur SHA-256 doit correspondre à l'empreinte attendue
indépendamment ; ce contrôle refuse une substitution, pas un certificat
invalide. Le seul statut favorable reste `LanReviewRequired`.

Les observations sont des **valeurs d'entrée pour une recette pure** :
le code ne lit ni interface, ni socket, ni système de fichiers, ne
déduit aucun droit et n'est pas branché au listener ou au client.
L'adaptateur natif futur devra obtenir ces valeurs dans une observation
OS fraîche et fiable (jamais d'en-tête HTTP, DNS ou renderer), gérer
identité/génération d'interface et annulation/arrêt, puis vérifier
cryptographiquement chaîne/SAN/pair, durée et révocation, authentification
et ACL. La comparaison d'octets CA n'est pas le parsing d'un certificat
et ne constitue pas un handshake. Les tests de cette primitive, le
TLS mémoire et les preuves loopback demeurent distincts de la vraie
recette LAN sur deux cibles autorisées. Aucun port, découverte,
pare-feu, fonctionnalité runtime ou service modifié ; #351/#355 restent
PENDING/NO-GO.
