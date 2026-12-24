# P29-032 (#345) — snapshot cohérent base et blobs

Adaptateur de maintenance Linux local dormant, non exposé IPC/HTTP.
Confirmation et nouvelle racine privée 0700, différente de la source ;
réutilise BlobStore, stage exclusif 0600, lecture SHA/tailles, publication
NOREPLACE et fsync. Inventaire des versions engagées (y compris corbeille)
relié aux dossiers/owners/charges, intégrité SQLite/FK, quota vérifié.
Refus de réservation ou upload en cours, compteur incohérent, blob non
vérifiable, destination non vide. Appel exclusif mut et relecture
inventaire/base avant publication. Format v1 binaire borné (base 4 Mio,
archive 16 Mio maximum) avec DB SQLite sérialisée et manifeste trié
d'IDs/tailles/SHA-256/contenus. Reçu séparé avec hash de l'archive.
Aucune donnée d'AccountStore, session, token, audit ; l'archive contient
néanmoins des métadonnées et fichiers privés, donc reste en stockage
de test isolé, jamais exportée vers un partage. Aucun backup programmé.
36/36 tests Rust réellement exécutés : archive fixture lisible et
refus confirmation, racine source, destination non vide, stage actif.
#173/#175/#195. Validation manifestes/relecture au prochain ticket ;
PostgreSQL, chiffrement, durabilité crash, cible Windows, autorisation
admin réelle et récupération secrets restent DEV PENDING.
