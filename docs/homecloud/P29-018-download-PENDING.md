# P29-018 (#331) — lecture locale autorisée et nom sûr

Façade directe `download(bearer, fileId, writer)` : résolution session
actuelle, SQL paramétré sur propriétaire et ID fichier, jointure version/blob
avec réservation committed exacte (pas de version ambiguë, blob orphelin,
fichier absent ou étranger). Nom DisplayName revalidé, jamais un chemin.
Ouvre le nom interne .blob par capacité directory, nofollow/nonblock,
vérifie fichier ordinaire, nlink=1, inode/volume, mode et taille ; lit
une preuve SHA-256 indépendante bornée avant d'émettre des octets.
Revalidation de la métadonnée et du bearer avant écriture vers writer
explicite. Pas de destination chemin, pas de requête HTTP, aucun port.

La preuve de contenu est un buffer borné 16 Mio pour éviter de livrer du
contenu corrompu avant vérification ; remise au writer en tranches 64 Kio.
Flux réseau, reprise téléchargement et limites mémoire globales restent
à concevoir ; une erreur writer ne permet pas de reprendre un fichier,
le destinataire devra gérer un fichier temporaire vérifié. Révocation
pendant un transfert réseau futur implique une nouvelle frontière,
pas de promesse de retrait de bytes déjà livrés.

Tests locaux réels : propriétaire reçoit exactement le contenu et le nom
sûr ; autre compte/ID absent/logout refusés sans écrire au writer ;
hardlink et blob modifié même taille refusés avant toute sortie.
#107/#159/#194 historiques. Linux seulement ; PostgreSQL, TLS LAN,
permissions Windows/reparse et service réel PENDING.

## Tranche locale de publication contrôlée (#331, dépend de #328)

Préparation Rust `transfer::remote_restore` dans le moteur natif existant,
non enregistrée dans le desktop/IPC. Aucun réseau ajouté, aucun accès disque
depuis le WebView, aucune donnée utilisateur lue ou écrite par les tests.
Le module ne reçoit pas de jeton, d'URL, chemin distant, ni permission
de connexion. Le futur hôte devra conserver une sélection et confirmation
natives explicites distinctes et contrôler le scope/session courant.

`CheckedRemoteDownload` emprunte le buffer borné (≤16 Mio) du client.
La taille, le SHA-256 annoncé et **un attendu source indépendant** doivent
concorder avec le SHA-256 réellement calculé. Le hash de la même réponse TLS
ne constitue pas à lui seul un attendu indépendant, ni une preuve de
version ou un jeton ; aucune écriture sans cette preuve. La mémoire reste
à son propriétaire Rust (le buffer client est zeroizing), sans prétendre
effacer toutes copies mémoire OS/bibliothèque.

La préparation Windows, non montée, utilise les primitives NTFS natives
existantes : répertoire choisi via futur sélecteur natif uniquement, distinct
et vide, nom local sûr (`DisplayName` puis règles du moteur), chemin Unicode
affichable, capacité et identité revalidées. Avant confirmation, aucune
écriture ni création de fichier. Après vérification locale de l'autorisation
et de l'annulation, créer exclusivement un partiel interne déterministe ;
lire/écrire des blocs bornés, `sync_all`, relire taille et SHA-256 exacts
par le handle. Revalider présence du seul partiel, identité du répertoire
et du handle, annulation et autorisation avant publication **par le handle**
sans remplace, via la primitive Windows existante. Pas de fallback vers un
rename de chemin qui écraserait. Pas d'overwrite, suppression, retry, reprise,
migration, rollback inventé, ni modification du fichier distant. Erreur, race
ou annulation après création : résultat non confirmé, partiel potentiellement
conservé pour vérification manuelle ; aucune économie d'espace inventée.
La vacuité est un instantané, pas un verrou transactionnel sur tout le
répertoire ; la publication elle-même reste no-replace avec handle exact.
Le contrôle local d'autorité n'est pas une révocation distribuée atomique.

Fixtures synthétiques Linux : taille et SHA incohérents/limite, refus
avant effet (confirmation/annulation/espace/collision), partiel réellement
écrit et vérifié, révocation après préflight, sentinelle créée tardivement
préservée. La publication Linux de test utilise uniquement un hard-link
no-replace dans la fixture privée pour vérifier les octets et le refus
de collision. Elle n'est ni une implémentation de production Linux ni une
preuve du rename NTFS. Le test Windows dédié appelle le plan de publication
natif sur nouveau dossier temporaire synthétique ; exécution CI Windows
à confirmer. Aucun contrôle de la précédente route GET n'est supprimé.

Encore PENDING : contrat révision/attendu indépendant pour téléchargement
générique d'un objet modifiable, autorité d'interface réelle #326/#194,
journal d'effets/annulation, exécution Windows ARM64/x64 et transfert
privé cloud↔PC après décision de connexion #193/#351.

Preuves locales du candidat : Linux x86_64 Rust/Cargo verrouillé et hors
ligne, 5/5 nouveaux tests ciblés, 149/149 tests unitaires natifs (aucun
ignoré/échec), formatage et diff vérifiés. Le check ARM64 MSVC complet
a été tenté mais s'arrête dans `libsqlite3-sys` faute du linker/archiveur
MSVC `lib.exe` dans le cloud. Ce n'est pas une validation Windows ; la CI
native et la recette physique restent requises. Le code de publication
Windows n'a pas été exécuté ici. Le contenu principal est restauré seul ;
aucune promesse de préserver ACL ou métadonnées étendues.

## Complément : journal de l'effet local (candidat non activé)

La préparation native est reliée à un journal HomeCloud distinct et
interne (`homecloud-restore-journal.sqlite3`) dont le constructeur est
**exclusivement compilé en test**, sur un nouveau fichier synthétique dans
un préfixe privé. Le constructeur de capacité app-owned réelle reste
absent : la preuve de chemin/handle VFS du futur hôte n'est pas suffisante.
Il réutilise le format SQLite, les IDs, les limites et la durabilité du
journal de transfert existant, sans modifier son schéma ni mêler les
opérations de copie/SyncForge. Création exclusive, refus d'un fichier
préexistant, alias/hardlink, lien/reparse, ancêtre non ordinaire ou sidecar.
Jamais d'ouverture mutable d'un DB existant, ni migration v1. Le fichier
de fixture demeure tenu ouvert (Windows : partage sans suppression).
La réinspection de la fixture après fermeture est exclusivement read-only,
sans WAL/SHM (entête journal classique exigé), sans initialisation ou
migration, avec contrôle du schéma v2 et des marqueurs redacted. Aucune
promesse de résistance aux courses d'un autre processus même UID sur
Linux, ni d'accès en écriture à un journal app-owned de production. Les lignes ont uniquement des marqueurs de
rôle fixes, tailles, état, ID et temps ; aucun compte, token, identifiant
distant, chemin, nom distant, digest ou message système n'est persisté.
L'empreinte reste dans la preuve de vérification Rust, pas dans le journal.
Une ligne publiée sans digest n'est jamais candidate à la restauration
générique. Pas de route ni projection de ce journal vers le desktop.

Chaque tentative crée son ID neuf et consomme sa préparation ; il n'existe
aucune reprise ou autorisation à partir d'une ligne. Elle persiste l'intention
`copying` avant la création du partiel, puis `verified` seulement après
relecture SHA/longueur exacte. Si l'écriture du journal échoue avant
publication, ne pas publier. Le renommage natif demeure no-replace avec
revalidation du handle et de l'autorité ; `published` et le reçu ne sont
rendus qu'après le succès de la primitive **et** de l'écriture finale.
Les transitions conditionnelles exigent état, ID, octets et marqueurs
attendus. Les refus avant création terminent sans partiel ni octets ;
après création ou publication incertaine, conserver l'intention et
l'état non terminal pour revue : aucun rollback, aucune suppression,
aucun retry automatique, aucune preuve d'autorité distribuée.

Tests ajoutés : fichier synthétique réel et journal SQLite réinspecté
en lecture seule (publié/refusé/collision tardive préservée), contrôle de
l'état verified avant effet, IDs distincts et absence de données sensibles ;
refus de DB ordinaire ou v1 préexistante, hardlink/symlink et parent alias,
octets/ancienne version inchangés ; erreur
SQLite injectée **uniquement en test** avant publication (aucun nom final),
et au moment de la publication du record (fichier réellement publié mais
aucun reçu de succès).
Le test Windows ARM64 existant est enrichi du journal durable et garde
son vrai renommage NTFS et son refus de collision. Côté Linux, le lien
sans remplacement et la suppression du seul partiel de la fixture sont
strictement compilés en test ; ce n'est pas un publisher de production.

La compilation et ces nouvelles fixtures doivent être vérifiées sur la CI
du candidat exact ; les anciennes preuves CI #493/#513/#518 démontrent
déjà le téléchargement autorisé, l'intégrité et la publication native,
pas ce complément journalisé. L'hôte réellement autorisé, la preuve
indépendante de révision générique, la recette Windows physique, la
connexion privée et le lifecycle complet restent PENDING. Aucun IPC,
activation, changement sur le PC ou autorisation de diffusion.

## Candidat : preuve indépendante de la révision (transport loopback uniquement)

Un appel authentifié distinct GET `/v1/files/{id}/proof` observe la
métadonnée committed exacte (compte, fichier, nom sûr, révision, longueur,
SHA-256 attendu) ; ne rend aucun contenu ni chemin, grant ou réservation.
Le GET conditionnel `/v1/files/{id}/revision/{revision}` revalide le bearer,
la révision et les métadonnées exactes, le blob et son intégrité avant
émission. Une révision obsolète (même taille et même nom), étrangère,
malformée ou révoquée est refusée. L'ancien GET autorisé reste uniquement
compatible avec ses consommateurs localement existants, sans nouvelle
autorité. Les deux routes candidates restent sous le même accès TLS
loopback explicite, admission, délai et no-store ; pas de LAN ni public.

Le client vérifie la première réponse séparément par rapport à la sélection
courante (id, label, taille), émet ensuite uniquement la requête conditionnelle
et exige que le hash recalculé et celui du payload concordent avec le SHA
de cette observation distincte. Aucune retentative automatique en cas
de divergence. Le reçu expose la preuve observée au futur hôte natif Rust,
pas au renderer ; elle ne vaut ni permission locale ni signature indépendante
d'un serveur compromis. Elle est indépendante du **payload**, pas du
serveur authentifié. Cette tranche ne sélectionne aucun runtime, n'écrit
aucun fichier utilisateur, ne branche aucun IPC.

Le constructeur de journal app-owned de production reste absent : ouvrir
SQLite par un chemin de fixture ne constitue pas une attestation VFS/handle
pour une capacité native de production. Pas de levée de verrou ni de
prétention de clôture #331 ; la recette cible et le branchement du futur
hôte demeurent séparés. Les tests de ce candidat doivent être exécutés
sur le commit candidat exact avant fusion.
