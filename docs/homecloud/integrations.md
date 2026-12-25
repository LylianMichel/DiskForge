# P29-008 (#321) – intégrations, menaces et environnement de test

**Revue du 25/12/2026** sur `dev` `112414cde0a1cb44dcc5827a185314f0aa062d12`.
Le périmètre retenu pour la préparation est le serveur personnel facultatif
HomeCloud au sein de Storage Suite, partage révocable en lecture seule et
essais avec deux identités distinctes. Cela ne vaut pas autorisation de
diffuser le logiciel, de connecter de vrais comptes, d'ouvrir un accès LAN
ou Internet, de dépenser de l'argent ou de démarrer un service permanent.
Le projet conserve ses droits réservés ; le fichier LICENSE de DiskForge
est toujours vide.

## Intégrations réellement présentes et décisions ouvertes

| Composant | État observé au commit de référence | Droits/coût/inconnues |
|---|---|---|
| Application commune | Rust/Cargo, React/TypeScript et Tauri 2.13.1 (lock desktop) | Un seul desktop/installeur ; [capabilities Tauri](https://v2.tauri.app/security/capabilities/), aucune permission renderer supplémentaire ; pas de diffusion autorisée |
| Service personnel | Crate privée `diskforge-homecloud` (`publish=false`), candidat serveur Linux séparé, Axum/Tokio/Hyper ; écoute HTTPS loopback uniquement | Pas de service permanent, compte fournisseur, DNS, adresse externe, reverse proxy, NAT ou abonnement engagé |
| Base de données | SQLite embarqué via rusqlite 0.44.0, libsqlite3-sys 0.41.0 ; adaptateur PostgreSQL 0.19.15 derrière feature Linux `postgres-metadata`, éprouvé sur PostgreSQL 17.12 | PostgreSQL est une option testée, non sélectionnée pour l'interface ni pour le serveur HTTPS courant ; choix de base de production, sauvegardes et administration non acquis |
| TLS | TLS 1.3, rustls/ring ; identité serveur et CA vérifiées, client limité au loopback | [RFC8446](https://www.rfc-editor.org/rfc/rfc8446.html) ; choix d'une PKI/CA LAN non acquis ; TLS ne prouve ni ACL applicative ni chiffrement au repos |
| Identités et accès | Argon2, secrets natifs, tokens bornés, contrôle serveur par objet, quotas et intégrité des transferts | Deux identités de fixture ; aucun vrai compte ni secret dans le dépôt. Partage révocable en lecture seule : modèle validé, pas déploiement réel |
| Stockage | Zone de test dédiée, ACL et protections contre alias/liens/reparse, journal et exercices de sauvegarde | #193–195 historiques, P07 transferts, P14 manifests ; rester hors des dossiers réels et recettes physiques séparées |
| Desktop natif | `homecloud-native` optionnelle Windows, cinq IPC candidats filtrés ; `HOST_RUNTIME_ALLOWED=false`, fonctionnalités par défaut vides | Le frontend ne reçoit ni secret ni chemin absolu ; aucune activation de la connexion native, aucun vrai dialogue graphique testé par la CI |
| Accès distant | Options étudiées dans #193 ; aucun choix de fournisseur ou accès déployé | Aucun port public, domaine, certificat commercial, VPN, relais ou reverse proxy engagé. Coût et droits réseau à décider séparément |

Sources exactes dans le dépôt : `crates/diskforge-homecloud/Cargo.toml`,
`crates/diskforge-homecloud/Cargo.lock`, `src-tauri/Cargo.toml`,
`src-tauri/Cargo.lock`, `src-tauri/capabilities/default.json` et
`src-tauri/src/services/homecloud_host.rs`. Le `default = []` des deux
manifestes n'active ni serveur distant ni hôte candidat. L'hôte candidat
n'inclut pas la feature serveur ; le code maintient en plus son verrou.

## Inventaire de licences de la préparation (pas un avis de redistribution)

Dépendances directes versionnées du crate HomeCloud, relevées du manifeste
et du lock exact. `cargo fetch --locked --manifest-path crates/diskforge-homecloud/Cargo.toml` a récupéré les paquets du registre officiel avec les sommes verrouillées le 25/12 ; lecture de leurs `Cargo.toml` distribués et inventaire des fichiers de licence, 21/21 concordants. Les déclarations SPDX ci-dessous sont celles des versions effectivement téléchargées, pas une autorisation de redistribution du binaire complet.

| Dépendance exacte | Licence déclarée / preuve de paquet |
|---|---|
| argon2 0.5.3 | `MIT OR Apache-2.0` ([paquet exact](https://crates.io/crates/argon2/0.5.3)) |
| rand_core 0.6.4 | `MIT OR Apache-2.0` ([paquet exact](https://crates.io/crates/rand_core/0.6.4)) |
| sha2 0.11.3 | `MIT OR Apache-2.0` ([paquet exact](https://crates.io/crates/sha2/0.11.3)) |
| zeroize 1.9.2 | `Apache-2.0 OR MIT` ([paquet exact](https://crates.io/crates/zeroize/1.9.2)) |
| rusqlite 0.44.0 | `MIT` ([paquet exact](https://crates.io/crates/rusqlite/0.44.0)) ; libsqlite3-sys 0.41.0 déclare MIT dans son paquet exact ; SQLite lui-même dans le [domaine public déclaré par ses auteurs](https://www.sqlite.org/copyright.html). Les notices de build restent à auditer. |
| tokio 1.55.0 | `MIT` ([paquet exact](https://crates.io/crates/tokio/1.55.0)) |
| tokio-rustls 0.26.6 | `MIT OR Apache-2.0` ([paquet exact](https://crates.io/crates/tokio-rustls/0.26.6)) |
| ring 0.17.14 | `Apache-2.0 AND ISC` ([paquet exact](https://crates.io/crates/ring/0.17.14)) ; notices `LICENSE`, `LICENSE-BoringSSL`, `LICENSE-other-bits` à conserver selon leurs conditions |
| rustls 0.23.49 | `Apache-2.0 OR ISC OR MIT` ([paquet exact](https://crates.io/crates/rustls/0.23.49)) |
| rustls-pemfile 2.2.0 | `Apache-2.0 OR ISC OR MIT` ([paquet exact](https://crates.io/crates/rustls-pemfile/2.2.0)) |
| hyper 1.13.1 | `MIT` ([paquet exact](https://crates.io/crates/hyper/1.13.1)) |
| hyper-util 0.1.22 | `MIT` ([paquet exact](https://crates.io/crates/hyper-util/0.1.22)) |
| serde 1.0.230 | `MIT OR Apache-2.0` ([paquet exact](https://crates.io/crates/serde/1.0.230)) |
| serde_json 1.0.157 | `MIT OR Apache-2.0` ([paquet exact](https://crates.io/crates/serde_json/1.0.157)) |
| http-body-util 0.1.5 | `MIT` ([paquet exact](https://crates.io/crates/http-body-util/0.1.5)) |
| cap-std 4.0.3 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` ([paquet exact](https://crates.io/crates/cap-std/4.0.3)) |
| cap-fs-ext 4.0.3 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` ([paquet exact](https://crates.io/crates/cap-fs-ext/4.0.3)) |
| rustix 1.1.7 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` ([paquet exact](https://crates.io/crates/rustix/1.1.7)) |
| axum 0.8.9 | `MIT` ([paquet exact](https://crates.io/crates/axum/0.8.9)) |
| postgres 0.19.15 | `MIT OR Apache-2.0` ([paquet exact](https://crates.io/crates/postgres/0.19.15)) |
| windows-sys 0.61.2 | `MIT OR Apache-2.0` ([paquet exact](https://crates.io/crates/windows-sys/0.61.2)) |
| diskforge-domain (interne) | Droits du projet réservés ; aucun octroi de licence |
| PostgreSQL 17.12 (serveur fixture) | [PostgreSQL License](https://www.postgresql.org/about/licence/), permission d'utilisation sans redevance assortie de conditions de notices lors de la copie/diffusion ; ne couvre pas toute l'image Debian |
| Docker Engine/Moby (runner fixture) | [Licence du dépôt amont Moby](https://github.com/moby/moby/blob/master/LICENSE) ; version runner et notices image à relever avant redistribution ; Docker Desktop n'a pas été prévu/acheté |

Les notices complètes de redistribution et l'arbre transitif complet
(notamment code natif, image Debian, outils de build, polices/assets et
desktop) restent à auditer avant diffusion ; aucun droit de redistribution
n'est présumé. Un logiciel sans redevance de licence n'est pas
nécessairement gratuit à exploiter. Aucune dépense ou inscription à un
service payant supplémentaire n'a été effectuée dans cette préparation ;
le quota/facturation du runner GitHub, le matériel, le stockage, la
consommation électrique et l'entretien de l'hôte réel ne sont pas chiffrés.

## Environnement réel de test et preuve CI

Le relevé cloud de [setup.md](setup.md) du 24/12 reste historique et ne
décrit pas le runner CI. La CI du commit exact ci-dessus
[51830807565](https://github.com/LylianMichel/DiskForge/actions/runs/51830807565)
a terminé avec succès (événement push dev, tentative 1). Deux jobs réussis :

- [Linux](https://github.com/LylianMichel/DiskForge/actions/runs/51830807565/job/160238958373) :
  fixtures d'intégration, frontières IPC/confidentialité, hôte candidat
  hors connexion, frontières de fenêtre sans WebView, PostgreSQL + HTTPS
  + client sur fixture.
- [Windows ARM64](https://github.com/LylianMichel/DiskForge/actions/runs/51830807565/job/160238958567) :
  tests HomeCloud release, client HTTPS, dialogue natif non interactif,
  lecture CA avec fixtures NTFS dédiées, hôte candidat sans IPC/dialogue
  interactif et compilation Tauri candidate sans démarrage d'application.

La procédure réelle est
`crates/diskforge-homecloud/scripts/test-postgres-docker-fixture.sh`.
Uniquement runner Linux GitHub-hosted isolé, daemon Docker local Unix,
image `postgres:17.12-bookworm` épinglée sur
`sha256:b05ed042e6779f57c6a9b67eb475035c254a7ac8b6dfb1280491aa5bd83da3b8`.
Elle crée un tmpfs dédié et une base éphémère, vérifie l'écoute PostgreSQL
sur 127.0.0.1 uniquement, port aléatoire non privilégié différent de 5432,
SCRAM et rôle de fixture sans privilèges administratifs. Le mode réseau
host est limité à ce runner jetable, sans publication Docker de port ni
accès distant ; secrets générés pour l'essai, puis arrêt et suppression
des ressources dédiées contrôlés. Les tests exécutés avec les features
`postgres-metadata,loopback-server,loopback-client` utilisent Cargo en
mode locked/offline après récupération des dépendances verrouillées.

Les tests du dépôt couvrent notamment les migrations PostgreSQL, les
identifiants, les permissions entre deux comptes et quotas concurrents
(`postgres_metadata.rs`), HTTPS réel avec identité TLS validée,
upload/download, objet étranger, intégrité, interruption, accès révoqué
et limites de débit (`tests/loopback_https.rs`), la sauvegarde/restauration
de fixture, ainsi que l'isolation des résultats obsolètes. Les doubles
de test `FixtureCatalog`, grants et données fictives restent distincts
de ces essais réels en loopback. Aucun compte réel, réseau à deux
machines, vrai hôte LAN, installation finale, restauration de données
personnelles ou recette graphique réelle n'est attesté.

## Recette DEV restante / critères de passage

- Avant toute installation réelle : choisir OS/hôte de service, stratégie
  DB et stockage, budget et droits exacts ; isoler données et comptes de
  test, ne pas utiliser de dossiers réels ni de réseau non autorisé.
- Pour toute ouverture LAN future : identité TLS, filtrage réseau et ACL
  objet, quota concurrent, interruption, reprise, révocation, hash,
  tailles divergentes, alias et liens/reparse, sauvegarde DB/blobs
  cohérente et restauration dans une zone neuve. Accès distant/public
  non autorisé à ce stade. Ne pas s'appuyer sur RLS seul ([PostgreSQL](https://www.postgresql.org/docs/current/ddl-rowsecurity.html)).
- Maintenir les refus : offline/obsolescence visibles ; aucune taille
  inventée, réauthentification silencieuse ou transfert automatique.
  P29-010..047, #94/#143 et #193–195 restent des validations distinctes.
- GO #321 : confirmer explicitement le périmètre de l'environnement
  isolé déjà éprouvé, les outils/dépendances et leurs conditions
  d'utilisation pour ces seuls essais, sans frais supplémentaires,
  sans activation réseau réelle et sans redistribution. Le coût
  d'exploitation, l’audit transitif et les droits de
  diffusion restent documentés comme inconnus, pas comme approuvés.
  Cette revue ne change ni l'état des fonctionnalités ni celui du ticket.
