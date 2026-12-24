# P29-043 (#356) — scénario final utilisateur

Test ciblé réellement exécuté : storage_service::tests::v09_fixture_user_upload_version_share_revoke_restore.
1. Authentification A, upload trois octets "one" ; version nouvelle
   "two" par pipeline d'upload avec preuve préfixe et SHA.
2. Partage temporaire explicite, lecture exacte "two", révocation ;
   refus suivant zéro octet. Corbeille logique confirmée.
3. Backup vérifié, restauration sur instance neuve en racine distincte,
   ré-provisionnement comptes A/B, refus B de restaurer l'objet A.
4. A sélectionne version ancienne, restaure sous nouveau nom ;
   téléchargement "one" exact, deux versions conservées, corbeille
   cible vide, original inchangé.

Résultat attendu/observé : 1/1 scénario complet + **45/45 suite Rust**.
Pas de réseau, pas de UI/transport, comptes synthétiques uniquement ;
il s'agit d'un parcours métier intégré direct et non d'une démo LAN
ou E2E desktop réelle. Cette dernière, persistance crash et TLS,
restent DEV PENDING. Références #130/#181/#195.
