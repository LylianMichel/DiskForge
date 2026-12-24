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
