# P29-024 (#337) — restauration avec collision explicite

Service local Linux : sélection explicite d'une version immuable d'un
objet en corbeille, dossier cible opaque propriétaire, nom validé,
confirmation et révision attendue. Le plan est vérifié côté métadonnées,
le blob réellement relu avec SHA-256 et taille exactes, la session
revalidée, puis le plan est revérifié dans une transaction immédiate.
La restauration modifie le pointeur courant, le dossier et le nom ;
les versions restent présentes et les réservations engagées sont
réassociées au dossier. Aucune écriture de contenu, suppression ni
remplacement, aucun remboursement de quota.

Collision nom normalisé (fichier ou dossier) : refus explicite,
l'utilisateur doit choisir un autre nom. Comptes étrangers, version
d'un autre fichier, révision obsolète et absence de confirmation refusés.
Test local : collision, changement de dossier, restauration version
ancienne, lecture exacte des deux fichiers, même nombre de blobs,
quota maintenu. 27/27 tests Rust réels Linux. #122/#164/#165/#167.
PostgreSQL, crash durable, Windows, TLS LAN, IPC, interface et
validation DEV restent PENDING.
