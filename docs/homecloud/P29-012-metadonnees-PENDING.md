# P29-012 (#325) — métadonnées versionnées, preuve SQLite locale

Le moteur de référence reste PostgreSQL proposé par le cahier des charges ;
`psql` et serveur PostgreSQL non présents dans PATH cloud. Migration
PostgreSQL écrite comme **PROPOSED**, non exécutée, pas de connexion ni
installation. Le sous-crate reprend le `rusqlite` 0.44 bundled déjà utilisé
par DiskForge pour une preuve distincte et réelle de persistance locale,
pas un remplacement choisi du serveur PostgreSQL.

Migration SQLite version 1 : comptes = références opaques (pas hash de
mot de passe), dossiers parent/propriétaire avec clé étrangère composite,
fichiers et versions/blobs par ID, taille inconnue NULL, paramètres SQL
liés, transaction fichier/version et contraintes. Pas de payload, accès
filesystem, mot de passe ni compte utilisateur. Pas d'API de mutation
exposée ; répertoire temporaire synthétique créé exclusivement dans les
tests. Refus base inconnue ou non vide non versionnée. Limite 128 lignes
par réponse ; erreur générique et *aucun* chemin absolu dans le retour.

Vérification réelle : ouverture/migration, deux propriétaires,
métadonnées et taille inconnue après réouverture, refus parent étranger,
collision de version rollback sans état partiel, fichier 0 octet distinct
de taille inconnue, schéma inconnu refusé. Pas de preuve de PostgreSQL,
auth persistante, transactions multi-processus, RLS, stockage blobs,
chiffrement/backup ou volume réel. Nouvelles dépendances verrouillées,
SQLite réutilisé localement.

PENDING : DEV choisir DB et rôle de service minimal, valider migration
PostgreSQL et rôle/ACL, politiques d'accès et intégrité sous concurrence,
versions/quotas/restore et permissions. #84/#147/#193 historiques.
