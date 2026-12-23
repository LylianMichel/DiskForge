# P07-018 — Cache de scan et rafraîchissement

Le rapport affiche son heure de finalisation et son ancienneté, actualisée chaque minute. Le bouton « Enregistrer le scan » conserve volontairement le dernier scan **complet** dans l'espace de données local de DiskForge (nom fixe : `scan-cache.sqlite3`). Les rapports partiels/annulés/échoués ne remplacent pas le cache. Un cache contient des noms/chemins, tailles logiques et dates de modification ; aucun contenu, secret, accès réseau ou télémétrie. Il est local, non chiffré, et peut être effacé via l'interface. L'effacement des lignes n'est pas une garantie d'effacement physique sécurisé et n'altère aucun fichier analysé.

- SQLite embarqué via rusqlite 0.44, migration `migrations/001_scan_cache.sql` et version de schéma 1, clés et contraintes. Écritures transactionnelles : validation avant remplacement ; lecture d'un schéma inattendu refusée.
- Cache unique, au plus 250 000 entrées et 64 Mio de chemins, afin de limiter l'espace ; limites vérifiées avant sauvegarde et lecture. Taille de la base limitée à 256 Mio à l'ouverture. Chemins hors de la racine, doublons, tailles/timestamps invalides, incohérences de comptage et liens du fichier de cache refusés.
- « Charger le cache » reconstruit les agrégats, le tableau et les filtres à partir des métadonnées conservées ; nouveau numéro de session, ancien horodatage conservé, mention cache non actualisé. Aucun accès au chemin enregistré. Les tailles allouées ne sont pas conservées.
- « Actualiser le scan » ouvre de nouveau le sélecteur natif ; l'utilisateur choisit le dossier et le scanner le revalide. Le nouveau rapport remplace l'ancien en mémoire et conserve son propre horodatage ; enregistrer de nouveau est explicite.
- L'IPC ne reçoit jamais de chemin de base ou de dossier à ouvrir. Le fichier est déterminé du côté Rust à partir du répertoire local de l'application. Aucun changement des permissions Tauri. Les changements concurrents de fichiers ne constituent pas une capture atomique.

## Sources
- [rusqlite 0.44.0, SQLite embarqué](https://docs.rs/crate/rusqlite/0.44.0)
- [Transactions rusqlite](https://docs.rs/rusqlite/latest/rusqlite/struct.Transaction.html)
- [Répertoire local Tauri](https://docs.rs/tauri/latest/tauri/path/struct.PathResolver.html)

## Tests
Linux : 12/12 tests natifs, dont persistance avec réouverture SQLite, rejet de cache incohérent, remplacement transactionnel, effacement et restauration d'un ancien résultat sans relecture du disque. Le test modifie un fichier synthétique entre sauvegarde et restauration (3 octets conservés, puis 6 octets après nouvelle analyse). Build frontend TypeScript/Vite réussi. CI Windows ARM64 et validation interactive restantes.

Frontend : 4/4 tests DOM, dont sauvegarde/chargement/effacement du cache, ancienne date et nouvelle analyse. Verrou Rust Tauri actualisé par résolution des dépendances ARM64 ; aucune exécution native Windows prétendue sur Linux.
