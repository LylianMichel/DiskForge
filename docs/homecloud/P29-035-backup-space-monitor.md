# P29-035 (#348) — observation locale pendant une sauvegarde/restauration

Ce changement réutilise la capacité déjà mesurée par `BlobStore::capacity` sur le descripteur du répertoire privé 0700, les bornes de taille et le staging existants. Il ne nécessite aucun accès au PC, scan de volume, réseau, privilège, ordonnanceur, route ou activation du service dormant.

Le rapport local `BackupMonitor` appartient à l'appelant de maintenance de confiance et est réinitialisé à chaque opération. Les méthodes existantes passent par le même chemin contrôlé ; les variantes internes `*_monitored` permettent de lire le résultat en succès ou en erreur. Le rapport fixe contient la phase, le nombre de mesures tentées et obtenues (plafond de 1 024), la dernière mesure et le minimum historique, les octets acceptés (borne inférieure en cas d'échec), les objets dont la publication a été vérifiée, le début éventuel d'une écriture et les erreurs typées. Aucune chaîne d'erreur OS, chemin, nom de fichier, contenu, identifiant ni secret ; pas de stockage ou d'envoi automatique du rapport.

Contrôles : estimation de capacité initiale, nouvelle mesure avant chaque stage exclusif, chaque lecture bornée (64 Kio au maximum) juste avant l'écriture correspondante et avant publication. Le calcul porte sur les octets restant à écrire et le nombre d'objets restant, en conservant la marge existante. Capacité inconnue/invalide, marge insuffisante ou dépassement du plafond de mesures : arrêt. La dernière mesure est absente si une tentative de mesure échoue, et ne doit jamais être interprétée comme capacité actuelle après l'opération. Une observation n'est ni une réservation de capacité ni une garantie contre une saturation concurrente ; les erreurs du moteur restent des erreurs. Le test d'empreinte/longueur, la publication atomique sans écrasement et la vérification d'identité restent inchangés.

Si l'écriture est partie, l'échec laisse les artefacts éventuellement incertains (part ou objet vérifié) dans la destination privée. Pas de suppression ni de retry automatique ; pas d'archive annoncée complète ou de service restauré retourné à la suite d'une opération interrompue. Le nombre d'objets publiés compte uniquement les publications vérifiées ayant renvoyé un succès ; un échec après le renommage mais avant la synchronisation finale peut laisser un objet supplémentaire incertain, de même qu'une écriture partielle peut dépasser le nombre d'octets acceptés. Les sources et archives restent intactes.

Scénarios automatisés : mesure réelle dans une racine synthétique, sauvegarde puis restauration vérifiées, interruption avant toute écriture (basse capacité, capacité inconnue/invalide, absence de confirmation, source altérée), saturation pendant l'écriture d'un objet ou mesure inconnue juste avant publication, interruption entre deux objets restaurés et refus de réutiliser la destination, limite du compteur. Le suivi du backup credential-free v5 est aussi vérifié par un test de service existant enrichi. Les défauts de capacité sont injectés exclusivement par une fixture compilée en test : pas de simulation présentée comme une observation réelle.

**Limites** : suivi synchrone dans la maintenance locale Linux seulement, visible au retour de l'appel ; ce rapport ne remplace ni un journal durable SyncForge, ni un suivi UI en direct, ni une surveillance continue, ni une restauration réelle sur une autre machine. Pas de test de saturation physique/USB/NTFS, ni d'activation publique HomeCloud. Ces validations restent distinctes et ne doivent pas être déclarées réalisées.

## Complément : observations persistantes explicites (candidat dormant)

Le journal direct de SyncForge côté desktop contient des chemins et des
états de copie/restauration de fichiers ; HomeCloud ne dépend pas de ce
crate natif. Interpréter une mesure d'espace ou une restauration logique
comme une copie autorisée dans ce journal serait inexact et dangereux.
Ce complément reprend son principe d'observations bornées, sans données
sensibles ni autorité, et **réutilise le stockage d'objets/manifestes**
HomeCloud déjà vérifié (`BlobStore` : stage exclusif, SHA/longueur,
publication NOREPLACE, sync fichier et répertoire). Il ne prétend pas
alimenter le journal SyncForge commun. Aucun changement de schéma SQLite.

Un appelant de maintenance de confiance doit fournir une **capacité
directory privée distincte** explicitement autorisée pour le journal,
jamais un chemin depuis le client. Le contrôle par identités de
descripteurs refuse racines identiques ou ancêtre/descendant et les
marches de métadonnées inconnues ou trop longues (64 maximum). Aucun
contenu de parent, stockage d'identité ou nouvelle capacité d'écriture.
La vérification ne prétend pas établir une garantie contre les courses
d'un autre processus sous le même UID, les montages concurrents ou une
topologie d'alias de production non attestée ; pas d'activation réelle.

Les variantes internes journalisées de capture/restauration (fixture et
projection sans credentials) utilisent **exactement le monitor existant
et l'opération existante**, puis publient une observation immuable
`DFHC-OBS1` dans le journal uniquement après l'effet réel ou le refus
d'une opération explicitement confirmée. L'absence de confirmation
refuse avant le monitor et ne crée ni donnée de sauvegarde ni observation.
L'enregistrement ne contient que l'ordinal, l'opération et phase typées,
les comptages et mesures, les erreurs typées (dont capacité/limite) et
l'indication d'écriture commencée. Aucune chaîne libre, compte, chemin,
nom, ID de contenu, empreinte de fichier sauvegardé ou secret.
128 enregistrements maximum, 1 Kio par observation, pas de purge automatique.

Les reçus **propres au journal** doivent être retenus indépendamment et
présentés explicitement pour le rouvrir ; intégrité, ordre et inventaire
sont revalidés avant toute opération et avant enregistrement. Fichier
inconnu, partiel, altération, reçu manquant/dupliqué ou plafond atteint :
refus. Pas de récupération automatique des reçus ni découverte de
dossiers, pas d'autorité de restauration dérivée de cet historique.

Le résultat de sauvegarde et le résultat de journalisation sont deux
valeurs séparées. Avant l'opération, journal plein ou indéterminé = refus.
Après une opération réellement terminée, une panne de journal ne
transforme pas un succès de sauvegarde en rollback fictif, ni un refus
de sauvegarde en succès : préserver la preuve opérationnelle, signaler
l'observation manquante, ne pas réessayer automatiquement. Un partiel
de journal peut subsister et le prochain inventaire doit le refuser.

Nouvelles fixtures ciblées : véritables capture/restauration et ACL,
observation de limite injectée dans le mécanisme de test existant avec
refus de destination réelle, réouverture et contrôle des rapports,
alias/nesting et altération refusés avant effet, plafonds/duplication
de reçus, et succès réel de sauvegarde avec journal devenu incohérent
pendant l'opération (aucune suppression ni répétition). La recette v5
existante conserve les tests d'ACL et de réinitialisation des secrets.

Preuve Linux cloud réellement observée sur Rust/Cargo 1.101.0 et
rustfmt 1.12.0 : formatage du crate et cargo check verrouillé/hors ligne
réussis ; tests ciblés 2/2, puis suite lib complète 67 réussis, 0 échec,
1 ignoré (enfant crash exécuté par son test parent), dont journal
capture/restauration v5, refus sans confirmation ni reçu, alias/nesting,
altération et succès malgré journal devenu indisponible. Aucune donnée
réelle ; le CI du candidat exact reste à exécuter. Le CI #508 prouve déjà
la surveillance réelle et ses erreurs, pas ce journal complémentaire.
La persistance et conservation des reçus par un hôte approuvé, la
mutualisation avec le journal SyncForge en production, le suivi continu,
l'UI de maintenance, la recette physique et le GO restent PENDING.
Aucun IPC, déploiement, accès au PC ou clôture automatique.

## Recette d'erreur d'écriture du noyau Linux

Un processus de test enfant isolé, sans injection de capacité, hérite d'une
limite POSIX `RLIMIT_FSIZE` d'un bloc et ignore `SIGXFSZ` pour permettre au
noyau de retourner `EFBIG`. Une écriture de calibration dans une fixture
distincte vérifie l'erreur système et la limite effective. Il n'y a pas de
remplissage de volume ni de changement de droits du système ou d'un fichier
utilisateur. La sauvegarde fixture est ensuite réellement interrompue par
le même mécanisme : observation de capacité suffisante, erreur de stockage
`Interrupted`, erreur métier `Unavailable`, phase `Streaming`, aucun objet
publié, seul partiel de taille bornée et vérifiée. Le journal distinct
contient le rapport vérifié et se rouvre avec les reçus indépendants ;
la tentative de réutiliser la destination est refusée et la source reste
lisible avec son contenu exact. Le test enfant est ignoré lors des appels
ordinaires et exécuté par son parent strictement sélectionné, qui vérifie
qu'un test a réellement passé.

Cette recette prouve une erreur réelle de syscall d'écriture, et non une
saturation physique (`ENOSPC`), panne du matériel, interruption électrique
ou validation Windows. Elle ne modifie aucun comportement de production et
ne valide ni la rétention durable des reçus par un hôte approuvé, ni le
journal SyncForge commun. Le ticket #348 et ses gates non démontrés restent
ouverts.

## Complément : diagnostics des lectures de vérification

Le moniteur conserve désormais la catégorie `BlobError` effectivement
renvoyée lors de la lecture de vérification d'une source de sauvegarde,
d'une archive à restaurer ou de la relecture d'un objet restauré. Avant,
ces lectures pouvaient retourner `BackupError::Integrity` sans catégorie
stockage, contrairement au staging et à la publication. Le résultat métier
reste identique et aucune lecture, publication, permission ou révocation
supplémentaire n'est autorisée. Une faute de validation interne du manifeste
ou un refus sans opération `BlobStore` ne crée pas de catégorie artificielle.
Les observations restent bornées et redacted dans le format `DFHC-OBS1`
existant ; aucune chaîne système, chemin, clé ou donnée de contenu ajoutée.
La capacité et les limites déjà vérifiées restent inchangées.

La recette de faute réelle altère uniquement une source de fixture et une
archive de fixture de même taille, puis isole ce dernier sous un autre nom
pour distinguer `Integrity` (empreinte altérée) et `Refused` (nom attendu absent).
Les vérifications refusent avant toute écriture dans leurs destinations et
les rapports typés se rouvrent
avec son reçu de journal indépendant. Cette précision ne conserve pas les
reçus chez un hôte approuvé et ne mutualise pas le journal SyncForge en
production. Ces éléments et le GO restent distincts et non validés.

Preuve cloud sur base `a98668f5bbd1ca6ef92bba518908f7069e24cfaa`, Rust
1.101.0 : test RED avant changement, 5 réussis et 2 échecs ciblés
(`storage_error = None` au lieu de `Some(Integrity)`). Après changement,
filtre `backup_monitor_` **7 réussis, zéro échec, zéro ignoré** (44,94 s),
y compris l'erreur EFBIG de #527, les deux cas RED et l'archive isolée.
La recette n'utilise aucune saturation physique, modification de droits,
réseau ou donnée utilisateur. Elle ne justifie pas une clôture #348 à elle
seule.
