# P11-022 (#110) — File native de copies ordinaires (tranche backend, PENDING)

## Périmètre

Le modèle de projection et la pause de la copie active restent documentés à
part. Cette tranche ajoute `transfer::queue::NativeCopyQueue` dans le même
crate que le moteur existant, pour **un propriétaire natif unique** et le
même `NativeTransferState`. Ce n'est pas une deuxième autorité, un worker
supplémentaire, un nouveau journal, un protocole IPC ou une commande publique.

- 16 plans en attente maximum, 16 observations terminales en mémoire et au
  plus une copie active (le moteur partagé garde son verrou d'exclusion).
- Un plan opaque provient des pickers natifs indépendants et de
  `prepare_transfer`; jamais d'un chemin affiché, d'un index, d'un EntryRef
  FileForge, d'un historique ou d'un booléen renderer. Copies distinctes
  SyncForge et sauvegardes à quota refusées dans cette file.
- Identifiants de file propres à la session, distincts des identifiants
  journal. Aucun fichier, chemin, nom ou identifiant de journal dans la
  projection de file. Les plans restent seulement en mémoire, avec leurs
  handles natifs. Le journal de transfert existant n'est utilisé qu'au
  démarrage d'une copie confirmée, selon son contrat inchangé.
- Expiration vérifiée avec une durée monotone de 120 s **depuis la
  préparation de la sélection**, avant exécution et après retour de la
  confirmation. Ce n'est pas un minuteur d'arrière-plan : la purge a lieu à
  l'interaction/polling (ou à la destruction du propriétaire).
- FIFO, sans exécution automatique à l'enfilage, au polling, au retour
  d'une erreur ou lorsque le worker redevient libre. Chaque dispatch exige
  le vrai dialogue de confirmation natif du propriétaire; l'API backend
  reçoit une callback de confiance, ce qui ne doit pas être exposé
  directement au renderer. Un refus, une panique de la callback, une
  expiration ou un démarrage refusé consomme ce plan, jamais de retry
  implicite. Un moteur occupé conserve la file sans lancer de dialogue.
- `SelectionPermit::start` est le seul démarrage : il revalide handles et
  identités source/destination, espace, taille et absence de collision,
  puis réutilise copie par blocs, SHA-256, journal et publication exclusive.
  Un dossier/source modifié ou une collision tardive ne produit pas de
  copie de remplacement; l'original n'est jamais supprimé.
- Annuler un plan en attente consomme et libère seulement ce plan, sans
  écriture ni journal; révocation de session libère tous les plans
  en attente. L'annulation active passe par le token et la barrière de
  publication existants. La demande n'est pas une preuve d'interruption,
  et une publication terminée n'est jamais annulée.
- Progression observée sur la liaison au job **actuel exact**; 100 %
  d'octets ne signifie pas publication, une observation historique,
  incohérente, remplacée ou régressive est « incertaine ». Pas de nouvelle
  source d'autorité issue de l'observation. Aucun redémarrage/reprendre
  historique ou restauration automatique.

## Rejeu et limites

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --lib transfer::queue::tests
# Sur runner Windows NTFS seulement :
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --lib windows_queue_dispatches_two_verified_copies_and_never_implicitly_starts_pending
```

Tests de la file : limites, FIFO, identité non réutilisée, annulation et
expiration (y compris une sélection trop ancienne), progrès monotone,
observation remplacée/historique/régressive, 100 % non publié, demande
d'annulation distincte d'un résultat terminal.

Linux x86_64 cloud, Rust 1.101.0, les fixtures sont synthétiques seulement.
Le 24/12/2026, la suite native verrouillée hors réseau a réussi **262/262
tests, 0 échec, 0 ignoré** (dont 4 nouveaux tests de file).
Le test Windows conditionnel prépare six petites sources temporaires,
atteste deux copies FIFO vérifiées avec original intact, bloque un worker
occupé, annule un plan en attente, refuse un dialogue, préserve une
collision tardive et révoque le dernier plan. Ce test n'a pas été exécuté
sur Windows à ce stade. Il utilise un callback de fixture, pas une preuve
d'intégration du dialogue réel.

**#110 reste PENDING** : aucun branchement IPC/Tauri/renderer, aucun
enfilage réel depuis FileForge, aucun test de file multi-tâches sur
l'application Windows et aucun nouveau droit de mutation ou de chemin.
Le propriétaire natif devra relier sa session/révocation au cycle de vie
de l'interface et utiliser la confirmation native réelle pour chaque
dispatch. Le branchement de l'annulation/polling à l'interface et les
tests physiques/CI demeurent à réaliser. Aucune clôture de ticket, aucun
GO de sprint ou release à partir de cette seule tranche.
