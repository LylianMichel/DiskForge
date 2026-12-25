# Guide administrateur HomeCloud — P29-041 (#354)

**État : laboratoire, pas de serveur prêt à ouvrir.** Le desktop reste
DiskForge Ultimate ; le service Linux facultatif est séparé du processus
desktop, mais dans le même dépôt. Aucun deuxième desktop, service système,
démarrage automatique, port LAN/public, pare-feu, NAT, UPnP ou installation
réelle n'est autorisé par cette recette. L'interface HomeCloud reste soumise
à ses gates d'activation.

## 1. Choisir la recette, pas un dossier personnel

Sur une machine Linux de test non administrateur, utiliser un clone propre,
Rust/Cargo compatible avec le verrou et le cache déjà disponible. Pour
reproduire uniquement les fixtures synthétiques, depuis le dépôt :

```sh
python3 scripts/homecloud-local-package-smoke.py
bash scripts/homecloud-reproduce-fixtures.sh
bash scripts/homecloud-restore-fixture.sh
CARGO_NET_OFFLINE=true bash crates/diskforge-homecloud/scripts/test-credential-free-recovery.sh
```

Ne fournir ni chemin, compte réel ni secret à ces scripts. Le premier
compile hors ligne sans features réseau, vérifie le binaire copié,
le manifeste, les permissions et les refus, installe dans deux préfixes
privés synthétiques sans écrasement, puis nettoie son propre
répertoire temporaire. Les autres vérifient le crate et les récupérations
logiques dans des fixtures privées. Pour ces commandes, aucune ouverture
de port ni installation n'est nécessaire. L'option d'environnement de la
dernière commande impose le mode hors ligne à Cargo : son wrapper ne
passe pas lui-même `--offline`.

Contrôler le code retour et l'exécution effective du test ciblé
(`running 1 test`, puis `1 passed`), pas seulement un retour 0 avec zéro
test sélectionné. Attendre les trois lignes PASS du script de paquet et de préfixe portable.
Si le cache Rust, la chaîne de compilation ou l'espace est insuffisant,
arrêter et consigner le diagnostic. Ne pas déplacer ni effacer des
fichiers personnels pour poursuivre. Voir les [preuves de paquet](P29-037-package-linux-fixture.md)
et [recettes de récupération](P29-034-restauration-credential-free-isolee-PENDING.md).

## 2. Contrat administratif actuel (syntaxe, pas procédure de déploiement)

Le binaire facultatif `homecloud-service` n'existe comme outil d'administration
que sur Linux. La liste ci-dessous décrit les arguments exacts du code ; elle
n'est pas à exécuter sur une vraie racine. En recette, les commandes
`init`/`check` et leurs refus sont exercés par le script de paquet ;
`provision` et ses refus par les tests du binaire.

| Commande | Effet attendu | Refus important |
|---|---|---|
| `homecloud-service --help` | L'implémentation affiche actuellement l'usage statique avec un code non nul, pas une aide de succès. | Ne pas interpréter ce retour comme une installation validée. |
| `homecloud-service init ROOT` | Initialiser une racine absolue déjà créée, vide et privée. | Racine occupée, initialisation répétée, lien, droits ou système de fichiers incompatible. |
| `homecloud-service provision ROOT ACCOUNT LABEL QUOTA_BYTES` | Créer explicitement un compte et son quota ; le mot de passe UTF-8 de 12–128 octets arrive exclusivement par un pipe stdin privé fermé. | Terminal, secret absent ou invalide, argument supplémentaire, doublon de compte, quota invalide. |
| `homecloud-service check ROOT` | Rouvrir le store, vérifier ses invariants, journal et verrou ; résultat statique. | Racine absente, indisponible, occupée, incohérente ou récupération nécessaire. |
| `homecloud-service serve ROOT CERT_PEM KEY_PEM` | Présent uniquement si compilé avec la feature optionnelle `loopback-server` : transport HTTPS sur 127.0.0.1, port éphémère, arrêt Ctrl+C. | Build par défaut, clé/certificat inacceptable, TLS invalide ou accès hors loopback. Cette commande n'est pas à lancer hors recette TLS autorisée. |

Le store a sa racine 0700, un `server.lock`, les métadonnées SQLite
`metadata.sqlite3` et `blobs/`. Les fichiers sensibles doivent être 0600,
sans lien, sous ancêtres de confiance ; le verrou exclusif est gardé par
le service. Aucun provisionnement implicite. Ne jamais supprimer le
verrou, forcer la réouverture, modifier SQLite à la main ni remplacer
les blobs. La réouverture peut traiter un journal SQLite validé ; ce n'est
pas une promesse de diagnostic purement en lecture seule.

Pour la recette des comptes, utiliser le test existant avec les deux
identités artificielles et ses refus (pas de mot de passe saisi dans le
terminal, la commande, l'environnement, le dépôt ou le journal).

```sh
cargo test --release --offline --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --test service_cli
```

Attendu : les deux tests d'intégration exécutés et réussis.
Une identité de membre n'est jamais un rôle administrateur. Aujourd'hui,
le binaire local exige la capacité OS de l'opérateur ; l'administration
authentifiée distante, la séparation de rôle finale et l'UI admin ne sont
pas publiées. Voir [contrat du binaire](P29-037-service-loopback-PENDING.md).

## 3. Authentification, TLS et limites

Le build par défaut ne contient pas le listener. La feature
`loopback-server` ne permet pas de choisir une adresse LAN ou publique :
l'écoute est sur 127.0.0.1 avec port éphémère, uniquement TLS 1.3, aucun
fallback HTTP. Ne jamais changer cette adresse, ouvrir un pare-feu/routeur
ni installer une CA pour contourner un refus. Le client vérifie la chaîne,
le SAN/IP exact, la validité et sa CA choisie explicitement ; le serveur
exige les fichiers réguliers privés du certificat et de la clé. Un bearer
n'est émis qu'après authentification dans TLS ; il reste en mémoire et
doit être révoqué à la déconnexion. Les droits sur propriétaire/dossier/
fichier sont vérifiés en Rust : un ID opaque ou un jeton de partage ne
confère pas de privilège administratif. Aucun secret, bearer, nom ni
chemin dans les diagnostics CLI ; l'audit partages est minimal, en mémoire.

| Plafond de préparation | Valeur |
|---|---|
| Objet / blob | 16 Mio |
| Quota maximum par compte | 64 Mio, quota explicite obligatoire |
| Quota global du store | 256 Mio |
| Réservations/objets comptés | 128 |
| Upload HTTPS | 1 Mio par requête |
| Connexions simultanées | 4 |
| Fenêtre de limitation | 60 s |
| Authentification / contenu par peer | 6 / 120 sur une fenêtre |
| Authentification / contenu global | 30 / 1024 sur une fenêtre |

Les valeurs viennent de `storage_limits.rs`, `loopback.rs` et
`rate_limit.rs`, pas d'une estimation du disque réel. Réservations
interrompues restent comptées tant que leur absence n'est pas prouvée.
Le quota disponible n'est pas une réservation de capacité physique.
Le rate limiter s'appuie sur le socket accepté, ignore les en-têtes
Forwarded, et redémarre avec le processus ; pas de garantie multi-instance.
Face à un 429, respecter Retry-After (60 s) ; 503 signifie indisponible,
pas autorisé à contourner. Un upload interrompu peut avoir engagé une
mutation : ne pas resoumettre automatiquement.

La recette automatique TLS existante utilise ses certificats éphémères,
deux comptes et ses ports loopback propres sans installer de CA système :

```sh
cargo test --release --offline --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features loopback-server --test loopback_https
```

À exécuter seulement dans une recette loopback explicitement autorisée,
jamais sur un vrai réseau ou une vraie racine. Elle refuse mauvaise CA/SAN,
plaintext, ACL croisées, token et hash invalides, tests de limitation et
clé privée inacceptable. Les détails et limites figurent dans
[HTTPS](P29-038-https-loopback-PENDING.md), [quota](P29-016-quota-PENDING.md)
et [rate limiting](P29-039-rate-limit-PENDING.md).

## 4. Sauvegarde/restauration : procédures de maintenance, pas commandes admin

**Aucun sous-programme `backup`, `restore`, `reset-password`, `repair`,
`delete-account` ou endpoint admin n'est disponible dans ce CLI.**
Ne pas inventer d'appel : les routines Rust internes de maintenance sont
couvertes par les fixtures précédentes, pas exposées à un client ni à un
service de production.

1. Obtenir une confirmation humaine distincte. Préparer une destination
   absolue, privée, neuve et vide, jamais la source ni une destination
   existante. Arrêter les mutations ou utiliser la capacité du service
   durable qui détient le verrou et un snapshot cohérent autorisé.
   Réservation/pending, capacité inconnue ou fichier inattendu = refus.
2. Préférer la projection logique v5 sans credentials `DFHCBK02`
   ([format et contrôle](P29-033-manifeste-v5-sans-credentials-PENDING.md)).
   Elle crée un nouveau schéma v4 en mémoire, n'exporte pas les hashes PHC,
   mots de passe, bearers, sessions ou grants. Ne pas copier le fichier
   SQLite v5 brut ou supprimer une table pour prétendre retirer les
   secrets. Archive bornée à 16 Mio, base logique à 4 Mio, non chiffrée :
   les fichiers de l'utilisateur peuvent contenir des secrets.
   Empreinte SHA-256 et manifeste prouvent l'intégrité, pas le chiffrement
   ni une signature ; le reçu doit être détenu indépendamment de l'archive.
3. Vérifier la capacité et la marge avant/pendant chaque écriture avec
   le moniteur local `BackupMonitor`. Son dernier relevé n'est pas une
   garantie de capacité actuelle. Réimporter uniquement vers la nouvelle
   capacité vide et distincte, vérifier schéma/FK, inventaire et contenu ;
   provisionner l'ensemble exact des comptes avec de nouveaux mots de
   passe par canal approuvé, sans réimporter de credentials anciens.
4. Si absence de confirmation, mauvais hash, quota, cible occupée,
   capacité insuffisante ou erreur en cours de publication : arrêter.
   Ne pas écraser, effacer ni relancer sur la cible partielle ; préserver
   source, archive et artefacts incertains, reprendre sur une nouvelle
   cible avec revue humaine. Le moteur ne retourne pas de service
   restauré complet suite à une interruption.
5. Contrôler les lectures propriétaires, refus croisés, ancienne session/
   grant refusés, objets et versions/corbeille exacts, quotas. Ne pas
   confondre récupération logique v4 mémoire et restauration durable v5
   prête à démarrer. Persistance des nouveaux credentials, actualisation,
   rétention/chiffrement et redémarrage restent non validés en production.

Références : [projection](P29-032-projection-v5-sans-credentials-PENDING.md),
[restauration isolée](P29-034-restauration-credential-free-isolee-PENDING.md),
[moniteur espace](P29-035-backup-space-monitor.md) et
[tests backup/accès](P29-040-tests-backup-acces-PENDING.md).

## 5. Incident, maintenance et décision de reprise

| Signal | Réaction |
|---|---|
| Refused / retour CLI non nul | Recontrôler arguments exacts, racine, UID/permissions, état vide et autorisation. Ne pas afficher les paramètres sensibles. |
| Busy | Un autre processus peut détenir le verrou ; ne pas le supprimer. Attendre ou demander à l'opérateur son arrêt propre. |
| RecoveryRequired / état incertain | Réservation ou journal à contrôler. Ne pas effacer de blob ni forcer l'état ; conserver et examiner la cible isolée. |
| Limit / capacity unknown | Contrôler quota, marge et inventaire autorisé ; différer l'opération. |
| Integrity | Isoler la copie, préserver original, reçu indépendant et preuve. |
| Unavailable | Arrêter mutation et retry automatique ; conserver les artefacts incertains. |
| TLS/identité/certificat invalide | Ne pas connecter ni transmettre de bearer ; vérifier la chaîne et l'identité par canal fiable. |
| Compte ou grant compromis | Stopper les opérations, prévenir l'opérateur de confiance ; révoquer par mécanisme autorisé lorsqu'il existe. Pas de commande admin de rotation disponible ici. |

Consigner uniquement date, commit/version, phase, code de résultat,
comptages et limites (pas d'identité, IP, secret, contenu, chemin ou
bearer). Aucun auto-update, ouverture de port ou changement de
droits pour résoudre un incident. Les mises à jour devront vérifier
manifeste/signature, architecture et sauvegarde sur capacité séparée
avant migration ; ce mécanisme et le rollback réel ne sont pas validés.

Avant tout GO distinct : identifier machine/UID dédiés, stockage et ACL,
certificat/CA et limites TLS, comportement arrêt/redémarrage/permissions,
restauration durable sur cible séparée, audit, mises à jour, exposition
réseau et validation par l'opérateur. Windows/PostgreSQL de production,
TLS LAN, serveur personnel distant, journal durable, administration
authentifiée et UI, transport réel entre deux machines, installateur et
diffusion restent explicitement PENDING. La recette Linux ne les autorise pas.

## 6. Preuves contrôlables

- PR #512, CI [51794653982](https://github.com/LylianMichel/DiskForge/actions/runs/51794653982) :
  paquet Linux hébergé exécuté, deux lignes PASS (binaire, digest,
  absence d'écrasement, init/check/refus, nettoyage), Windows ARM64 et
  Linux verts. Ce test n'est ni Docker ni installation système.
- CI Linux du candidat
  [51796762755](https://github.com/LylianMichel/DiskForge/actions/runs/51796762755) :
  succès observé des tests réels `actual_binary_provisions_separate_accounts_without_logging_secrets`,
  `refuses_missing_password_extra_argument_and_unknown_network_command`,
  `actual_https_loopback_acl_upload_download_and_verified_certificate`,
  `actual_service_binary_tls_and_explicit_private_key`,
  `actual_https_admission_counts_before_body_and_ignores_spoofed_peer`,
  `v5_projected_archive_restores_isolated_acl_with_reset_and_interruption_refusal`,
  `backup_access_boundary_old_grant_session_and_wrong_password_refused`,
  `backup_archive_excludes_fixture_passwords_session_share_tokens_and_hashes`,
  et tests du moniteur de capacité en réussite/refus/interruption.
- Ce guide documente ces primitives et leurs limites ; les contrôles du
  ticket #354 doivent être rejoués sur la branche finale. Aucun test de
  production, changement sur le PC ou autorisation de diffusion.

Références de mutualisation #180/#184 ; dépendance #353, preuves #345–352.
