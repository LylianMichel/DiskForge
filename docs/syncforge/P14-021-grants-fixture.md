# #159 P14-021 — dossier par appareil (simulation)
S18 P0 IA; dépend #158/#157. MockGrant vérifie paire active fictive, requester, local_side, share et dossier scoped, génération, révision, expiration, révocation, opération metadata/send/receive et sens A→B/B→A/bidirectionnel. DELETE toujours refusé. EligibleFixtureOnly signifie corrélation d'observations synthétiques, pas grant/permission OS; ni chemins, handles, grants réels ni tokens persistés. 3 tests purs ciblés. Futur adapter natif revalide root/identité/cert/grants à chaque effet après consentement distinct, sans utiliser ce résultat mock comme autorité. Pas de réseau/transport.


Préparation test-only : `crates/diskforge-native/tests/support/syncforge_transport_mock/` dans le même runner fixture S17/18. Contrats S15 réutilisés, limites S17 importées, aucune nouvelle permission, socket, transport ou crypto. Rejeu : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test syncforge_protocol_preparation`. Les résultats historiques du harness privé ne sont pas une preuve native Windows ni une validation de cette branche. PENDING.


## Candidat de corrélation cryptographique (non activé)

`crates/diskforge-homecloud/src/sync_device_grant.rs` ajoute une politique
volatile en mémoire, sans IPC, écoute, chemin, fichier, écriture, accès
distant ni modification des permissions. Le reçu opaque du moteur TLS
conserve uniquement son epoch, sa durée, le nonce public et les deux
empreintes publiques indépendamment confirmées ; aucun secret TLS, certificat
ou clé n'est conservé. Son Debug ne montre que la révision.

- Un reçu valide ne suffit pas. Une confirmation distincte du propriétaire
  doit choisir le pair exact, le partage, le dossier et leurs générations,
  les droits explicites et le délai. Ces droits sont bornés par le plafond
  direction/politique courante du partage, observé indépendamment ; un
  dépassement est refusé et tout changement du plafond invalide la
  corrélation. La confirmation est un contrat
  d'adaptateur candidat, **pas** un dialogue utilisateur ni une permission.
- Consommation par valeur du reçu et de la confirmation, durée effective
  limitée à la plus courte expiration, refus d'un pair, partage, dossier
  ou génération différents ; révocation et progression strictement
  monotone de l'epoch ; aucune suppression.
- Registre borné de nonces (256 pairages, 32 grants actifs, 256 requêtes
  distinctes par grant), sans éviction de l'historique pour contourner le
  rejeu. Une nouvelle session perd tous ses grants et exige un nouveau
  challenge ; aucun registre durable/rejeu inter-processus n'est revendiqué.
- `EligibleCandidateOnly` ne confère jamais de capacité ou d'autorité OS.
  Avant tout effet, l'adaptateur futur devra lier une connexion authentifiée
  actuelle, revalider indépendamment le dossier natif et ses handles,
  vérifier le consentement spécifique de l'opération, et recontrôler l'epoch
  et la révocation. Les valeurs d'un renderer ou du pair distant ne suffisent pas.

Les tests purs utilisent un reçu **fixture explicite**, disponible uniquement
sous `#[cfg(test)]`, pour tester la politique et les refus ; le vrai échange TLS et la composition
avec le grant sont testés dans `tests/sync_pairing_tls.rs` ci-dessous. Aucun transfert
ni dossier réel n'est testé dans ce module. Le mock de transport S17/18 reste
intact et aucun droit de système de fichiers n'est ajouté.

**PENDING :** contrôle d'intégration transport authentifié, adaptation UX/OS,
preuves sur deux machines et critères de #158/#157 avant toute clôture.


## Complément : révocation anticipée et composition avec un vrai reçu TLS

Le registre conserve maintenant un tombstone même si le propriétaire
révoque le nonce avant l'enregistrement de son futur grant. Un reçu
authentique arrivant plus tard ne peut donc plus ouvrir de grant.
Le plafond de 256 nonces/tombstones reste strict ; si une nouvelle
révocation à pleine capacité ne peut être mémorisée, la session est
scellée et tous ses grants sont invalidés. Aucun nonce n'est évincé,
aucun changement d'epoch ne réactive une session scellée. Le plafond
distinct de 32 grants actifs et la limite de requêtes sont testés.

Le test d'intégration Linux `p14_021_actual_tls_receipts_into_distinct_owner_grants`
réutilise les certificats temporaires et l'échange TLS 1.3 mutuel réel
sur duplex mémoire du moteur #158. Il transmet ses vrais `PairingReceipt`
au candidat #159 ; deux empreintes de pair différentes et deux dossiers
opaques indépendants vérifient les décisions distinctes, le refus
d'absence de consentement, de reçu inversé, d'accès croisé, de mauvais
sens et de génération modifiée. Rejeu du nonce après révocation,
révocation avant enregistrement d'un reçu TLS authentique, expiration de
l'approbation propriétaire et epoch périmé sont aussi exercés.
Les confirmations propriétaire et les dossiers sont explicitement
des fixtures : aucun accès ni chemin natif et aucune interaction
utilisateur ne sont revendiqués. Le test ne crée aucun réseau LAN,
socket de transport opérationnel, IPC ni service. La preuve réelle
d'appairage TCP loopback #158 reste distincte et les gates #157/#158
restent à valider avant clôture de #159.
