# P29-044 (#357) — droits, erreurs, confidentialité

Corpus testé Linux : comptes et sessions Argon2id/ACL ; IDs opaques,
traversée, liens et hash ; quotas, staging incomplet, collision ;
lecture seule, révocation, expiration et IDOR ; sauvegarde/reprise
sans écrasement ; politique TLS dormant et rate-limit. Test
supplémentaire : véritable archive fixture relue et absence d'octets
des deux mots de passe, bearers, hashes SHA bruts/hex et marqueur
PHC Argon2id. Assertions ne révèlent pas les secrets. Contient toujours
métadonnées/nom et contenu privés : ce test n'est PAS du chiffrement.
Une session privée n'est pas un jeton de partage ; refus zéro output.
46/46 Rust réellement exécutés. Relecture log ciblée : aucun marqueur
fixture-password ni PHC ; recherche macros log/debug dans src crate
aucun appel trouvé. Pas une analyse exhaustive de l'application entière.

Anomalies/bloquants avant diffusion stable : stockage/auth durable,
chiffrement/identité reçu, protection anti-abus au vrai transport,
vérification TLS/certificat réellement branchée, ACL et accès
physiques Windows, recovery journal crash, accès admin durable,
intégration UI/IPC, binaire signé et analyse dépendances à jour.
Les branches séparées qui les traitent exigent une intégration et
rejeu : ici aucune activation. NO-GO stable, DEV PENDING.
#131/#176/#182. Aucun secret utilisateur, réseau ni compte réel.
