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
