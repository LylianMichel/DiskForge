# P29-012 (#325) : fondation PostgreSQL réelle optionnelle

## Portée et autorité

Feature Linux explicite `postgres-metadata` (désactivée par défaut),
adaptateur Rust privé non sélectionnable par le service et non exposé par
le desktop ni le serveur HTTPS. Le service durable SQLite reste le seul
mode de service actuel. **Pas** de double écriture, miroir SQLite→PG,
migration de données utilisateur ou connexion externe. Aucune
activation avant revue et parité des opérations manquantes.

Le but est de fournir le premier adaptateur de persistance PostgreSQL
réel, en réutilisant types IDs/DisplayName/DTO existants, limites
`storage_limits`, Argon2id existant, preuves de blob confiné
`VerifiedBlob` (impossible de fabriquer une preuve depuis un hash
annoncé). Seules les commandes administrateur de fixture provision/
authentifier et les opérations roots/files, quota, commit fichier neuf,
download metadata sont implémentées. **La version PostgreSQL du
service complet** (sessions expirable, move/version/trash/share,
restauration et exposition API) est encore à relier au même moteur via
un contrat de repository unique, pas une deuxième implémentation du
métier. Le DDL original `001_metadata_postgres_PROPOSED.sql` reste intact.

## Migrations et invariants

`crates/diskforge-homecloud/migrations/postgresql/001…005.sql` est une
série exécutée par le client réel PostgreSQL 17 dans une **seule**
transaction d'initialisation du schéma privé `homecloud`, protégé par
advisory lock transactionnel. Le schéma existant, DB étrangère, version
ou marqueur invalide sont refusés ; pas de DDL de récupération implicite.
SHA-256 de chaque migration et empreinte de formes issues de
pg_catalog (tables, colonnes, contraintes, index, triggers, fonctions)
consignés et contrôlés à l'ouverture. Une empreinte divergente (dont
changement de représentation catalogues PostgreSQL) exige revue, pas une
migration automatique. Admin DB/UID hôte sont des autorités de confiance,
pas protégées de leurs propres DDL malveillants.

| Migration | Invariants |
|---|---|
| 001 | comptes, dossiers avec parent/owner FK, noms/clé canonique, fichiers, versions/ID blobs |
| 002 | quotas compte, réservation bornée et états réservée/publiée, FK folder-owner et verrou quota global |
| 003 | révisions catalogues, dossiers/fichiers, triggers PostgreSQL |
| 004 | versions, corbeille et FK composite current-version/file, pas de version d'un autre fichier |
| 005 | credential PHC Argon2id dans compte privé, jamais retourné/loggé |

Provision atomique compte + credential + quota + racine, pas d'inscription
ouverte. Login relit PG et réutilise le vérificateur de mot de passe
existant (dummy et paramètres bornés). Les méthodes internes reçoivent
`PgAuthenticated` opaque, issu du vérificateur commun et lié à la connexion
exacte (une identité SQLite ou une autre connexion ne confère aucun droit),
pas un ID client comme autorité. Ce
marqueur d'authentification direct n'est pas encore une session réseau
expirable : le service PG doit réutiliser les contrôles de session
existants avant activation.

Réservations quota en READ COMMITTED, verrou **global** unique FOR UPDATE
puis verrou quota **owner**, puis scope exact et compte déduit du login.
Vérifier somme globale et compte y compris réservations non terminées
avant insertion. Une tentative qui attend le verrou relit l'état après
le commit de la première. Comptes et commit fichier respectent le même
ordre global ; aucun remboursement implicite. Transaction commit du
fichier neuf recoupe réservation, taille et preuve de blob déjà vérifié,
puis publie métadonnées + version + marqueur committed. Erreur/quota
ou interruption garde réservation et octets confinés, aucune suppression
ou promotion automatique ; récupération PG et backup/restore restent PENDING.
La limite est celle du mode SQLite préparatoire : 16 Mio/blob, 64 Mio/compte,
256 Mio globaux, 128 réservations, 64 comptes.

## Recette réelle PostgreSQL 17 éphémère

L'activation de feature **n'auto-connecte rien**. Les tests PostgreSQL
échouent si environnement fixture non configuré. Le seul adaptateur
connectable utilise numeric IPv4 **127.0.0.1**, port explicitement
fourni non 5432, nom DB et rôle fixés `df_homecloud_fixture`,
PostgreSQL 17, role NOSUPERUSER/NOCREATEDB/NOCREATEROLE/NOREPLICATION/
NOBYPASSRLS, mot de passe fixture généré, timeouts SQL. NO TLS
**uniquement pour ce cluster local jetable** avec SCRAM, pas un modèle
de connexion de production ; TLS ou socket privé authentifié, rôle
migration distinct du rôle d'exécution least privilege, RLS/table
grants, audit et politique d'exploitation à valider avant branchement.

```sh
# Une installation PostgreSQL 17 connue est nécessaire (aucune installation
# effectuée par le script). Dépendances Cargo déjà récupérées.
bash crates/diskforge-homecloud/scripts/test-postgres-fixture.sh /path/to/postgresql-17/bin
```

Le script crée son propre initdb dans un dossier unique 0700, secrets
aléatoires fixture 0600, socket Unix désactivé, écoute TCP 127.0.0.1
port éphémère non par défaut. Il crée DB/role de test, lance la suite
feature PG+HTTPS, arrête puis nettoie **uniquement sa fixture**.
Le test exerce migrations, compte/credential/racine/quota rollback sur
collision, ACL de deux comptes, preuve réelle BlobStore/lecture octets,
deux connexions concurrentes compte et quota global (une réserve, une
refusée), FK parent cross-owner et version inter-fichier, reconnect,
refus migration/schema tamper. Pas d'allocations de gros fichiers pour
le test de quota global : seulement des réservations SQL dans la DB
éliminée à la fin.

Source de la recette dans le cloud : PostgreSQL 17.12 Debian Trixie
officiel, apt index signé, packages extraits sans installation système ;
SHA-256 server 72443dcedfa0bdfa79dafdf414c18498b89929eeee1555e987c87154f3082fea
et client 53466b127f3f6e95c7a30352db7fcdd7b83d2143a03efbdcd005032b5047aa83.
Les tests utilisent un cluster dédié privé et non un service utilisateur.
Les processus de fixture sont arrêtés vérifiés après test.

Dépendance officielle non-yank épinglée `postgres = =0.19.15`. Cargo.lock
+50 entrées registry avec checksums ; 122 versions/checksums existants
inchangés. Docs primaires :
https://docs.rs/postgres/latest/postgres/config/struct.Config.html
https://www.postgresql.org/docs/17/explicit-locking.html
https://www.postgresql.org/docs/current/transaction-iso.html
https://www.postgresql.org/docs/current/auth-pg-hba-conf.html

## Intégration CI proposée (pas de workflow modifié sur cette branche)

Conserver exactement le CI optimisé V2 avec cache trusted/cleanup release,
Linux feature HTTPS et Windows défaut. Un **job Linux PostgreSQL** distinct
peut utiliser l'image officielle pin digest vérifié :

```yaml
# À intégrer uniquement au workflow courant recombiné, pas à l'ancienne base.
# Checkout et actions restent les mêmes versions épinglées que le CI V2.
postgres-homecloud:
  name: PostgreSQL HomeCloud (fixture Linux)
  runs-on: ubuntu-latest
  timeout-minutes: 20
  services:
    postgres:
      image: postgres:17.12-bookworm@sha256:b05ed042e6779f57c6a9b67eb475035c254a7ac8b6dfb1280491aa5bd83da3b8
      env:
        POSTGRES_USER: fixture_admin
        POSTGRES_PASSWORD: fixture-only-ci-admin-not-a-real-secret
        POSTGRES_INITDB_ARGS: --auth-host=scram-sha-256
      ports:
        - "127.0.0.1:35432:5432"
      options: >-
        --health-cmd "pg_isready -U fixture_admin -d postgres"
        --health-interval 5s --health-timeout 5s --health-retries 12
  steps:
    - uses: actions/checkout@d23441a48e516b6c34aea4fa41551a30e30af803
      with:
        persist-credentials: false
    - name: Installer Rust stable/rustfmt
      run: rustup toolchain install stable --profile minimal --component rustfmt
    - name: Préparer rôle PostgreSQL de recette non-superuser
      shell: bash
      env:
        FIXTURE_CONTAINER: ${{ job.services.postgres.id }}
      run: |
        set -euo pipefail
        password=$(openssl rand -hex 24)
        echo "::add-mask::$password"
        printf "CREATE ROLE df_homecloud_fixture LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS PASSWORD '%s';\nCREATE DATABASE df_homecloud_fixture OWNER df_homecloud_fixture;\n" "$password" |
          docker exec -i "$FIXTURE_CONTAINER" psql -X -U fixture_admin -d postgres -q -v ON_ERROR_STOP=1
        printf 'DISKFORGE_PG_FIXTURE=1\nDISKFORGE_PG_FIXTURE_PORT=35432\nDISKFORGE_PG_FIXTURE_PASSWORD=%s\n' "$password" >> "$GITHUB_ENV"
    - name: Tests PostgreSQL réels et HTTPS loopback
      run: cargo +stable test --release --locked --manifest-path crates/diskforge-homecloud/Cargo.toml --features postgres-metadata,loopback-server
    - name: Lockfile inchangé
      run: git diff --exit-code -- crates/diskforge-homecloud/Cargo.lock
```

Docker Registry officiel, index tag vérifié SHA-256 du manifeste :
b05ed042e6779f57c6a9b67eb475035c254a7ac8b6dfb1280491aa5bd83da3b8 ;
manifest Linux/amd64 c971265bf9c7e0a53d124a8d1d08ec8ced4d51476eba8ae119301a925f8b83f5.
Ce job proposé n'est pas exécuté ici (Docker absent) ; la recette PostgreSQL
locale réelle utilise les packages Debian officiels. Ne jamais substituer
un faux résultat statique à la preuve DB réelle. Aucun secret utilisateur
ni image privée nécessaire.

**Résultat observé final :** script de recette réellement exécuté deux
fois sur de nouveaux clusters PostgreSQL 17.12 éphémères. Suite combinée
release verrouillée/offline PG+HTTPS : **48/48** (44 noyau dont scénario
PG réel, 2 CLI, 2 HTTPS), 0 échec. Helper crash ignoré du runner mais
exécuté par son test parent. La preuve PG est liée à sa connexion,
rejet de réutilisation d'identité sur une autre connexion testé.
Sans environnement fixture explicite, le test PostgreSQL échoue
effectivement avant tentative de connexion. Formatage et diff check OK.
Aucun serveur fixture restant après la fin des tests. Aucune
validation post-extinction, cloud public, production PostgreSQL TLS,
rôles/RLS de production ni audit RustSec complet.
