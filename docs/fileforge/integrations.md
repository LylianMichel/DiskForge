# P11-008 / #94 — Intégrations, autorisations et environnement de test

> Relevé historique du 24/12/2026 ; voir l’actualisation datée en fin de document pour l’état exact du 25/12/2026.

## État et sources

Documentation officielle consultée le **24 décembre 2026** ; versions ci-dessous relevées dans l'environnement cloud isolé et les fichiers verrouillés du candidat `1dcdf5b7`. Il ne s'agit pas d'une vérification sur le PC de Lylian, d'un audit exhaustif de redistribution, ni d'une livraison V2. Aucune API distante, donnée personnelle, clé, réseau privilégié ou action système utilisée. Les flags FileForge et les futures fonctionnalités restent OFF.

### Intégrations proposées et garde-fous

| Point externe | Documentation officielle | Droits, format, limites et repli |
|---|---|---|
| Tauri v2, dialogues et capacité du WebView | [Capabilities](https://v2.tauri.app/security/capabilities/), [Permissions](https://v2.tauri.app/security/permissions/) | Les capacités peuvent se cumuler ; le service Rust doit revalider les références et droits pour chaque action. Sélection et confirmation natives uniquement ; aucun chemin libre ou jeton d'autorité généré par le renderer. Actuellement aucune permission ajoutée, aucun IPC FileForge. Annulation/absence de support explicite. |
| Racines, liens NTFS, points de montage | [Microsoft Learn — reparse points](https://learn.microsoft.com/en-us/windows/desktop/FileIO/reparse-points), [reparse operations](https://learn.microsoft.com/en-us/windows/win32/fileio/reparse-point-operations), [cap-std](https://github.com/bytecodealliance/cap-std/blob/main/Cargo.toml) | Réutilisation des handles et garde-fous #81, lecture ordinaire autorisée par utilisateur, vérification identité et refus liens/hardlinks, réanalyses, chemins ambigus, protégés, réseaux et montages non pris en charge. La fixture Unicode n'est pas une preuve native. Si volume inaccessible ou absent, afficher erreur, jamais migrer/rediriger automatiquement. |
| Ouverture par association Windows — futur P11-013 | [Microsoft Learn — launching applications](https://learn.microsoft.com/en-us/windows/win32/shell/launch), [ShellExecuteExW](https://learn.microsoft.com/windows/win32/api/shellapi/nf-shellapi-shellexecuteexw) | API peut lancer une application associée et des verbes Shell ; danger d'exécution ou élévation. Jamais de commande arbitraire, de verbes libres ou de `runas`, pas d'ouverture depuis prévisualisation. Demande native explicite, référence revalidée, type autorisé, refus exécutable/scripts/associations non sûres ; absence association = proposer l'explorateur natif sans lancement automatique. Aucun appel effectivement fait. |
| Copies/publication, journal, opérations | Services existants DFU-008 et transfer ; [IFileOperation](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-ifileoperation) | Ne pas appeler IFileOperation pour contourner vérification et absence d'écrasement. Copie : plan natif, borne taille/espace, SHA-256, journal, partiel exclusif ; annulation coopérative et contrôle après opération. Aucun remplacement silencieux, suppression, déplacement effectif ni reprise automatique. |
| Corbeille Windows — futur | [IFileOperation::SetOperationFlags](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperation-setoperationflags) | Windows distingue recyclage et destruction ; disponibilité selon volume, droits et politiques locales, non garantie par un simple flag. Désactivé jusqu'à preuve que l'élément ira effectivement en corbeille, consentement et vérification ; refus si non supporté, **jamais** destruction définitive comme repli. Pas de changement de shell/association Windows. |
| Index SQLite facultatif | [SQLite FTS5](https://sqlite.org/fts5.html), [SQLite copyright](https://www.sqlite.org/copyright.html), [rusqlite](https://github.com/rusqlite/rusqlite) | FTS5 offre tokenisation/recherche mais disponibilité de compilation à vérifier (pas supposée). Stockage local app-owned, opt-in par racine, taille maximale/exclusions/effacement consentis ; paramètres SQL, migration #84 validée, cache ne donne pas autorité. Pas d'indexation de contenu ni SQLite dans ce module. Repli recherche locale bornée lorsque son ticket sera validé. |
| SMB, volumes amovibles, chemins étendus | [Microsoft Learn — symbolic links considerations](https://learn.microsoft.com/en-us/windows/win32/fileio/symbolic-link-programming-considerations) | Tests futurs dédiés uniquement en VM ou matériel autorisé. Aucun montage, partage, privilège ni protocole distant en S9 ; inconnu/refus explicite. |

Ces intégrations locales ne nécessitent aucune API tarifée, clé, quota de service ni compte supplémentaire dans ce premier périmètre. Les quotas restent des budgets locaux à spécifier/tester (pagination 1–200, historique 64, termes 64 dans le modèle actuel). Les limites réelles de filesystem, temps bloqué, espace, versions Windows, disponibilité corbeille, comportement SMB, index FTS5, fidélité des ACL/ADS et droits de redistribution restent à confirmer. Un SDK ou une API documentée n'est pas considérée fonctionnelle avant validation sur la cible.

## Outils et licences (source officielle, aucune nouvelle dépendance)

| Outil/paquet | Version constatée | Documentation/licence |
|---|---|---|
| Git | 2.56.1 (cloud) | [Git GPLv2](https://git-scm.com/about), outil de développement local |
| Rust/cargo | 1.100.1, x86_64-unknown-linux-gnu (cloud) | [Rust licences](https://rust-lang.org/policies/licenses/), [rustc/std MIT ou Apache-2.0 sauf exception](https://rustc-dev-guide.rust-lang.org/licenses.html), [Cargo lockfile](https://doc.rust-lang.org/cargo/faq.html) |
| Node/npm | v24.24.0 / 11.21.3 (cloud) | [Node MIT et notices tierces](https://github.com/nodejs/node/blob/main/README.md), [npm Artistic-2.0 et notices](https://github.com/nodejs/node/blob/main/deps/npm/LICENSE) |
| React/TS/Vite | 19.3.1 / 6.0.3 / 8.4.5 (lock) | [React MIT](https://github.com/react/react/blob/main/LICENSE) ; TypeScript/Vite déjà retenus, relevé complet des notices des versions verrouillées à finaliser avant livraison. Inutiles pour ce CLI. |
| Tauri | Rust 2.13.1 ; API 2.13.0 ; CLI 2.13.1 ; dialog 2.9.0 (lock) | [Tauri MIT/Apache-2.0](https://github.com/tauri-apps/tauri/blob/dev/LICENSE.spdx) ; les plugins ont leurs propres notices. |
| cap-std/cap-fs-ext | 4.0.3 (lock) | [upstream Cargo manifest](https://github.com/bytecodealliance/cap-std/blob/main/Cargo.toml), métadonnées des versions en cache : Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| SQLite/rusqlite | rusqlite 0.44.0, libsqlite3-sys 0.41.0 (lock) | [SQLite cœur domaine public](https://www.sqlite.org/copyright.html), [rusqlite](https://github.com/rusqlite/rusqlite) MIT selon la métadonnée du paquet verrouillé ; extensions propriétaires non incluses. |
| MSVC, SDK, WebView2 | Non vérifiés sur la machine cible | [prérequis Tauri Windows](https://v2.tauri.app/start/prerequisites/), [Microsoft téléchargements et conditions](https://visualstudio.microsoft.com/downloads/), [licences Microsoft](https://visualstudio.microsoft.com/license-terms/) : outils soumis aux termes applicables ; ne pas supposer gratuité universelle ou autorisation de redistribution. Cibles x64 et ARM64 séparées. |

Le fichier `LICENSE` du candidat était vide lors du relevé. **Le développeur doit choisir la licence du produit** et vérifier les avis de tiers/conditions de distribution des artefacts ; aucune licence n'est inventée ni modifiée ici. Les outils de développement existants ne sont pas redistribués par cet exemple. Aucun SDK supplémentaire installé pour #91–94.

## Mocks et tests

- `FixtureCatalog` et le CLI fournissent quatre entrées racine artificielles et un enfant Unicode. Aucune lecture système. Mesure inconnue, fichier vide, lien, racine étrangère, ID absent et fin de page traités distinctement.
- `fileforge_adapter_refusals.rs` utilise une implémentation de test de `FileCatalog` qui retourne accès refusé, annulé, indisponible : aucune fausse page vide ou résultat de succès.
- Futurs tests natifs : créer uniquement des dossiers dédiés à la VM/sandbox de test, fichiers déterministes et chemins Unicode, collision initiale/tardive, changements de volume, lien ou racine refusée, taille non connue, espace insuffisant, interruption, récupération journal, conservation de l'original. Aucun accès hôte monté, aucune donnée réelle, aucun privilège administrateur pour le test de base. Le test SMB éventuel requiert autorisation séparée et environnement isolé. Pas de test effectif ShellExecute/corbeille avant politique et confirmation.

Validation actuelle : exécuter les commandes de [testing.md](testing.md). Le développeur vérifie les outils sur son Windows, les permissions, licences, tarifs/conditions applicables et le périmètre d'intégration avant autorisation des adaptateurs réels.

## Actualisation du 25 décembre 2026 — dossier de préparation, PENDING

Cet addendum remplace les affirmations d'état technique du relevé historique ci-dessus. Il ne valide ni le gate #86 ni l'environnement Windows réel.

### Référence reproductible et conditions de préparation

- Relecture du commit dev `bbc511587755378377a2973a59e6c03443e82d9e`, arbre `b47f0fa53e1aa0fb7d42752fe83c83ec38213fd4`, le 25/12/2026. [PR #528](https://github.com/LylianMichel/DiskForge/pull/528), [CI PR 51842333709](https://github.com/LylianMichel/DiskForge/actions/runs/51842333709) : Linux job 160275748660 et Windows ARM64 job 160275748898 réussis, checkout de fusion synthétique `f29338c9a3bd507a6538051b886b44104288fdd6` dont l'arbre est identique à dev. [CI push dev 51843654257](https://github.com/LylianMichel/DiskForge/actions/runs/51843654257) : Linux 160280008315 et Windows ARM64 160280007988 réussis.
- Workflow `.github/workflows/ci.yml` : Ubuntu et Windows 11 VS2026 ARM, Node 22 (version de configuration), npm ci, Rust stable (rustc 1.101.0 constaté dans CI PR), contrats TypeScript/Rust, fixtures isolées, compilation Tauri ARM64 sans installateur. Le succès ne certifie pas les versions des outils chez le développeur, Windows x64, une installation neuve ou un test matériel.
- Capacités Tauri `src-tauri/capabilities/default.json` : fenêtre main, permissions de plugin vides ; CSP `connect-src ipc: http://ipc.localhost`. Cela ne désactive pas les commandes Rust enregistrées dans `src-tauri/src/lib.rs` : chaque commande doit vérifier l'origine, la session, l'identité et le scope au besoin. `moduleRegistry.ts` conserve FileForge, SyncForge, pairing, remote delete et backup versions OFF. `QUEUE_RUNTIME_ALLOWED=false`, `HOST_RUNTIME_ALLOWED=false`; aucun basculement de ces constantes ici. Le mode cible désactivé n'est pas assimilable à une fonctionnalité livrée.
- Tarifs : aucun fournisseur payant, compte, API à quota commercial ou coût engagé pour les fixtures locales. GitHub Actions relève des conditions/quota du compte et de la visibilité du dépôt ; le solde de minutes, stockage artefacts et coût futur ne sont pas établis. [Tarification GitHub Actions](https://docs.github.com/en/billing/managing-billing-for-your-products/managing-billing-for-github-actions/about-billing-for-github-actions). Les SDK/compilateurs, Windows, WebView2, éventuelle VM Windows et éventuelle redistribution restent soumis aux droits applicables ; voir [conditions Visual Studio](https://visualstudio.microsoft.com/license-terms/) et [WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution). Aucun achat/compte/installation supplémentaire autorisé par ce document.
- Les sources tierces sont consultées en lecture seule : les licences des versions ci-dessous proviennent des manifestes/avis des paquets locaux en cache ou de métadonnées des registres officiels exactes. Cela ne constitue ni revue exhaustive des transitives, ni preuve du droit de distribuer les SDK, graphismes ou autres actifs ; `LICENSE` du produit reste vide, choix utilisateur tous droits réservés pour le moment. Ne pas ajouter de licence ou diffuser. Préparer séparément inventaire SBOM et notices tierces avant toute diffusion.

| Dépendances natives communes (Cargo.lock et manifestes) | Licence SPDX déclarée |
|---|---|
| cap-std / cap-fs-ext 4.0.3 ([manifestes upstream](https://github.com/bytecodealliance/cap-std/blob/main/Cargo.toml)) | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT (cache exact) |
| sha2 0.11.3, serde 1.0.230, serde_json 1.0.157 ([registre Cargo](https://crates.io/)) | MIT OR Apache-2.0 (cache exact) |
| [rusqlite 0.44.0](https://crates.io/crates/rusqlite/0.44.0), [libsqlite3-sys 0.41.0](https://crates.io/api/v1/crates/libsqlite3-sys/0.41.0), SQLite bundled | MIT (SQLite cœur : domaine public, [conditions](https://sqlite.org/copyright.html)) |
| sysinfo 0.40.5 (hors Windows) | MIT (cache exact) |
| [windows-sys 0.61.2](https://crates.io/api/v1/crates/windows-sys/0.61.2) (Windows) | MIT OR Apache-2.0 |
| [tauri 2.13.1](https://crates.io/api/v1/crates/tauri/2.13.1), [tauri-build 2.8.1](https://crates.io/api/v1/crates/tauri-build/2.8.1), [tauri-plugin-dialog 2.9.0](https://crates.io/api/v1/crates/tauri-plugin-dialog/2.9.0) | Apache-2.0 OR MIT |

### Validation DEV demandée (préparation seulement)

Confirmer le périmètre : documentation, versions verrouillées et conditions d'usage des outils, préparation d'un environnement cloud/VM de test isolé avec données synthétiques uniquement, sans installation ni accès au PC personnel, compte supplémentaire, dépense, service, exposition LAN/WAN, ouverture de port, activation des modules, transfert de données personnelles ou redistribution. Les droits de diffusion, conditions tarifaires de services futurs, environnement Windows physique et autorisations d'exploitation restent à valider séparément. Cette confirmation n'autorise aucun GO fonctionnel et ne clôt aucun gate de sprint.

### Inventaire frontend verrouillé (registre officiel npm)

Licences des dix-huit dépendances directes de `package-lock.json`, vérifiées sur les métadonnées de version exacte de [registry.npmjs.org](https://registry.npmjs.org/) ; notices transitives et droits des assets non certifiés.

| Paquets / versions | Licence |
|---|---|
| @fontsource-variable/geist et geist-mono 5.3.1 | OFL-1.1 |
| @tauri-apps/api 2.13.0, @tauri-apps/cli 2.13.1 | Apache-2.0 OR MIT |
| lucide-react 1.96.0 | ISC |
| react / react-dom 19.3.1 | MIT |
| @tailwindcss/container-queries 0.1.1, @tailwindcss/forms 0.5.11 | MIT |
| @types/react 19.3.4, @types/react-dom 19.3.0 | MIT |
| @vitejs/plugin-react 6.4.0, autoprefixer 10.7.1, jsdom 31.3.0, postcss 8.5.35, tailwindcss 3.4.17, vite 8.4.5 | MIT |
| typescript 6.0.3 | Apache-2.0 |

### État effectif et preuves de test du périmètre

- Catalogue natif : `choose_fileforge_root`, `fileforge_list`, `fileforge_inspect`, `fileforge_breadcrumb`, `fileforge_close`, sélection/révocation volume, recherche opt-in (enable/query/cancel/exclusion/clear), layout load/save/clear et opérations candidates sont enregistrées. Les dialogues sont natifs ; le renderer ne doit pas obtenir d'autorité en forgeant un chemin. Le layout ne devient utilisable qu'après nouvelle sélection de racine. Le support Windows des liens et identités est conservateur ; aucun élargissement de racine implicite.
- Recherche/SQLite : rusqlite bundled est présent, les caches et métadonnées locales ne confèrent pas autorité. Ne pas déduire disponibilité FTS5 de SQLite seul. Pas d'indexation de secrets ni scan illimité ; quotas, purge et rétention restent à éprouver sur la cible.
- La CI PR Linux montre explicitement les tests `FileForge natif: choix explicite, deux panneaux et révocation, aucun secours fixture`, `FileForge : invalidation exacte des analyses, réponses tardives refusées, cache historique et scan récent préservé`, `FileForge metadata and breadcrumb use scoped identifiers, refuse malformed responses and stale results`, `Historique FileForge natif : relecture, refus, branchement, onglets/panneaux et révocation`, `FileForge file candidate : explicit add/dispatch/cancel, exact observation, no automatic copy`, `FileForge layout is opt-in and restores only after a fresh explicit root selection`, `strict FileForge layout wire rejects invalid rows and non-metadata properties`, `FileForge volumes : inventaire seul, sélection confirmée, catalogue et scan commun`.
- Les deux jobs PR contiennent `path_policy::tests::raw_windows_syntax_never_normalizes_dot_segments`, `path_policy::tests::synthetic_metadata_link_reparse_missing_and_unknown_fail_closed`, `path_policy::tests::native_syntax_rejects_unrepresentable_and_relative`, `transfer::tests::disconnected_destination_at_publication_is_journaled_and_source_is_preserved`, `transfer::tests::same_session_pause_resumes_verified_fixture_and_revalidates_exact_handles`, `transfer::tests::journal_records_cancellation_and_does_not_publish`, `same_root_live_only_no_reuse_after_cache_or_reselection` et `duplicate_jump_refuses_wrong_job_member_cache_and_unselected_root`.
- Tests DOM, fixtures noyau et compilation ne prouvent pas l'association ShellExecute ni la destination réelle de corbeille, SMB/ACL/ADS, le retrait USB physique, les droits sur dossiers personnels, la persistance après arrêt brutal, ou les recettes graphiques natives. Prévoir VM/Windows autorisé, deux dossiers synthétiques bornés distincts, contenu déterministe, tests d'annulation et d'échec sans publication ; refus sans repli automatique. Ne pas exécuter aujourd'hui sur PC, ni ouvrir fichier/association, créer partage ou activer la file. Le gate #86 demeure indépendant et PENDING ; #94 est un dossier préparatoire, aucun GO.
