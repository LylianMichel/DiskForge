# P29-023 (#336) — versions immuables et corbeille logique

Migration SQLite locale v4 : ordinal (64 maxi), taille/version et
pointeur courant lié au même fichier. L'ambiguïté d'une ancienne
base à plusieurs versions échoue sur index unique ; pas de
choix inventé. Upload d'une nouvelle version par mêmes réservation,
staging et preuve SHA-256, identité fichier et révision attendue ;
ancien blob conservé, quota de chaque blob maintenu.

Corbeille metadata-only : confirmation explicite, owner et
révision exacts, état trashed, clé namespace tombstone interne,
jamais de suppression physique, remplacement automatique, purge ou
remboursement quota. Catalogue / lecture normale masque trashed,
liste trash/versions réservée au propriétaire. Tests synthétiques
de deux blobs et refus de compte étranger, confirmation absente
et stale ; fichier masqué avec versions et quota intacts. Restauration
collision et sélection de version au ticket suivant. #147/#122/#164/#165/#167.
PostgreSQL, Windows, TLS LAN, service/IPC/DA non activés.

Tests cloud : 27/27 Rust réellement réussis.
