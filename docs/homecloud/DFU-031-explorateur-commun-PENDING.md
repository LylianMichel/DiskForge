# DFU-031 — Explorer HomeCloud dans Storage Suite

Base : `f72dece35a5b3b20c1402fab5f52e26e1e681976`. Ticket principal
#194 (connexion autorisée, lecture seule), complément #326 (interface
propriétaire), #335 (catalogue), #351 (TLS), #195 (sauvegarde distante).
Les tickets originaux restent distincts et ne sont pas clôturés par cet ajout.
La PR historique #217 concerne la stabilisation V1 et n'est pas cette intégration.

## Première tranche réelle : adaptateur Rust à session native

`explorer_bridge::HomeCloudExplorer` réutilise le client HTTPS loopback
existant (`loopback-client`, opt-in). Ce n'est pas une nouvelle pile réseau.
Il prend possession du client déjà connecté, avec CA explicitement choisie
par le Rust de confiance, authentification TLS et login préalable.
Il refuse un client non authentifié. Aucune connexion au démarrage.

- `roots()` actualise réellement les racines autorisées côté serveur.
- `open_root(revision, slot)` ne résout que la dernière liste native et
  consomme l'observation, y compris si la demande est refusée ou annulée.
  Une révision aléatoire par snapshot empêche de confondre deux comptes,
  rafraîchissements ou reconnexions ; elle n'est jamais une autorisation.
  Le serveur recontrôle l'ACL sur chaque liste.
- `ExplorerPage` est une projection sérialisable pour une future IPC :
  source HomeCloud loopback, capacité de l'adaptateur « lecture seule »,
  libellé et taille observés, aucun ID distant, jeton, credential, chemin,
  CA ou octet de fichier. Lecture seule n'est pas l'affirmation d'un rôle
  effectif complet du compte distant.
- Aucun téléchargement/écriture/transfert/renommage/corbeille dans cet
  adaptateur. Aucune persistance de session, export, logs ou cache.
- Les erreurs sont typées et statiques ; un échec réseau/TLS/ACL du
  client invalide sa session. Aucun affichage de lignes anciennes comme
  résultat courant. Le logout consomme l'adaptateur, révocation distante
  non prouvée en cas d'échec réseau.

## Architecture finale (PENDING)

```mermaid
flowchart LR
  UI[Explorateur commun] --> L[Onglet local FileForge]
  UI --> N[Onglet NAS HomeCloud]
  UI --> B[Onglet sauvegardes SyncForge]
  L --> LP[RootHandle local existant]
  N --> IPC[IPC typée lecture seule future]
  IPC --> Session[Session volatile par fenêtre]
  Trust[Provisioning natif de confiance] --> Session
  Session --> Adapter[HomeCloudExplorer]
  Adapter --> HTTPS[Client HTTPS TLS]
  HTTPS --> ACL[Serveur et ACL]
  B --> C[Manifestes versions / restauration vérifiée future]
```

Pas de montage NAS comme lettre de lecteur, ni de passage d'un identifiant
opaque dans une commande FileForge locale. Les types des trois onglets
doivent rester disjoints. Les sélections d'un onglet ne confèrent jamais
d'autorité pour un autre. À la fermeture de l'onglet/session, au changement
de compte, ou à une erreur, vider les projections et reprendre uniquement
sur une nouvelle demande explicite.

### Étapes suivantes

1. #194/#351 : implémenter et tester sur Windows/ARM64 + x64 un flux
   *natif* explicite pour choisir CA fiable, adresse loopback et compte,
   puis saisir la preuve d'authentification sans exposer de secret au
   WebView ni aux IPC, argv, URL, stockage ou journaux. Vérifier la
   confirmation de confiance dans un composant non contrôlé par le renderer.
   Un simple champ HTML password / invoke ou un booléen renderer ne suffit pas.
2. #194/#326/#335 : état Rust par fenêtre, IPC de consultation uniquement,
   DTO de projection, politique de révocation/fermeture et concurrence.
   Intégrer onglet distant à FileForge, séparé du navigateur local, avec
   libellé de droits/capacités, état hors ligne/refus et aucune valeur
   de démonstration en mode natif. Aucun token ou ID distant libre accepté.
3. #351 : étendre loopback vers LAN uniquement après décision confiance,
   identités TLS et validation réelle. Pas DNS, proxy, découverte ou port
   ouvert implicitement. PostgreSQL n'est pas une preuve de transport.
4. #195/#336–338/#345–349 : version/rétention, catalogue des sauvegardes
   distantes, manifestes, confirmation locale et restauration vérifiée
   vers cible distincte. Préserver la version récupérable et les quotas.
   Pas de suppression ni d'écrasement automatique.

Le crate Tauri n'a actuellement aucune dépendance HomeCloud et aucun
dialogue de mot de passe natif de confiance. Ajouter une commande login
acceptant un secret WebView contredirait la frontière de sécurité.
Ce lot n'enregistre donc **aucune IPC** et n'active pas HomeCloud dans
l'application ; aucune permission Tauri/OS/CI n'est changée. Il est
testable directement en Rust contre le vrai serveur Linux TLS de fixture.
Le test d'intégration ne lance pas un serveur utilisateur, NAS/LAN, un
service permanent, ou une base PostgreSQL. L'entrée desktop réelle reste
à valider ; aucune assertion de produit réseau prêt.

## Preuve cloud de cette tranche

Test réalisé le 24 décembre 2026 sur Linux cloud, aucun PC/HDD ni données
utilisateur. Commande verrouillée avec code Rust optimisé mais compilation
C non optimisée pour éviter le blocage de l'optimiseur sur le cloud partagé :

```sh
CFLAGS=-O0 cargo test --release --locked --offline \
  --manifest-path crates/diskforge-homecloud/Cargo.toml \
  --features loopback-client,loopback-server
```

**60 tests passés** : 54 unitaires, 4 intégrations TLS et 2 CLI.
Le helper crash marqué ignoré est invoqué par le test réel de récupération.
Nouveau test `explorer_bridge_real_tls_read_only_snapshot_scope` :
deux vrais comptes sur HTTPS loopback avec CA/cert de fixture, fichier de
3 octets provisionné par la voie test existante, séparations de comptes et
snapshots, refus des slots obsolètes/hors liste, projections sans IDs,
lecture réelle des métadonnées, logout et arrêt serveur refoulant le
nouveau listing. Aucun changement de lockfile, manifeste ou CI.
Le build release standard, la CI Windows et la saisie native de confiance
restent à valider ; ce test n'est pas une preuve de performance.
