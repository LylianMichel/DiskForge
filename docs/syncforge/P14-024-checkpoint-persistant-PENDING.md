# #162 — candidat privé de reçu persistant et relecture depuis zéro

Ce complément est distinct de #576 (nouvelle tentative depuis zéro),
#578 (offset mTLS en mémoire), #581 (récepteur privé mémoire) et du
journal de publication #161. Aucune commande IPC, activation de transport,
nouvelle permission, API publique ou changement des dépendances.

Le composant dormant `transfer::sync_checkpoint` traite **un seul** reçu
d'observation historique par base de données dédiée. Il ne crée ni ne
rouvre une base à partir d'un chemin : le futur hôte devra lui fournir une
connexion SQLite dédiée, créée exclusivement et protégée, ou rouverte
de façon sûre. Le module refuse schéma imprévu, version inconnue, DB
excédant 64 pages de 4 Kio, intégrité SQLite invalide et journal non-DELETE ;
écriture transactionnelle IMMEDIATE, `synchronous=FULL`. Aucune migration
d'un journal de transfert existant. Aucun bearer, clé, chemin de dossier,
payload, état de hash sérialisé ou permission persistée.

Le partiel existant a un nom fixe, ouvert relativement à un handle de
dossier et sans suivre les liens ; pas de création, troncature,
suppression, remplacement, renommage ou reprise d'octets. Il faut une
source indépendante déjà ouverte, la taille et le SHA-256 complet
attendus, le plan (identité/version source, quota entier, identité des
pairs, scope propriétaire et epoch indépendant), ainsi que les
observations d'identité du dossier, source et partiel (id volume/objet,
date de création, lien physique unique pour les fichiers). La géométrie
refuse les blocs incomplets, les offsets nuls ou finaux, les tailles
incohérentes et tout quota au-delà de 127 × 64 Kio (8 323 072 octets).

Ordre de durabilité : avant l'insertion ou l'avancement strictement
monotone d'un reçu, synchroniser le fichier partiel déjà écrit par un
autre composant ; relire **depuis l'octet zéro** la source entière et
le préfixe exact, comparer chaque bloc, vérifier SHA source intégral,
SHA du préfixe, EOF/tailles, ancien préfixe et identités/observations
avant/après. La transaction SQLite ne peut être marquée réussie qu'après
cette vérification. La consommation historique est unique et persistante
dans cette DB ; invalider explicitement rend le reçu terminal. En cas de
données excédentaires après crash, troncature, corruption, ancien epoch,
rejeu, échec de SQLite ou annulation : **refus sans nettoyage du partiel**.
Le composant ne délivre qu'une longueur et empreinte historiques, pas une
capacité d'écriture ou un droit de reprendre.

## Recette réelle, environnement fictif uniquement

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --lib transfer::sync_checkpoint::tests
```

Scénarios : fichiers et base SQLite temporaires, progression durable puis
fermeture/réouverture, consommation et rejeu, véritable processus enfant
distinct sans handles hérités qui revalide et consomme le reçu, état
consommé persistant, corruption/troncature/extension du partiel et
modification de la source, identités remplacées et liens, changements de
plan/quota/pin/epoch, annulation et révocation, schéma/empreinte invalides,
échec transactionnel injecté (trigger TEMP seulement dans une connexion
de test ; interdit par le schéma persistant). Les données sources et
partielles sont conservées et aucune publication n'est effectuée.
Consulter le résultat du CI exact avant de déclarer les essais réussis.

## Frontières restant à intégrer

La réouverture d'une fixture et un processus enfant ne prouvent pas la
résistance à une perte d'alimentation du disque ou à un rollback
malveillant de toute la DB : un compteur durable indépendant, journal
protégé, association exacte des handles et racines, propriétés NTFS et
stabilité concurrente doivent être établis. Les observations de fichiers
ne sont pas des capacités ; un identifiant volume/objet peut être réutilisé.
Il faut empêcher la substitution du parent/volume et revalider la
publication, avec un propriétaire et un plan indépendamment confirmés,
un nouveau canal authentifié et un grant révocable réellement vivant
(aucun droit ne peut être reconstruit par l'epoch ou l'offset de la DB).
Le futur hôte doit fournir un plan source de confiance ; ce candidat
utilise une source locale indépendante de fixture pour le démontrer,
pas une preuve que les appareils distants l'attestent.

Le journal ne constitue aucune autorité de reprise. Aucun couplage
avec le transport ou le publisher natif n'est activé, ni automatisme de
retry, ni test LAN réel ou garantie d'absence de race interprocessus.
#162 reste **NO-GO** ; validation cible DEV, protocole de reprise réel
et #163 (frontière native d'autorité) restent distincts. Pas de clôture,
tag ou annonce de version.
