# P29-033 (#346) — vérification manifeste/réimport

Relecture réelle archive via BlobStore et reçu indépendant de confiance
(ID, taille, SHA). Reçu n'est pas signature : ne pas accepter reçu fourni
par un transport non autorisé. Validation magic/version et tailles
bornées, IDs hex 32 tri strict sans doublon, tailles et SHA de chaque
blob, aucun octet résiduel. Reconnexion SQLite en mémoire via
deserialize_read_exact, schéma/indices/triggers exacts comparés à une
base v4 neuve, trusted_schema OFF, FK ON, inventaire et intégrité
revérifiés. Correspondance exacte inventaire DB / manifeste / données,
pas d'ouverture de chemins fournis par l'archive.
Capture refuse également les fichiers résiduels inattendus dans
la racine source (crash, journal ou part incertain).
37/37 tests Rust Linux réels : réouverture depuis archive disque,
lecture des métadonnées et payload exact ; archive altérée de même
taille refusée, et même un nouveau hash externe ne suffit si le blob
interne ne correspond pas. Racine source inattendue refusée sans
publication. #152/#161/#173/#195. Authentification durable du reçu,
chiffrement, tests PostgreSQL/Windows, reprise crash et production
restent DEV PENDING.
