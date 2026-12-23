# Stockage SQLite

`001_scan_cache.sql` initialise le cache local d'un scan complet et ses entrées (version de schéma 1). Le cache unique est enregistré à la demande dans les données locales de l'application, jamais dans le dépôt. La migration est appliquée dans une transaction par le backend natif ; une version inconnue est refusée.

Les dates sont en secondes Unix UTC et les dates inconnues restent nulles. Les futures migrations devront préserver ces contraintes et ne pas commiter de données personnelles.
