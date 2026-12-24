# P07-037 — Rapports et restauration assistée

Ticket #37, sprint 6. L'intégration suit les jalons #34–36, puis la CI Windows et l'essai sur une fixture locale.

## Périmètre exact

Les 100 dernières lignes du journal de copies locales sont affichées. Chaque ligne affiche un identifiant, la date enregistrée, le nombre d'octets copiés et le statut historique. Un statut `published` prouve la publication d'une copie à l'époque du journal, pas l'intégrité actuelle du fichier.

L'export JSON/CSV ne contient que le schéma versionné, l'identifiant local, l'opération (`copy`), la taille, les octets copiés, un statut appartenant à une liste fermée, l'horodatage et l'éligibilité historique à un contrôle de restauration. Il ne contient aucun chemin, nom de fichier, empreinte SHA-256, contenu ou message d'erreur brut. Il est donc volontairement limité ; tailles et dates peuvent néanmoins être des informations privées. Aucun réseau ni partage. Le CSV n'a aucun champ textuel contrôlé par un nom de fichier : aucune formule injectée via une cellule.

L'export concerne uniquement la ligne explicitement choisie. Le dossier local NTFS est sélectionné dans la fenêtre native, avec confirmation native du nom de fichier. Aucun remplacement : création exclusive d'un partiel identifié, écriture/synchronisation, relecture SHA-256, revalidation du dossier sélectionné et de l’identité du partiel, puis publication par renommage du handle avec refus de remplacement. Les chemins affichés refusent les caractères de contrôle et directionnels ambigus. Si l'opération échoue, vérifier manuellement le partiel, jamais de suppression automatique.

## Restauration

Le rapport n'est **pas** une sauvegarde et ne peut pas être importé comme instruction de restauration. Une copie réellement publiée, avec SHA-256 valide, même nombre d'octets copiés que prévu, sans erreur ni partiel et d'au plus 1 Gio peut être examinée. L'indicateur « À vérifier » ne garantit pas que la sauvegarde existe.

- Choisir le fichier de sauvegarde (nom correspondant à celui observé dans le journal) et un dossier NTFS **vide**. Dossiers protégés, racines, liens, alias de lecteur, fichiers système ou à attributs incompatibles sont refusés par les primitives natives de transfert.
- Vérifier taille et SHA-256 historique sur le handle de sauvegarde ouvert en lecture seule, sans partage d'écriture/suppression. Confirmer explicitement l'aperçu natif.
- Revalider identité de la sauvegarde et dossier cible, marge d'espace et absence de collision. Journaliser et exécuter une nouvelle copie par blocs ; vérifier les deux handles, puis vérifier le partiel contre le SHA-256 historique avant sa publication. Juste avant publication, le dossier doit encore ne contenir que le partiel attendu, d’identité vérifiée. Le contrôle de dossier vide est un instantané, pas une exclusion atomique des autres applications ; le refus de remplacement reste garanti par la primitive de publication.
- La sauvegarde et le fichier initial restent intacts. Le journal de transfert enregistre la nouvelle copie, non une nouvelle catégorie d'opération. Aucun retour automatique au chemin d'origine, aucun écrasement, aucune suppression, aucun déplacement réel de jeu/app, aucun accès privilégié, aucune restauration d'ACL, de flux secondaires ou de répertoires.
- Pas de reprise, annulation en cours, ni import de rapport dans ce ticket. La confirmation native peut être annulée avant l'écriture. Taille limitée à 1 Gio pour une opération bornée ; un accès système bloqué peut encore retarder son terme.

## Contrat d'intégration après les tickets précédents

La branche préparatoire contient les six fichiers dédiés et des ajouts centraux ont été validés localement sur le head #31. Après intégration des dépendances #34–36 sur `dev`, adapter les ajouts minimaux suivants au code alors présent, sans réécrire les routes, les IPC et les tests des autres tickets :

1. `crates/diskforge-native/src/transfer.rs` : ajouter `pub mod reports;`. Le module enfant réutilise les frontières handle/NTFS, journal, copie et SHA-256 du parent. Aucun changement de Cargo.toml/lock.
2. `src-tauri/src/commands/mod.rs` : ajouter `mod reports;` et faire passer les trois commandes à l'intégrateur de la façon usuelle Tauri (par ex. `pub(crate) mod reports;` puis utiliser leur chemin complet dans le handler). `src-tauri/src/lib.rs` : dans `tauri::generate_handler![...]`, ajouter `commands::reports::list_reports`, `commands::reports::export_report`, `commands::reports::restore_report`. Le `NativeTransferState` géré existe déjà et sérialise la sélection avec les transferts. Les commandes acceptent seulement l'ID/format, aucun chemin depuis le renderer.
3. `src/stitch/nativeApi.ts` : importer `{ reportsApi, type ReportsApi }` de `./reportsApi`. Ajouter `reportsApi?: ReportsApi;` à `NativeApi` et `reportsApi,` à l'instance `nativeApi`; les fixtures anciennes peuvent omettre ce champ.
4. `src/stitch/useNative.ts` : ajouter `reportsApi: api?.reportsApi ?? null` dans l'objet retourné.
5. `src/stitch/viewState.ts` : ajout du routeur `"rapports"` au type Page. `src/App.tsx` : importer `ReportsDemo` depuis `./stitch/NativeReports`, ajouter `rapports: ReportsDemo` à `pages`. `src/stitch/Sidebar.tsx` : ajouter lien `#/rapports` « Rapports et restauration » avec icône locale (p. ex. `FileSpreadsheet`), état actif et accessibilité comme les autres liens.
6. `src/stitch/NativeScreens.tsx` : importer `NativeReports`; ajouter `rapports: "Rapports et restauration"` à `labels`, le cas `page === "rapports"` à `supported` (sans l'ajouter à `scanSupported`), rendre `<NativeReports api={state.reportsApi}/>` pour cette route.
7. Agréger les tests avec `node --test --test-concurrency=1 "tests/frontend/*.test.mjs"`. Le glob cité est géré par Node 22 et évite les oublis de nouveaux fichiers (notamment ceux du #33) ; l'exécution séquentielle empêche les suites Vite/DOM de se disputer les caches. Vérifier que les tests des autres tickets restent présents. Référence : https://nodejs.org/docs/latest-v22.x/api/test.html#running-tests-from-the-command-line.

## Scénarios de validation

- Tests Rust portables : allowlist JSON/CSV, statut invalide/injection, éligibilité historique stricte, empreinte absente ou invalide, erreur, taille incohérente/limite.
- Tests Rust Windows : publication d'une fixture, export JSON et CSV dans un dossier de test, seconde exportation refusée, aucune fuite de nom/chemin ; sauvegarde erronée et dossier non vide refusés sans écrire, vraie copie de restauration dans un dossier vide, source/sauvegarde/target identiques et nouvelle tentative refusée.
- Tests React DOM : filtre/ID, sélection obligatoire, sortie annulée, refus avant confirmation, résultat incertain explicite, copie publiée, démo désactivée.
- Après CI native : tester l'application Windows sur un fichier texte artificiel créé pour ce test, sur des dossiers NTFS créés exprès. Faire une copie vérifiée par Transfert, sélectionner le rapport, exporter vers un dossier vide puis recommencer (collision refusée), vérifier le contenu JSON et CSV (aucun chemin). Restaurer dans un autre dossier vide et comparer les trois hashes SHA-256. Essayer de restaurer avec un mauvais fichier de même nom et taille dans un autre dossier ; refuser, aucune publication. Tester l'annulation de la confirmation native. Ne pas utiliser de données personnelles ou de fichier système.

La preuve CI Windows ARM64 et cette validation cible restent indispensables : ne pas confondre compilation/type-check Linux ou test DOM avec opération native exécutée.

### Preuves de préparation (24/12/2026, ordinateur cloud Linux)

- Avec le module de rapport attaché temporairement au crate natif : 34/34 tests Rust natifs portables passés, dont trois nouveaux tests de rapport.
- Contrôle de types de la bibliothèque native et des tests avec la cible `aarch64-pc-windows-msvc` : réussi (`cargo check --locked --tests`, SQLite système pour contrôle de types uniquement ; aucune exécution Windows).
- Raccordement frontend temporaire conforme au contrat ci-dessus : `npm run build` (TypeScript et Vite) réussi ; `node --test tests/frontend/reports.test.mjs` réussi (1 scénario DOM couvrant composant, interactions et route App réelle en natif simulé et en démo).
- Capture navigateur non obtenue : exécutable Chromium indisponible sur le cloud. Les tests de Windows réels, la compilation Tauri Windows intégrée, le parcours final natif et la CI après rattachement au dev à jour restent à réaliser.

### Raccordement anticipé sur le head #31 (24/12/2026)

Le raccordement local explicite a été préparé sur `2faf6b67f700cd55993091fedda35bd0aee7c43e` ; il conserve la page Jeux, son adaptateur, la politique client native et toutes les commandes antérieures. Le nouvel écran est accessible par `#/rapports` dans les deux modes. Les trois commandes natives sont enregistrées ; aucun nouveau chemin IPC fourni par le renderer. L'agrégat frontend découvre les deux fichiers de tests sans remplacer la suite Jeux.

**Preuves locales réalisées sur ce head :** `cargo fmt --check` (crate natif + Tauri) ; 51/51 tests Rust natifs portables incluant Jeux/politique/rapports ; cargo check ARM64 des tests du crate natif réussi (contrôle de types, pas d'exécution Windows) ; `npm run build` réussi ; `npm run test:frontend` 8/8 réussi (7 scénarios existants dont Jeux et 1 scénario rapport intégré). Les avertissements Linux préexistants sur les fonctions Windows de lecture de manifestes Jeux ne sont pas modifiés.

Le full build Tauri Windows, l'exécution native ARM64 (y compris les deux tests d'export/restauration Windows), reprise fidèle visuelle sur appareil et la validation finale après #36 restent à effectuer. Aucun raccordement de cette préparation n'a été poussé avant validation des dépendances.
