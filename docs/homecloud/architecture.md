# P29-006 (#319) — contrats v1 et couches du module

**Contrat préparatoire**, pas de serveur actif. Rust/Axum pour un service
optionnel distinct du processus desktop si validé ; React/TypeScript/Tauri
reste le seul desktop, navigateurs FileForge et historique/gestion communs.
PostgreSQL proposé pour métadonnées/ACL persistées ; stockage blobs local
dédié confiné. SQLite local peut servir les observations côté desktop
mais ne remplace jamais l'autorité serveur. Reverse proxy TLS si le
déploiement réel l'exige, uniquement après choix DEV et menace #193.

```mermaid
flowchart LR
  UI[FileForge : volume distant] --> D[Desktop Rust / contrat versionné]
  D -. décision DEV et LAN authentifié .-> A[Service optionnel API auth]
  A --> ACL[ACL dossiers et shares]
  ACL --> M[Métadonnées PostgreSQL]
  ACL --> O[Stockage blobs par ID]
  O --> F[Transfert flux et preuves]
  M --> B[Versions / sauvegardes]
  F --> B
```

| Couche | Dossier actuel ou frontière future |
|---|---|
| Contrats/fixtures | `crates/diskforge-domain/src/homecloud/` ; réutilise Identifier / RelativeName / Digest P14 |
| Adaptateur côté desktop | à venir dans `crates/diskforge-native`, réutiliser P07 transferts/rapport et P11 volumes, aucun nouvel IPC aujourd'hui |
| UI / volume distant | extension FileForge, pas de nouveau client desktop ; maquettes validées avant DA |
| Service API auth/ACL, stockage/transfert, DB | dossier serveur dédié dans le même dépôt seulement après validation Rust/Axum / DB / permissions |
| Tests | tests domaine, tests intégration serveur isolé ultérieurs |

Modèle cible (proposé) : User(id,password_hash), Folder(id,parent,owner),
File(id,folder,blob_id,size,hash), Version(file_id,blob_id), Share(token_hash,
scope,expires), AuditEvent(minimisé), VolumeId opaque et quota/révision.
Migrations versionnées et transactions ACL+quota ; aucun secret, schéma
SQL ou hash de mot de passe réel dans cette préparation.

Le code actuel implémente uniquement métadonnées de deux comptes artificiels,
types d'identifiants opaques distincts, grant fictif par dossier exact,
révision/expiration/révocation, scope/volume et disponibilité. La fixture
n'admet pas les chemins système et borne ses tailles/entrées. Un identifiant
n'est jamais une autorisation ; la demande ne crée pas un grant. La taille
inconnue reste `None` distincte de 0 ; `Digest` est une étiquette sha
de contrat, pas une preuve. Les labels sont volontairement ASCII bornés
(Unicode/normalisation et identité de fichier à étudier avant production).
Aucune lecture d'octets, stockage, téléchargement, écriture, partage réel,
auth, cryptographie ou réseau ; liste = métadonnées artificielles seulement.

Contrats futurs : `list(folderId, cursor, revision)`, `download(fileId,
versionId, range)`, `upload(folderId, expectedRevision, quotaProof)` avec
stream borné et preuve intégrité, `restore(versionId, target)`, partage
token/scopes temporaire et révocation, audit minimal. Le serveur doit
revalider autorité et quota et résister aux conflits, jamais mapper un
token client ou un ID opaque vers un chemin libre. #193–195 historiques :
menace/connecteur/restore offline sont complémentaires, pas validation de
ces contrats ni substitution des tickets P29. #80/#92/#141 réutilisés ;
#319 attend la revue du développeur. Aucun package Axum/PostgreSQL ajouté.
