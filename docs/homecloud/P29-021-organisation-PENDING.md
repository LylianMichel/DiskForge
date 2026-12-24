# P29-021 (#334) — organisation par identités et révision

Migration SQLite locale v3 : révisions dossiers/fichiers, révision
catalogue par compte mise à jour par triggers. API directe : création
dossier ID CSPRNG, observation, renommer/déplacer métadonnée avec
révision attendue après résolution bearer propriétaire. Aucune
manipulation OS du blob : déplacement fichier actualise atomiquement
métadonnée et réservations committed de ses versions. Parent du même
propriétaire, parcours borné et cycle/refus, collisions casse
dossiers/fichiers, révision obsolète refusée. Aucun écrasement ou
suppression. #108/#109/#113 historiques.

Recette isolée : dossiers imbriqués, rename/move, IDOR, traversal,
cycle, collision cross-type, révision stale, déplacement et lecture
du fichier inchangé. Pas de service/IPC/DA active, ni PostgreSQL ou
Windows validés. 25/25 tests crate réels réussis sous Linux (Rust release, SQLite CFLAGS=-O0 après reset cloud), fmt et diff-check propres. Gate DEV PENDING.
