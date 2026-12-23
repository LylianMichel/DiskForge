# P07-026 — Moteur de copie par blocs

Le module `diskforge_native::transfer` est indépendant de l’interface et utilisable par les futurs modules FileForge et SyncForge. Il reçoit des handles de fichiers/dossiers natifs préalablement autorisés, jamais un chemin fourni par React. Aucun appel IPC nouveau n’est enregistré dans ce ticket.

## Contrat

- Un fichier régulier à la fois, taille connue en `u64`, source en lecture seule. La capacité disponible pour l’utilisateur doit être mesurée à nouveau par l'appelant, puis fournie au module. Une marge conservatrice de 64 Kio est ajoutée sans risque de débordement ; cette estimation ne réserve pas de place.
- Un fichier `.diskforge-{job_id:016x}.part` est créé relativement au dossier ouvert, avec `create_new`. Collision = échec, pas d’écrasement. Le moteur copie l’unique flux de données par blocs de 64 Kio, compte les écritures réellement acceptées et publie `CopyProgress` (octets copiés / octets attendus), sans charger le fichier entier.
- Aucun octet au-delà de la taille autorisée. EOF prématuré, agrandissement, changement de taille/date, erreur de lecture/écriture/synchronisation ou annulation = échec explicite. L’original ne subit aucune écriture. Un partiel créé est conservé et identifié dans l'erreur, sans réutilisation ni suppression automatique.
- Même après `sync_all`, la copie n’est pas déclarée vérifiée ni publiée. La taille et le SHA-256 relus sur les handles, la publication sans remplacement, le journal et l'intégration native seront traités par les tickets suivants. Les contrôles de sélection, de système de fichiers, d'identité, de capacité réelle/quotas, de liens et de métadonnées étendues doivent être satisfaits avant d’exposer cette opération à l’utilisateur. La copie du seul flux de données n’est pas une garantie de conservation NTFS intégrale.
- Une opération bloquante du système peut retarder l’annulation ; l’arrêt se fait aux frontières des lectures/écritures. Pas de test sur des fichiers personnels.

## Vérification

`cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml` inclut les sept tests de transfert : plusieurs blocs/progression, collision, annulation et conservation, refus avant écriture, fichier vide, dépassement de quota injecté, source courte/agrandie. Les tests sont synthétiques. La CI Windows ARM64 et le test réel autorisé des volumes restent nécessaires avant une annonce de fonctionnalité utilisateur.
