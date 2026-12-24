# P29-017 (#330) — vérification SHA-256 et publication locale

SHA-256 du flux et relecture indépendante de la partie via le handle
exclusif ; taille exacte, hash attendu, inode, liens et volume revalidés.
Hash égal = intégrité annoncée, pas authenticité cryptographique du
client. Flush puis renameat2 Linux NOREPLACE dans la capacité privée ;
aucun fallback overwrite. Revalidation de l'identité après renommage
et sync du répertoire. #23/#26/#28/#161 références P07/P14, aucun
enregistrement de chemin ou nom client dans le stockage.

La façade StorageService vérifie la session, valide label (refus ../)
et hash, réserve quota ACL, écrit la partie, revalide session au commit,
publie le blob et commits la métadonnée en transaction SQLite.
Le client ne choisit propriétaire, ID blob, fichier/ version ou chemin.
Si SQL échoue après création du blob, le blob est orphelin et non
adressable par l'API ; réservation reste chargée, aucune suppression
automatique. La réconciliation post-crash, persistance de la façade,
quotas physiques et PostgreSQL restent PENDING.

Tests locaux artificiels : hash valide, collision sans écrasement,
hash incorrect/même taille, partie modifiée ou taille courte, IDOR
et traversal refusés, métadonnée visible uniquement par propriétaire
après preuve. Aucun réseau ni compte réel ; Linux seulement,
validation Windows/reparse et droits service exigée avant activation.

Après restauration du cloud, premier test 17/19 : descriptor Dir O_PATH
non synchronisable. Correction : ouvrir "." en lecture relative à la
capacité, O_DIRECTORY/NOFOLLOW, comparer dev/inode puis fsync ce
descriptor. Rejoué avec `CFLAGS=-O0 cargo test --release --offline --locked`
(SQLite C non optimisé pour accélérer la compilation froide, Rust release) :
résultats dans gate final #333.
