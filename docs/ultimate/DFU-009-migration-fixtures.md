# DFU-009 — Migration sans perte (préparation)

**Statut :** répétition de migration isolée, aucun déploiement. Baseline candidat 1dcdf5b7. Dépendances #82 (index commun), #83 (opérations communes) non intégrées ici. Le module reste accessible uniquement au test d'intégration, sans commande Tauri, démarrage automatique ni bascule de base.

## Inventaire de l'existant

| Fichier géré par l'application | Version | Tables et colonnes | Nature |
|---|---:|---|---|
| scan-cache.sqlite3 | 1 | scan_cache(id,root,scanned_at,entry_count); scan_cache_entry(path,cache_id,kind,size,mtime) | Un seul scan terminé, fichiers/dossiers, chemins et métadonnées, FK et cascade, 250 000 entrées et 256 Mio max |
| transfer-journal.sqlite3 | 1 | transfers(id,source,destination,total_bytes,copied_bytes,status,partial_name,sha256,error,updated_at); sqlite_sequence(name,seq) | Journal de copie, 20 000 lignes et 64 Mio max ; préserve identifiants, état d'incertitude et haut niveau AUTOINCREMENT |

Sources : `migrations/001_scan_cache.sql`, `crates/diskforge-native/src/cache.rs`, `crates/diskforge-native/src/transfer/journal.rs`, `src-tauri/src/commands/{mod,reports}.rs`. Les rapports/restaurations reposent sur le journal, ne constituent pas une troisième DB. Aucun système de compte utilisateur identifié dans ces DB ; « comptes » signifie ici comptages des lignes. Les données privées existantes restent locales. Les chemins importés ne sont jamais ouverts ni interprétés comme autorisations.

## Proposition de cible

Schéma `migrations/dfu_009_common_v1.sql` avec marqueur de format `ultimate_schema` et version SQLite 1 **spécifique au nouveau fichier**, conservant les tables cache intactes et les colonnes du journal avec contraintes historiques + STRICT. Les IDs, hash, champs NULL et séquence restent identiques. Une valeur dont le type changerait lors de l'import fait échouer la preuve logique. Les tables nouvelles de #82/#83 seront ajoutées en migration ultérieure et leur contrat validé avant activation ; ne pas créer aujourd'hui deux versions incompatibles sous le même numéro.

```mermaid
erDiagram
  ultimate_schema {
    int id PK
    string format
    int scan_cache_version
    int transfer_journal_version
  }
  scan_cache ||--o{ scan_cache_entry : contient
  scan_cache {
    int id PK
    string root
    int scanned_at
    int entry_count
  }
  scan_cache_entry {
    string path PK
    int cache_id FK
    int kind
    int size
    int mtime
  }
  transfers {
    int id PK
    string source
    string destination
    int total_bytes
    int copied_bytes
    string status
    string partial_name
    string sha256
    string error
    int updated_at
  }
```

Pas de FK artificielle entre un transfert historique et un cache éphémère. Le journal conserve les états planned/copying/verified/published/interrupted/failed/verified_unpublished sans auto-reprise ni suppression.

## Rehearsal et preuve

1. Créer une racine synthétique neuve et les deux DB v1. Aucune DB existante de l'utilisateur n'est acceptée par une API de production.
2. Refuser les fichiers non réguliers, points de réanalyse, chemins liens et tailles excessives ; refuser tout sidecar WAL/SHM/journal. Les producteurs de la fixture sont arrêtés. Copier sous noms fixes et fichiers exclusifs, synchroniser puis comparer SHA-256 source/copie/source. Valider version, objets et colonnes attendus, intégrité SQLite, FK, compte cache et séquence.
3. N'ouvrir que la sauvegarde vérifiée en lecture seule. Créer le candidat exclusivement sous un nouveau nom, importer toutes les valeurs par paramètres dans **une transaction**, contrôler nombre de lignes et hash logique SHA-256 encodé par type/taille/valeur/ordre de clé, comprenant NULL et sqlite_sequence, vérifier intégrité, FK et marqueur. Toute différence échoue.
4. Injection d'un échec après import : rollback, relecture version 0, aucune table persistée. Un fichier candidat partiel ne vaut jamais publication. Réouvrir le candidat validé après commit et revérifier; sauvegardes intactes.
5. Restaurer les deux fichiers sous un nouveau répertoire exclusivement, valider leur SHA-256 et empreintes logiques. Ne jamais écraser ou supprimer les sources. Refuser les cibles existantes.

Commande :
```text
cargo test --manifest-path crates/diskforge-native/Cargo.toml --test dfu_009_migration --locked
```
Le runner et ses fixtures sont autonomes; les bases synthétiques restent dans le dossier temporaire unique pour analyse, sans nettoyage destructeur.

## Avant la vraie intégration

- #82/#83 validés et audit des futures tables, contrat de version commun figé.
- Autorisation explicite du développeur pour une **copie** d'une base réelle ; jamais de première répétition sur la base de travail.
- Exclusion stricte des écrivains via cycle d'arrêt des services, verrou applicatif et validation app-owned racine/parents/handles ; le helper de test n'est pas une défense contre un adversaire concurrent. Si WAL en production, choisir API de backup SQLite ou checkpoint hors service après revue, plutôt qu'une simple copie du fichier principal.
- Persister un manifeste versionné (hash des deux fichiers, hash logique, résultat, état), emplacement protégé, durabilité répertoire et reprise après interruption ; le proof objet actuel est seulement en mémoire dans la répétition.
- Réviser limites et validation métier des chemins/index et réutiliser seulement après nouvelles sélections natives. Essais de volume réaliste, stockage faible, interruptions, statut en cours, ACL et copie de DB réelle anonymisée, Windows ARM64 et x64, tests lecture métier avant/après.
- Concevoir activation explicite et réversible, sans supprimer les DB héritées. Aucune activation, migration automatique, suppression de source, fusion de PR ou clôture de #84 ici.

## Résultat de la répétition locale

Exécution cloud Linux sur archive du candidat 1dcdf5b7, Rust stable 1.100.1, Cargo `--locked --offline` : **8 tests réussis, 0 échec, 0 ignoré** (0,22 s pour les tests).

- Copie complète de 1 scan, 2 entrées, 2 transferts, champs Unicode/NULL et séquence conservée.
- Restauration après rollback (version 0, aucune table dans le candidat) : SHA-256 des deux copies identiques aux sources.
- Refus de la sauvegarde modifiée ou devenue obsolète, de schémas/colonnes inconnus, de compte d'entrées incohérent et de sidecar existant.
- Base vide acceptée, cible préexistante refusée, conformité SQL legacy vérifiée.

Aucun test Windows, aucun compte ni fichier réel, aucune migration de production. Les avertissements Linux préexistants du module jeux ne sont pas nouveaux. Ce résultat valide la répétition synthétique, pas la clôture du ticket.

## Vérification après agrégation #82 + #83

Parents exacts : #82 `2942d602c5fd9e5ff31dd2d4b5bf4b0ed98bf707` et #83 `79d4d98ab276fd34b0fe87d311ca993be5bdecf8` ; base commune #81 `98c32c8510491cefffdab62de4e0a464f6c60568`. Agrégation sans conflit, conservation des deux parents.

Exécution Linux Rust 1.100.1, lockfiles verrouillés et cache hors réseau : **99/99 tests natifs (dont 8/8 migration) et 22/22 scanner**, 0 échec. Aucun accès à une base utilisateur, pas de logique d'activation, aucun test interactif Windows ni autorisation de migration réelle. La validation développeur et l'intégration V1.1 restent en attente.
