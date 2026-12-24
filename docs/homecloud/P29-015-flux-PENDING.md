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
