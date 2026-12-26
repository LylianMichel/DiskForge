# P07-041 — Vérification droits, erreurs et confidentialité (préparation)

Périmètre inspecté : commit V0.4 `ec1bdfe11c403812bed986d0e67260b45ab4c1c9`.
Ne vaut ni audit exhaustif ni autorisation de publier V1.0. Revue à refaire après #39.

## Commandes ciblées

- `python3 tests/e2e/p07_041_static_checks.py` : garde-fous CSP/permissions, signatures des
  commandes sensibles, règles d'exclusion et heuristiques de secrets dans fichiers suivis.
  Aucune lecture des bases utilisateur, variables d'environnement, ni fichiers locaux non suivis.
- `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p07_041_boundaries`
- `cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml -- --nocapture`
- `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml -- --nocapture`

## Matrice de la section 6

| Cas | Preuve automatisée existante / nouvelle | Limite et validation RC |
|---|---|---|
| Liens cycliques | scanner `symlink_cycles_and_outside_targets_not_followed`, `junction_cycle_not_followed` | Lien Windows peut exiger droits ; ne pas élever. Rejouer journaux CI, vérifier résultat non simulé. |
| Fichier ouvert | `windows_locked_regular_source_refuses_before_publication_and_releases_selection` : fixture NTFS réelle, handle exclusif `share_mode(0)`, violation de partage Windows constatée indépendamment, refus de `prepare_transfer`, puis préparation possible après libération ; plan excluant un writer, identité et contenu inchangés, ni journal ni fichier cible | Nouveau test exclusivement Windows, à exécuter dans la CI ARM64 au SHA exact avant validation ; ne pas assimiler le test de renommage de répertoire ou une préparation Linux à cette preuve. Jamais sur application/jeu réel. |
| Accès refusé | scanner `permission_denied_preserves_readable_siblings`, contrôles d'ID/tri/filtre P07-041 | Le test peut signaler permission non reproductible si compte privilégié. Rejouer sur VM utilisateur standard. |
| Disque plein | `insufficient_space_incorrect_size_and_precancel_refuse_before_write`, `injected_quota_failure_reports_only_accepted_bytes` | Injection seulement ; ne pas remplir le disque réel. |
| Interruption brutale | deux tests de déconnexion simulée (P07-029), journal état terminal/incomplet | Ne pas débrancher le matériel. Rejouer et noter résultat terminal/partiel ; redémarrage sur VM avec fixture. |
| Doublons | P07-040 réel scanner/hash, revue du groupe non destructive | Rejouer parcours UI final et collision. |
| Unicode | P07-040 chemins accentués + scanner | Rejouer parcours en cible Windows. |
| Empreinte | P07-040 + `verification_refuses_same_size_different_bytes_and_keeps_source` | SHA-256 externe après copie ; ne jamais déduire succès du seul statut. |
| Entrées malformées | P07-041 : IDs inconnus, tri, pages, période, extension, contrôle, chemin relatif | Revue de toutes les nouvelles commandes S5/S6. |
| Données persistées | P07-041 cache sans contenu fixture, cache non autorisant hash, base corrompue et lien refusés | Linux teste symlink, Windows/NTFS réel vérifie reparse et ACL ; contrôler export redaction/restauration S6. |
| Secrets/confidentialité | garde-fous statiques + lecture ciblée de `commands/mod.rs` et caches | Pas de garantie historique Git ; avant publication, revue supplémentaire des commits, dépendances et contenu des artifacts. |

## Risques à suivre avant décision stable

- **Bloquant si réutilisé comme autorisation :** journal/cache stockent des chemins
  complets en SQLite locale, sans chiffrement applicatif. Le journal est un historique,
  pas une preuve d'identité actuelle. Une restauration doit reprendre une sélection
  native explicite, vérifier identité/taille/empreinte/absence de collision et ne jamais
  interpréter un chemin d'un export comme autorisation. Vérifier redaction par défaut et
  confirmation explicite si données sensibles exportées après #37.
- Le sandbox de capacité Tauri est actuellement vide ; CSP limitée au contenu local et
  IPC. Aucun chemin arbitraire dans commandes de sélection V0.4. Toute capacité ou
  nouvelle commande path/URL devra être relue avec le contrat natif après S5/S6.
- Les erreurs scanner/journal peuvent présenter des chemins locaux dans l'interface :
  ne pas publier logs, screenshots ou bases réelles. Rapport public limité aux fixtures.
- Le crate utilise des dépendances verrouillées. Exécuter un audit des dépendances
  actuel avant RC ; un audit indisponible n'est pas zéro vulnérabilité.
- Le test de noms/jetons statique est volontairement borné et heuristique ; ne valide
  pas les secrets supprimés de l'arbre mais présents dans l'historique.

## Rapport RC (encore à réaliser)

Relever SHA, architecture, OS et CI ; résultats dynamiques, tests non exécutés et
motifs ; vérification réseau/permissions/export/installation. Aucun défaut bloquant
ne doit être masqué et aucune permission administrative permanente ne doit être exigée.
Un échec redaction, écrasement ou accès hors périmètre bloque la publication stable.


## Complément P07-041 — fichier source verrouillé Windows

Le run CI de référence `51843654257` sur `bbc511587755378377a2973a59e6c03443e82d9e` est vert Windows ARM64 et Linux, mais le test nommé `nested_creation_directory_rename_and_locked_source` couvre la concurrence de renommage d'un répertoire, pas la préparation d'une copie depuis un fichier déjà ouvert exclusivement. Le nouveau test ci-dessus comble ce manque sans modifier les contrats ou permissions de production.

Recette ciblée sur Windows NTFS (runner hébergé ou fixture synthétique autorisée, sans élévation) :

```powershell
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p07_041_boundaries windows_locked_regular_source_refuses_before_publication_and_releases_selection -- --exact --nocapture
```

Attendu : `1 passed; 0 failed`, marqueur `P07-041_LOCKED_SOURCE_REAL_WINDOWS_REFUSAL_VERIFIED`. Le test ouvre un fichier **fictif** read-only avec partage nul, constate la violation de partage 32 via un second handle, refuse la préparation native, relâche le permis de sélection et les handles, puis confirme que le même fichier peut être préparé sans publication et que le plan refuse l'ouverture d'un writer concurrent. Les identifiants volume/fichier et octets de la source doivent rester inchangés ; destination vide, journal absent, aucun transfert actif. Aucune opération de copie/déplacement réelle n'est démarrée.

**État du nouveau test :** candidat non exécuté sur Windows par l'audit cloud. Ne pas le déclarer validé avant les logs CI exacts. La preuve reste une fixture de service, pas une recette WebView ou un contrôle de permissions sur les disques physiques du développeur. #41 reste ouvert tant que les autres cas et la décision DEV de sécurité ne sont pas validés. Les injections de quota/déconnexion ne prouvent pas à elles seules une coupure matérielle ou un arrêt brutal réel.

## Correctif du harnais — isolation des fixtures parallèles

La CI Windows ARM64 de la PR #549 (run 51875877154, job 160383577355,
candidat f7bbc45e4b60253d9e79e2ac0d6b9332123e47d7) a signalé une
collision de création de dossier de fixture (AlreadyExists, code 183)
avant les assertions de la recette cache/entrées malformées. Le nom
précédent reposait sur le PID et un timestamp ; deux tests parallèles
peuvent obtenir le même tick de l'horloge Windows. Ce n'est pas une
défaillance de validation des droits ou du moteur de transfert.

Le harnais ajoute une séquence atomique monotone (exhaustion refusée),
crée exclusivement le dossier et ne retente que AlreadyExists, au plus
64 fois. Un dossier qui existe déjà n'est jamais réutilisé, examiné
ou supprimé par l'allocateur. Seule une création réussie donne une
fixture possédée par son test. Les recettes existantes ne sont ni
sérialisées ni assouplies. Le test déterministe crée un candidat
collision avec sentinelle synthétique, fixe le même timestamp pour
huit threads, exige des noms distincts et des dossiers créés vides,
confirme la sentinelle intacte et le refus immédiat des autres erreurs.
Il ne nettoie que ses propres dossiers vides, sans récursion.

Marqueur attendu : P07-041_PARALLEL_FIXTURE_COLLISION_REFUSED_PASS.
La preuve Windows exige une nouvelle CI réelle au SHA corrigé, avec
les assertions cache/entrée malformée et source verrouillée toujours
exécutées. Aucun droit, code de production ou dépendance modifié.
