# P29-035 (#348) — surveillance espace et erreurs

Observation capacité réelle Linux par fstatvfs sur le descripteur de
la racine privée explicitement fournie (aucun scan disque arbitraire).
Disponibilité utilisateur = f_bavail × f_frsize, total = f_blocks ×
f_frsize, multiplication et addition contrôlées ; inconnue/overflow
refusés. Préflight de taille exacte de l'archive et de l'ensemble des
blobs restaurés, marge conservatrice 1 Mio + 64 Kio par objet, et recheck
avant chaque stage restauré. Insuffisance espace = Limit, accès/IO
incomplet = Unavailable, intégrité = Integrity, scope = Refused.
Rapport local minimal sans chemin, token ou contenu. Aucun monitoring
automatique, pas de nettoyage ni réessai dans une racine incertaine.
L'espace observé n'est ni réservation ni garantie physique ; les writes
et fsync restent contrôlés, un échec ne publie pas de service.
39/39 tests Rust Linux réellement exécutés, incluant capacité de la
fixture réelle, calculs overflow et absence de création de fichier en
cas de refus. #35/#170/#171.
Gate DEV PENDING : espace réellement saturé / IO panne cible, crash
persistant, Windows, PostgreSQL, UI et journal durable.
