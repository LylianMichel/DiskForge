# DFU-031 (#194) — connecteur natif HomeCloud HTTPS réel, optionnel

Base exacte #456 `8b935f4220231fc767fa8d1867c7007ce363393e`.
Feature Rust `loopback-client` OFF par défaut, indépendante de
`loopback-server` Linux. Aucun IPC/UI/routage automatique, pas de
second desktop, compte réel, DNS/proxy, connexion LAN/public, écoute
ou configuration externe. Le connecteur est un futur adaptateur
du volume distant FileForge, mode lecture seule initial.

## Contrat et frontières

- Sélection explicite SocketAddr IPv4 127.0.0.1:port non nul + CA PEM
  fournie par canal de confiance. Racines système non utilisées ;
  TLS1.3, ALPN http/1.1, chaîne/identité SAN IP validées par rustls,
  pas de skip verify, redirection, session resumption ou 0-RTT.
- Health / login / roots / folders / files / logout sur les routes
  existantes #456. Identifiants Rust existants et noms validés. Liste
  bornée 128, taille JSON 64 Kio, téléchargement ≤16 Mio et timeout
  total 8 s, headers et framing HTTP bornés par Hyper ; zéro décompression.
- Mot de passe emprunté, corps JSON et bearer en Zeroizing en mémoire,
  pas d'argument CLI, log, persistance, URL, cookie ou format Debug du
  jeton. Header Authorization marqué sensible ; buffers réseau de
  la bibliothèque peuvent contenir des copies temporaires, pas de
  garantie de purge de toute mémoire. Aucun token n'est retourné à l'UI.
- Session en mémoire et scope par observation : dossier racine
  observé dans session courante, fichier présent dans dernière liste
  de ce dossier, ACL recontrôlée par serveur. Cache effacé à chaque
  actualisation et déconnexion/refus sécurité/offline ; un ID n'est
  jamais une permission. Pas de chemins utilisateur ni liste globale.
- Download : serveur existant relit et vérifie blob contre DB, ajoute
  SHA-256 du payload vérifié dans header `x-homecloud-sha256` sur TLS
  authentifié. Client vérifie type/tailles/hash et rend uniquement les
  octets validés ; aucun fichier local écrit automatiquement. Ce hash
  authentifié par TLS n'est pas une signature ni un attendu indépendant,
  et le listing actuel ne fige pas de révision. Contrat versionné et
  écriture vers destination FileForge explicite restent à intégrer.
- Logout à distance confirmé si 204 ; bearer supprimé localement
  même hors-ligne. Un logout hors-ligne ne prouve pas une révocation
  serveur ; session distante expire selon sa politique. Reprise lecture :
  tentative manuelle avec login + nouvelle observation, aucune
  retransmission automatique. Pas de méthode write/upload/range resume.

Dépendances existantes Rustls/Hyper/Tokio/serde rendues optionnelles
multiplateforme ; http-body-util déjà verrouillé en transitif ajouté
directement, Want/Try-lock requis par Hyper client uniquement.
Rustls ring garde TLS1.3 réel avec warning upstream absence
post-quantum (pas de revendication PQ).

## Preuves réellement exécutées (cloud Linux)

`cargo test --release --offline --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-client,loopback-server`

45 unitaires + 3 intégrations TLS + 2 CLI = **50 tests verts** ;
1 crash_child ignoré par conception, exécuté en subprocess par
actual_process_exit_recovery de la base. Tests du nouveau client
contre le vrai serveur HTTPS fixture : CA différente refusée,
couple login invalide, deux owners, ID étranger/malformé refusés,
download exact taille/SHA, quota serveur vérifié via transport
de provisionnement fixture distinct (413), logout et re-login
explicite, arrêt serveur hors-ligne efface session.
Tests réponse JSON inconnue/dupliquée/traversée, taille absente/NULL
distinguées, digest invalide ou contenu altéré refusés, redirect
refusé. Les autres preuves serveur #456 demeurent.
Aucun secret réel, aucune connexion autre que localhost fixture.
Typecheck ARM64 MSVC tenté via `cargo check --offline --locked
--target aarch64-pc-windows-msvc --no-default-features --features
loopback-client` ; bloqué au build ring par clang absent dans cloud.
Ne pas prétendre Windows vérifié sans CI réelle.

## Gate #194

Critères lecture seule, confinement, quota sur fixture serveur et
offline/reconnexion, hash/ACL prouvés localement. Session révocation
testée via logout, serveur vérifie anciens jetons ; pas de reprise
upload distante (aucune méthode d'écriture cliente). DEV **PENDING**
compte/serveur dédié réel, TLS LAN, intégration UI/IPC FileForge,
secure credential provisioning, transport versionné/conditional GET,
Windows ARM64/x64 et CI intégrée. Pas de GO ni activation. #193–195
historiques et P29 #328–344 restent complémentaires et traçables.
