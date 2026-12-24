# DFU-032 (#195) – recette de sauvegarde et restauration HomeCloud, PENDING DEV

## Scénario exécutable

`cargo test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-server,loopback-client --test loopback_https remote_backup_rehearsal_verified_restore_retention_and_refusal -- --exact`

Test Linux véritable avec TLS 1.3, CA éphémère générée dans une fixture privée, écoute uniquement sur 127.0.0.1/port éphémère, deux comptes expérimentaux et données inventées. Il partage la sérialisation des fixtures OpenSSL du fichier de tests. Aucun identifiant personnel, port public, serveur persistant, destination utilisateur ni clé réelle.

1. Upload initial via route HTTPS /v1/upload existante, hash SHA-256, téléchargement avec le client typé et comparaison réelle des octets. Le serveur est arrêté, le client refuse hors ligne et perd l'autorité locale.
2. Réouverture de la base durable, versionnage via méthodes directes authentifiées (la route versionnage n'existe pas). Refus du compte étranger, deux versions et contrôle de l'ID. Nouvelle session HTTPS indépendante, téléchargement de la version récente+hash.
3. Listener arrêté, corbeille logique explicitement confirmée et restauration d'une version antérieure dans une racine de récupération distincte. Sans confirmation ou compte autorisé, refus. Les deux blobs restent présents et chargés ; aucune purge ni suppression automatique.
4. Redémarrage HTTPS, session fraîche, observation de la racine de récupération et identité opaque, refus multi-comptes, téléchargement vérifié par client et écriture expérimentale exclusive d'un nouveau fichier dans un répertoire local distinct de la source/serveur. Relecture SHA-256 et octets exacts, cible préexistante et source inchangées. Déconnexion/révocation, refus session désactivée. Vérification finale des deux blobs réellement présents.

## Limites / confidentialité

- Ce test combine l'upload HTTP existant, le moteur durable et la lecture HTTPS. Le client natif ne pilote pas encore upload/versionnement/restauration à distance ; les actions administratives sont directes, serveur arrêté. Aucun endpoint, IPC ou autorisation de production ajouté. L'exercice d'écriture locale create_new/sync_all est une fixture, pas le futur moteur FileForge de restauration atomique ni un nouveau protocole.
- TLS 1.3 protège le transit sur cette instance ; la CA sélectionnée est strictement locale. Au repos, le store de fixture n'est pas chiffré par HomeCloud. Prévoir sur une machine réelle ACL de service séparé et chiffrement du volume/sauvegarde selon menace (perte du support, accès administrateur, serveur non fiable), clés indépendantes, politique de sauvegarde et rétention explicites par le développeur. N'inventons pas une garantie E2E ou un chiffrement au repos.
- Le retour d'une version en service n'est pas une copie de secours autonome de la base durable v5. L'export/import v5 est délibérément refusé tant que les credentials et leur restauration sûre ne sont pas définis. Le scénario valide les octets récupérés vers une nouvelle cible, pas la perte intégrale du serveur, ni LAN/Windows/permissions service/SID distinct/crash/réconciliation, ni restauration d'un ensemble d'archives. Pas de suppression/rotation distant automatique.
- PENDING : décision DEV de menace/clé/rétention, recette sur instance isolée approuvée avec supports distincts et vérification physique par le développeur. Conserver #195 ouvert jusqu'à validation confidentialité et restauration réelles. Aucun GO publication.

## Preuves de préparation cloud

Base cumulative #479 `d66988608d24f931fbc0daea874a5fc6ce895313` : scénario ciblé 1/1 réussi (2,55 s), puis suite complète `loopback_https` avec `loopback-server,loopback-client` 6/6 réussie (14,69 s), aucun ignoré ni échec. Formatage et diff vérifiés. CI cumulative PostgreSQL/Windows encore à vérifier ; ces résultats ne constituent pas une validation terrain.
