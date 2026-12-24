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
