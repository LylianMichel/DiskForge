# [P14-037] Documenter NAT et accès distant hors MVP. (tâche roadmap 14.06.03)

GitHub #178 — milestone 22, open, P0, responsable: PARTAGÉ, docs, recherche. [Source](https://github.com/LylianMichel/DiskForge/issues/178).

**Sprint / milestone :** Sprint 21 — V3.0 — SyncForge : validation et livraison
**Module :** SyncForge intégré à DiskForge Ultimate
**Type / priorité :** docs / recherche · P0
**Responsable principal :** PARTAGÉ
**Dépend de :** P14-036 (#177) ; porte transversale DFU-022 (#175)

**Préparation autonome, non intégrée. État de validation réelle : NOT_RUN / PENDING.**

Décision proposée (24/12/2026, approbation DEV en attente) : LAN uniquement en V3.0, pas d'accès distant. NAT traduit/associe les adresses et ports ; caractéristiques et filtrages peuvent empêcher les connexions entrantes (RFC4787, UDP). ICE organise découverte et sélection des chemins de connectivité pour flux UDP, sans résoudre la signalisation ; STUN/TURN introduisent des services et une surface supplémentaire. TLS 1.3 fournit le mécanisme de sécurité du canal, mais le protocole applicatif doit déterminer comment valider l'identité, et l'autorisation du dossier reste indépendante. Sources primaires : https://www.rfc-editor.org/rfc/rfc4787.html ; https://www.rfc-editor.org/rfc/rfc8445.html ; https://www.rfc-editor.org/rfc/rfc8446.html. Comparaison : LAN sans relais = coût minimal et limitation connue ; VPN administré = routage et identité à vérifier, pas une permission de partage ; ICE/STUN/TURN = opérations/relay, signalisation et modèle de menace supplémentaires, hors MVP. Aucune configuration, sondage, relais ou redirection de port. Repli : désactiver réseau inaccessible, documenter erreur, utiliser démo locale dry-run. Pas de fallback non chiffré.

Réutiliser les références P07 #35/#38/#40–44, contrats #141/#145, modèles S16–20 ; pas de seconde source d'autorité ni installateur. Relire le diff et retester sur la base S20 autorisée avant toute branche. Aucune opération réelle, ni PR, push, tag ou clôture.

## Note de décision complémentaire — 25/12/2026

Revue documentaire de l'état exact `94d0a241cde5971035226a46b5fecae050e38f06` (arbre `5b4ce370f1474965730ddeb10a03cc388a1937ae`). **Recommandation IA : hors MVP, accès distant désactivé ; décision et recette DEV PENDING.** Cette note complète la proposition du 24/12 sans transformer une préparation en preuve de réseau fonctionnel.

### 1. État constaté dans le dépôt

- [`moduleRegistry.ts`](../../../../src/stitch/moduleRegistry.ts) : `syncforge`, `sync_pairing`, `sync_remote_delete`, `backup_versions` restent `false`. La consultation et les opérations locales déjà intégrées ne rendent pas le transport distant disponible.
- [DFU-019 #157](../../DFU-019-protocole-avant-transport-PENDING.md) et [DFU-020 #163](../../DFU-020-transport-commun-PENDING.md) distinguent protocole/appairage/grants/blocs fictifs de l'autorisation réelle. Leur preuve historique de 35 tests de contrat ne comporte aucun socket/TLS ni LAN ; elle n'est pas rejouée ni requalifiée par cette note.
- [#177](../P14-036-177/README.md) demande deux appareils LAN autorisés ; son état reste NOT_RUN, et [#175](../DFU-022-175/README.md) reste PENDING. Il ne faut pas franchir ces portes pour accélérer une validation distante. [#179](../P14-038-179/README.md) exclut le service autonome tant qu'il n'est pas validé séparément.
- HomeCloud est une intégration distincte : son [serveur HTTPS loopback](../../../homecloud/P29-038-https-loopback-PENDING.md) n'écoute que sur `127.0.0.1`. La preuve locale de ce service, même TLS, ne constitue ni une paire SyncForge, ni un trajet cloud–PC, ni une autorisation d'élargir l'écoute. L'option native HomeCloud est désactivée par défaut dans [`src-tauri/Cargo.toml`](../../../../src-tauri/Cargo.toml).

### 2. Périmètre et raisons techniques

Une translation NAT associe adresses et ports et peut filtrer les paquets entrants ou expirer une association inactive. Le RFC 4787 porte spécifiquement sur UDP : il ne garantit pas la disponibilité d'un flux TCP/TLS ni l'identité de son interlocuteur. Un CGNAT du fournisseur peut partager une adresse IPv4 entre abonnés ; le préfixe partagé défini par le RFC 6598 n'est pas une adresse publique routable. Une redirection sur la box ne suffit donc pas à garantir la joignabilité. En IPv6, l'absence de NAT n'est ni une permission ni une garantie de disponibilité ; un pare-feu, un réseau invité ou une isolation client peuvent également interdire le chemin. Ce sont des conditions possibles, **pas un diagnostic du réseau de l'utilisateur** : aucun sondage de sa box, de son PC, d'une IP ou d'un port n'a été réalisé.

| Option | Bénéfice | Contraintes et risques | Décision proposée |
|---|---|---|---|
| Fonctions locales et dry-run synthétique | Pas de service externe, pas de trajet à ouvrir ; contrat vérifiable hors ligne | Ne prouve pas une connexion LAN ou distante | **Repli par défaut actuel** |
| Deux machines sur LAN de test approuvé | Chemin simple, pas de relais externe nécessaire si le réseau l'autorise | Isolation Wi-Fi/pare-feu, pair non autorisé, adresse changeante ; nécessite consentement et #177 réel | Cible V3.0 **uniquement après les gates**, pas aujourd'hui |
| Redirection publique manuelle, UPnP, NAT-PMP, PCP ou ouverture automatique | Peut permettre un trafic entrant sur certains réseaux | Publication du service, CGNAT, pare-feu, découverte/abus du point d'entrée ; augmente les risques et ne résout pas la confiance applicative | **Refusé dans le MVP**, pas d'ouverture/configuration automatique ou manuelle pour ce ticket |
| Relais privé déjà contrôlé (tunnel TCP authentifié, par exemple OpenSSH) | Deux extrémités peuvent joindre un relais connu sans publier le service applicatif | Relais joignable et administré par l'utilisateur, clés d'hôte vérifiées, restriction du compte et de la liaison à la seule extrémité autorisée ; disponibilité et métadonnées du relais | Option ultérieure préférée **seulement si un trajet privé autorisé existe déjà** ; pas de serveur public, tunnel général, SOCKS, nouvel accès ou contournement de restrictions |
| VPN privé administré (WireGuard) | Liaison chiffrée réseau à pairs connus | Gestion des clés, route/points d'accès approuvés et atteignables ; keepalive maintient une translation existante mais ne crée pas une joignabilité universelle ; droits du VPN trop larges à éviter | À évaluer hors MVP uniquement sur infrastructure déjà choisie et explicitement autorisée |
| Réseau privé administré avec coordination/relais (Tailscale) | Peut relayer du trafic WireGuard chiffré si le chemin direct échoue | Client/compte/coordination externe, politique d'accès restrictive obligatoire, métadonnées et dépendance au fournisseur ; débit/latence variables ; installation et autorisations non présumées | Candidat de comparaison, **pas sélectionné ni installé** |
| ICE/STUN/TURN pour transport pair à pair | Détection de candidats et relais en cas de connectivité directe impossible | RFC 8445 cible UDP, signalisation séparée, exploitation de relais, authentification/quota/coût et protections contre abus ; ne s'ajoute pas magiquement au protocole actuel | Différer : nouveau chantier d'architecture après les gates, non nécessaire au MVP |

Le chiffrement d'un tunnel ou d'un VPN n'accorde aucun droit SyncForge. Les règles d'identité du pair, de portée du partage, de consentement et de publication du moteur commun restent obligatoires ; l'application ne doit jamais déduire une permission de l'IP, du nom DNS, d'une connexion au LAN ou à un VPN. TLS 1.3 protège le canal si les identités sont authentifiées correctement ; aucun fallback TLS désactivé, HTTP clair ou acceptation de certificat invalide. Les liens source primaires ci-dessous justifient les mécanismes, pas leur faisabilité sur une machine réelle.

### 3. Menaces et conditions non négociables avant un choix distant

| Menace | Contrôle obligatoire en cas de futur GO |
|---|---|
| Mauvais appareil ou relais usurpé | Empreinte/identité confirmée par canal indépendant, authentification des extrémités, restriction du relais/route, refus si identité ou certificat divergent. |
| Grant obsolète, élargi ou réutilisé | Vérifier à chaque reprise et publication pair/partage/racine, génération, direction, consentement distinct, expiration et révocation ; anti-replay et version du protocole #141/#145/#157. |
| Chemin wire hostile, course ou lien hors racine | Aucun chemin réseau directement ouvert par l'OS ; handle local sélectionné et identité révalidée, limites et refus des liens/alias au moteur commun. |
| Corruption/rejeu/perte d'accusé de réception | Vérifier taille, blocs, SHA indépendant et quota ; publication exclusive sans remplacement ; journal/JobRef natif partagé, interruption ou résultat incertain = inspection manuelle, pas de replay aveugle. |
| Relais/VPN compromis ou panne | TLS applicatif de bout en bout, aucune clé/contenu personnel côté relais, accès minimal et révocable, bornes de session ; pas de fallback vers un point public. Ne pas promettre l'absence de métadonnées. |
| Exfiltration, abus de bande passante ou stockage | Consentement pair par pair et dossier par dossier ; fixtures seules pour recette ; plafonds, délais, limiter essais et journal minimisé, aucun secret/IP réelle/chemin privé dans Git. |

Le trajet doit être fourni/choisi par le développeur et l'utilisateur sur une infrastructure dont il maîtrise les permissions. Distinguer accord au test de l'autorisation d'installer/configurer/louer un service ou joindre une machine. Aucun changement de pare-feu, route, NAT, port entrant, compte, installer VPN/service ou permission de réseau n'est autorisé par cette note. Le cloud et le PC sont deux environnements d'exécution indépendants : leur disponibilité ne prouve aucune joignabilité entre eux. Si aucun chemin privé approuvé et vérifié n'existe, **rester local** (observation, sauvegarde/copie explicite locale selon capacités, dry-run synthétique) et afficher « Réseau distant indisponible / non configuré » ; ne pas annoncer un partage réussi, réessayer automatiquement ni élargir les permissions.

### 4. Recette et fixtures de décision (préparées, non exécutées)

Réutiliser les contrats déjà présents #141/#145, le runner `syncforge_protocol_preparation` (#157/#163) et les services P07-035/#35, P07-038/#38, P07-040 à P07-044 (#40–44). Pas de protocole/moteur, scheduler, journal ni dépôt parallèle. Les scénarios ci-dessous sont des cas de décision/recette ; ils ne sont **pas** des résultats mesurés. Les tests réseau réels restent `NOT_RUN`.

| Cas de fixture / recette | Résultat requis, à vérifier ultérieurement |
|---|---|
| Aucun trajet autorisé, échec de connexion, NAT restrictif | Local seulement, aucun essai de redirection/contournement, aucun transfert déclaré. |
| Pair différent ou empreinte/CA non confirmée (contrat #176) | Refus avant lecture/écriture, pas de repli TLS non vérifié. |
| Même paire mais grant expiré/révoqué, racine/génération différente | Refus avant transfert/reprise et nouveau consentement explicite. |
| Relais privé autorisé mais panne, délai, débit insuffisant | Stop/état incertain selon preuves ; préserver source et historique, aucun remplacement ni réessai large. |
| Deux appareils LAN autorisés #177, fichiers synthétiques, sentinelle hors partage | Vérifier identités/versions, digest indépendant du contenu des deux côtés, aucun accès à la sentinelle, source intacte, aucun doublon après interruption/reprise ; trace minimisée. |
| Futur trajet distant autorisé distinct de LAN | Même recette à deux appareils, documenter architecture et limites réelles, révocation/échec de TLS et arrêt ; ne pas extrapoler une preuve loopback ou LAN. |

### 5. Sources primaires consultées le 25/12/2026

- IETF/RFC Editor : [RFC 4787, exigences NAT UDP, sections 4–5](https://www.rfc-editor.org/rfc/rfc4787.html) ; [RFC 6598, préfixe partagé CGN](https://www.rfc-editor.org/rfc/rfc6598.html) ; [RFC 6888, fonctionnement CGN](https://www.rfc-editor.org/info/rfc6888/).
- IETF/RFC Editor : [RFC 8445, ICE/UDP](https://www.rfc-editor.org/rfc/rfc8445.html) ; [RFC 8446, TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html).
- OpenSSH : [manuel ssh(1), redirection de flux TCP et restrictions d'écoute](https://man.openbsd.org/ssh.1) ; [sshd_config(5), GatewayPorts et restrictions d'accès](https://man.openbsd.org/sshd_config). Ce sont des mécanismes conditionnels, pas une procédure d'ouverture de port.
- Projet WireGuard : [documentation officielle, persistance des associations NAT](https://www.wireguard.com/quickstart/).
- Tailscale : [types de connexion directe/relayée](https://tailscale.com/docs/reference/connection-types), [chiffrement](https://tailscale.com/docs/concepts/tailscale-encryption) et [contrôle d'accès](https://tailscale.com/docs/features/access-control/acls). Ne pas supposer que la politique initiale est restrictive ; il faut une règle explicitement limitée et approuvée. Aucun compte, abonnement ou client n'est créé par cette comparaison.

### 6. État des critères #178

- Comparaison, sources, risques, limites, solution de repli et note datée : **DOC_PREPARED**, vérification de sources officielles publiée (documentation consultée, pas de test d'un service).
- Conditions matérielles et réseau réelles, vérification des sources par DEV, décision de l'option et confirmation des limites sur l'installation : **PENDING DEV** ; #177 et #175 restent séparés et ouverts. Aucun trajet privé cloud–PC n'a été établi ou prouvé.
- Recette/adaptation et preuve de fonctionnement distant : **NOT_RUN**, hors MVP. Aucune activation, aucun tag/GO, aucun test réseau, modification de configuration ou clôture de ticket ne découle de cet ajout documentaire.
