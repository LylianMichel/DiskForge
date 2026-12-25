# P29-015 (#328) — staging local borné, sans publication

Réutilisation des primitives cap-std/cap-fs-ext de P07 (#25/#26/#28),
capacité de répertoire ouverte explicitement par un appelant de confiance
(pas de chemin ambiant accepté par BlobStore), même crate HomeCloud dormant.
Linux initial : répertoire dédié, propriétaire utilisateur effectif,
mode 0700 ; objets de staging exclusifs create_new/nofollow mode 0600,
noms internes générés par CSPRNG 128 bits, un seul composant hexadécimal.
Pas de nom client utilisé comme chemin, revalidation handle/nom/inode,
volume et nlink=1. Flux buffer 64 Kio, déclaration au plus 16 Mio et
octet supplémentaire refusé. Pas de publication, accès au système privé,
serveur réseau ni permission IPC. Test réel uniquement sur dossiers
temporaires artificiels.

Limite : environnement de stockage privé exclusif au service, le même
UID/administrateur ou une autre autorité de stockage locale reste une
menace à traiter avant production. Pas de fallback non sûr Windows :
l'implémentation est Linux-only tant que l'ouverture de handle, ACL,
reparse/nlink et publication exacte sans écrasement ne sont pas prouvées.
Pas de suppression automatique des parties abandonnées : suite quota/
preuve/rollback #329–332. #160/#161/#194 historiques restent traçables.

## Tranche client HTTPS loopback (ticket #328, préparation locale)

Le client natif opt-in existant peut maintenant préparer un **nouvel** upload
borné à 1 Mio, uniquement par un appel Rust volontaire. L'adaptateur explorateur
et le desktop restent en lecture seule et non montés. Pas d'IPC, UI, accès à un
chemin, écoute, configuration réseau, changement de TLS, ni autorisation de
source implicite. L'appelant natif futur doit sélectionner et confirmer le
fichier et le dossier, lire le buffer borné et calculer la preuve indépendante
sur le handle validé avant de construire `PreparedUpload` (non sérialisable,
consommé une fois). Le type vérifie SHA-256 et taille, sans ouvrir de fichier.
Un identifiant de dossier seul ne suffit pas : racine observée ET dernière
liste réussie de ce dossier requises ; collision de nom observée refusée
sans requête. Toute nouvelle lecture ou mutation invalide l'observation.

`upload_new` réemploie exclusivement `POST /v1/upload` avec headers typés
Content-Type, Content-Length, folder/label/SHA-256 (aucune URL, route, header
ou nom de chemin arbitraire). L'autorité appartient toujours au serveur :
ACL, quota, nom et hash contrôlés de nouveau. TLS1.3, CA explicite, SAN IP
127.0.0.1, aucune redirection, proxy, DNS, HTTP clair ou secret journalisé
restent inchangés. Aucun client réel, partage ni accès distant activé.

Le reçu 201 est strict (ID neuf dans la dernière observation et taille exacte).
Son champ source_digest est la preuve LOCALE déjà contrôlée, pas un digest
attesté par le reçu distant. Le scénario de laboratoire refait une nouvelle
observation et GET, compare les octets et le SHA à l'original, puis vérifie
la réouverture durable. Ce n'est pas une preuve de versionnement, d'intégrité
indépendante générale, de chiffrement au repos ou de connexion PC↔cloud.

Toute tentative réseau ayant échoué exige une nouvelle session explicite ;
perte de réponse, erreur protocole, 201 malformé/trop grand ou conflit
d'intégrité sont **résultat non confirmé**, jamais rollback prouvé. Le client
déplace le bearer hors de son état avant l'await : annulation du futur
supprime l'autorité locale. Aucun retry, aucune reprise par ID ou offset,
aucune retransmission, suppression, remplacement ou remboursement de quota
présumés. La réponse serveur explicite 413 signifie refus de la tentative,
sans présumer l'absence de toute étape intermédiaire côté serveur. Voir #332
pour la reprise et #331/#195 pour la publication locale et restauration.

Tests nouveaux : payload incorrect/trop grand, reçus malformés ou identité
répétée, annulation d'une requête en attente, TLS loopback synthétique avec
deux comptes (dossier étranger et non observé refusés, collision locale,
quota, hash source/retour, reconnexion explicite, arrêt/état incertain,
reopen durable). Aucun réseau autre que sockets localhost éphémères pendant
les tests. La recette Windows ARM64/x64 et véritable trajet privé traversant
deux machines, #193/#351, restent PENDING ; pas de GO ni clôture.


## Tranche serveur HTTPS locale — transport de flux borné (#328)

Le serveur Linux opt-in n'agrège plus les octets du POST `/v1/upload`
avec l'extracteur `Bytes`. Après validation des en-têtes (pas de chunked,
Content-Length exact, maximum 1 Mio inchangé), du bearer vivant et du dossier
propriétaire (préflight de quota en lecture seule, sans réservation), il lit
les frames du corps en appliquant une file de capacité
1 et des morceaux de 64 Kio au plus. Le worker natif unique conserve son
permis durant la réception. Il écrit un inode anonyme `O_TMPFILE|O_EXCL`
0600, `nlink=0`, sur le même volume que le répertoire-capacité BlobStore
privé 0700, sans nom ambiant ni fallback. En cas de système de fichiers
sans O_TMPFILE ou de préflight refusé, la requête échoue avant écriture.
Le descripteur est le seul propriétaire (`CLOEXEC`), non publiable par nom
et automatiquement fermé en fin d'opération. Comme dans le store existant,
ce modèle suppose le compte OS dédié et exclut une autorité locale hostile
avec le même UID/root.

La transmission d'un marqueur de fin exige le succès réel du corps et la
taille déclarée exacte. Une fermeture anticipée, un délai, une erreur de
frame, une taille dépassée ou un SHA incorrect ne suffit jamais à effectuer
la réservation ou créer une partie nommée. La réception complète et le SHA
indépendamment contrôlé autorisent seulement la seconde passe : relecture
par handle de la preuve anonyme à travers `StorageService::upload` (buffer
64 Kio, nouvelle validation du bearer vivant, quota, propriétaire et SHA
avant publication par ID généré côté serveur). Ne pas confondre une réponse
perdue après cette passe avec un rollback; aucun retry automatique. Aucune
nouvelle API, route, permission, flag desktop ou serveur LAN. Le client
Windows existant et ses limites ne changent pas. Le pic sur le stockage
local est borné par une vérification anonyme de 1 Mio et la partie finale
en construction de 1 Mio; la réception ne contourne pas le quota final et
n'alloue jamais un nom persistant de vérification. Pas de prise en charge
haute capacité, de streaming natif depuis le client desktop, de reprise
inter-PC ou de recette physique : ces validations restent distinctes.

La recette TLS synthétique couvre réception fragmentée (>3 buffers),
refus de dossier étranger, quota indisponible et taille annoncée dépassant le plafond avant
lecture du corps, arrêt au milieu, preuve SHA invalide, absence de parties
nommées lors de la réception, quota exact encore disponible pour un upload
valide, publication par ID et SHA identique après réouverture durable.


## Tranche client HTTPS locale — lecteur borné, sans nouvelle autorité

`PreparedUpload::from_reader` consomme un lecteur asynchrone détenu par
l'appelant Rust de confiance, avec taille et SHA-256 obtenus indépendamment.
L'appelant futur doit déjà disposer du handle autorisé et revalidé, positionné
au début. Aucun chemin, sélection renderer, sérialisation des données ou
nouvelle commande IPC. L'ancien constructeur de bytes reste compatible.

Le corps Hyper lit uniquement à la demande du transport, en fragments de
64 Kio maximum (pas de buffer intégral ajouté, pas de producteur détaché).
Pour éviter un commit avant détection d'un flux excessif ou incorrect, le
**dernier fragment** n'est livré qu'après EOF exact (lecture d'un octet de
plus) et comparaison au digest indépendant. Un flux vide est contrôlé avant
connexion car un corps HTTP de longueur zéro peut ne pas être pollé. Une
réponse 201 exige aussi la preuve locale de lecture complète. Les erreurs
source sont génériques, sans journaliser contenu ou chemin. Le timeout
existant et le garde de connexion abortent le transport ; le bearer est
consommé avant l'attente. Après échec, aucun rejeu, même si le serveur n'a
pas publié. Une coupure après envoi complet n'est pas preuve de rollback.

La preuve ciblée de laboratoire vérifie un flux multi-fragments sur TLS réel,
lectures courtes, EOF prématuré, octet supplémentaire, mauvais SHA, annulation
avant la dernière frame, dossier étranger, dépassement du plafond et quota,
puis lecture par ID et vérification de la réouverture durable. Ce n'est pas
un accès Windows natif aux fichiers privés ni un transfert entre appareils.
Serveur Linux loopback et client existants restent optionnels, cap 1 Mio
inchangé. Les limites de sélection de source native, validation Windows,
réseaux privés et mise en production restent distinctes et PENDING.
