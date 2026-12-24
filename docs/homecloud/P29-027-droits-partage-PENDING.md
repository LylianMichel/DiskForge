# P29-027 (#340) — lecture seule, écriture refusée

Capability exacte fichier/révision. Permission Read explicite ;
Write refusée (pour V0.4 aucun partage d'écriture nécessaire).
Téléchargement par writer au lieu de chemin, vérification préalable
SHA-256 et taille, revalidation du grant et des métadonnées après
lecture. Pas d'API de liste, de dossier partagé, de mutation, ni
de session issue du jeton. Modification ou corbeille invalide la
révision ; pas de réactivation après restauration.
Test : contenu exact autorisé, refus d'écriture, de fichier étranger,
de jeton inconnu, de fichier en corbeille sans output.
31/31 tests Rust Linux réellement exécutés. #159/#163.
Réseau/TLS, UI et production non activés ; gate DEV PENDING.
