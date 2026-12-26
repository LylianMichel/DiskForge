# P07-041 — Vérification droits, erreurs et confidentialité

Périmètre initial V0.4 : `ec1bdfe11c403812bed986d0e67260b45ab4c1c9`.
Actualisation documentaire au 26/12/2026 : preuves relevées jusqu’à
la fusion #552, dev `3b2f74999f2bb7df39f22ada17909ef0b6d14a82`,
arbre `75fac9486a8eb9622b9c3807401d41accf96430d`. Les preuves
ci-dessous distinguent le SHA réellement testé, le SHA de fusion et
les contrôles de dépendances initial et actualisé. Ni audit exhaustif, ni GO de
publication stable V1.0, ni autorisation de changer les droits du PC.

## Commandes ciblées

- `python3 tests/e2e/p07_041_static_checks.py` : garde-fous CSP/permissions,
  signatures des commandes sensibles, règles d'exclusion et heuristiques
  de secrets dans les fichiers suivis ; aucune lecture des bases utilisateur,
  variables d'environnement, ni fichiers locaux non suivis.
- `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --test p07_041_boundaries`
- `cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml -- --nocapture`
- `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml`

Le workflow CI public exécute les suites Rust scanner/natif sur Windows
ARM64 et Linux, et les vérifications statiques sur Linux. Un succès de
runner hébergé n'est pas une installation ou un parcours graphique sur
Windows propre, ni une recette sur les disques physiques du développeur.

## Preuves CI des trois compléments fusionnés

| Cas / PR | Head candidat, SHA synthétique testé et run (tentative 1) | Résultat et commit de fusion dev |
|---|---|---|
| Fichier source verrouillé [#533](https://github.com/LylianMichel/DiskForge/pull/533) | `5410c154848c9769e957ad2111ae416c06f898c0` ; synthétique `43cee42ec56acd8a7cebdbbc574d9fd14f26d16b` — [CI 51854661045](https://github.com/LylianMichel/DiskForge/actions/runs/51854661045), [Windows ARM64](https://github.com/LylianMichel/DiskForge/actions/runs/51854661045/job/160315356022) et [Linux](https://github.com/LylianMichel/DiskForge/actions/runs/51854661045/job/160315356460) | Succès 2/2 ; fusion `7be0eee35c58b503771f485c6692d9a205394c24`. Test Windows relevé : `windows_locked_regular_source_refuses_before_publication_and_releases_selection ... ok`. |
| Refus DACL et restauration [#538](https://github.com/LylianMichel/DiskForge/pull/538) | `5f68b1efaf288aceeda001600747b07778eac497` ; synthétique `040866a49355eecbe0e1ba2dc59734edeee1f551` — [CI 51860336313](https://github.com/LylianMichel/DiskForge/actions/runs/51860336313), [Windows ARM64](https://github.com/LylianMichel/DiskForge/actions/runs/51860336313/job/160333589652) et [Linux](https://github.com/LylianMichel/DiskForge/actions/runs/51860336313/job/160333589911) | Succès 2/2 ; fusion `53a1438d53db37c4ac275d790e1c3c0e5152e6a3`. Marqueur Windows relevé : `WINDOWS_FIXTURE_ACL_DENIAL_AND_RESTORE_PASS`. |
| Interruption brutale de processus [#543](https://github.com/LylianMichel/DiskForge/pull/543) | `632be5b1712e68c6428c2e4d5c668cbb646cfe1d` ; synthétique `86f1adf6ddf81facec72e8f34622a7406de76b18` — [CI 51867556552](https://github.com/LylianMichel/DiskForge/actions/runs/51867556552), [Windows ARM64](https://github.com/LylianMichel/DiskForge/actions/runs/51867556552/job/160356729853) et [Linux](https://github.com/LylianMichel/DiskForge/actions/runs/51867556552/job/160356730137) | Succès 2/2 ; sur les deux jobs, le test `transfer::operations::tests::abrupt_child_termination_preserves_uncertain_journal_and_source` a été relevé `ok`. Fusion `044f4ecdadcb2c2bfac8f6a24216c2d47bbd994f`. |

Métadonnées des runs/PR et deux checkouts synthétiques vérifiés par l'API
GitHub ; marqueurs et lignes de test relevés dans les logs des jobs exacts.
Le workflow [CI du commit de référence](https://github.com/LylianMichel/DiskForge/blob/044f4ecdadcb2c2bfac8f6a24216c2d47bbd994f/.github/workflows/ci.yml)
confirme les commandes. Aucun compteur non observé n'est déduit. Le
[run push 51868538852](https://github.com/LylianMichel/DiskForge/actions/runs/51868538852)
sur dev a terminé avec Linux réussi et Windows annulé ; il ne constitue
pas une double validation supplémentaire. Les trois CI de PR ci-dessus
ont bien chacune réussi sur le SHA synthétique exact.

### Ce que démontrent les fixtures

- **Fichier ouvert (#533)** : test non ignoré Windows
  `windows_locked_regular_source_refuses_before_publication_and_releases_selection`
  dans `crates/diskforge-native/tests/p07_041_boundaries.rs`. Un fichier
  fictif ouvert en lecture seule et partage nul produit indépendamment
  une vraie violation de partage Windows (32). La préparation native
  refuse sans destination, journal ni transfert actif. Après libération
  du permis et du handle, la même source peut être préparée ; un writer
  concurrent est refusé. L'identité volume/fichier et les octets sont
  inchangés ; aucune copie n'est démarrée. Le run antérieur
  [51843654257](https://github.com/LylianMichel/DiskForge/actions/runs/51843654257)
  (`bbc511587755378377a2973a59e6c03443e82d9e`) couvrait une autre
  concurrence de renommage de répertoire ; #533 complète réellement
  ce manque. Aucun verrou testé sur un fichier ou jeu réel.
- **Accès refusé (#538)** : `windows_list_permission_denied_preserves_readable_siblings`
  dans `crates/diskforge-scanner/tests/platform_qa.rs`. Sur le seul
  sous-répertoire fictif neuf, préflight de sauvegarde/restauration de
  la DACL, sans élévation demandée et sans changement d'owner/group/SACL ;
  le contrôle indépendant compare les octets exacts de la DACL avant
  déni, après preflight et après restauration. Un refus réel d'énumération
  du sous-dossier est constaté ; le scan signale le refus, garde le
  fichier frère accessible, n'affiche pas un total complet inventé, puis
  le scan après restauration redevient complet (14 octets synthétiques).
  Aucune ACL système, volume ou donnée existante modifiée. Ceci ne vaut
  pas une recette exhaustive sur un compte Windows standard en VM propre.
- **Interruption de processus (#543)** : deux vrais enfants libtest
  isolés, terminés de force seulement après checkpoint (copie en cours,
  puis état vérifié juste avant publication). Réouverture du journal à
  deux reprises sans reprise automatique : état `NeedsReview`,
  source, partiel et sentinelle fictifs préservés, aucune destination
  publiée. Le nombre d'octets durablement observé reste celui du journal,
  sans inventer la progression en cours. Les preuves Linux locales
  décrites dans #543 (3/3 répétitions et 204/204 tests lib) sont
  distinctes des jobs CI. Cette preuve est une **terminaison d'un
  processus de fixture**, pas une coupure électrique, arrêt OS,
  déconnexion physique du disque, crash matériel ou recette de
  redémarrage d'une machine propre.

## Matrice de la section 6

| Cas | Preuve automatisée existante / nouvelle | Limite et validation RC |
|---|---|---|
| Liens cycliques | scanner `symlink_cycles_and_outside_targets_not_followed`, `junction_cycle_not_followed` | Lien Windows peut exiger droits ; ne pas élever. Rejouer journaux CI, vérifier résultat non simulé. |
| Fichier ouvert | #533 : fixture Windows NTFS, violation de partage, refus avant préparation/publication, libération et identité préservées | Prouvé sur runner ARM64, pas de test sur un fichier d'application/jeu ni contexte utilisateur réel. |
| Accès refusé | #538 : refus DACL réel, restauration exacte sans privilège spécial ; scanner `permission_denied_preserves_readable_siblings`, contrôles d'ID/tri/filtre P07-041 | Le test Unix peut signaler permission non reproductible si compte privilégié. Recette Windows compte standard en VM propre restante. |
| Disque plein | `insufficient_space_incorrect_size_and_precancel_refuse_before_write`, `injected_quota_failure_reports_only_accepted_bytes` | Injection seulement, pas de disque réellement plein ; ne jamais remplir le disque réel. |
| Interruption brutale | #543 : deux vrais checkpoints de processus enfant + deux réouvertures journal ; deux tests déconnexion simulée P07-029 | Aucun arrêt OS, débranchement ni power loss réel ; recette redémarrage/environnement propre distincte. |
| Doublons | P07-040 réel scanner/hash, revue du groupe non destructive | Rejouer parcours UI final et collision. |
| Unicode | P07-040 chemins accentués + scanner | Rejouer parcours en cible Windows. |
| Empreinte | P07-040 + `verification_refuses_same_size_different_bytes_and_keeps_source` | SHA-256 externe après copie ; ne jamais déduire succès du seul statut. |
| Entrées malformées | P07-041 : IDs inconnus, tri, pages, période, extension, contrôle, chemin relatif | Revue des nouvelles commandes et de chaque frontière IPC. |
| Données persistées | P07-041 cache sans contenu fixture, cache non autorisant hash, base corrompue et lien refusés | Linux teste symlink, Windows/NTFS teste reparse et ACL ; contrôler export redaction/restauration et données persistantes. |
| Secrets/confidentialité | Garde-fous statiques et audit borné ci-dessous | Pas d'assurance historique Git ; vérifier notamment commits hors couverture, binaires et artifacts avant release. |

## Audit des dépendances et confidentialité : état borné

Relevé initial du 25/12/2026, dev
`4446eac3465dff2b292ca4918c9bbb714e73eee7` (fusion #535), **antérieur**
au commit documentaire. Il porte sur les lockfiles publics uniquement ;
pas d'installation de paquets, aucun script de projet lancé.

- Rust : `cargo-audit 0.23.0`, base officielle
  [RustSec advisory-db](https://github.com/RustSec/advisory-db) au commit
  `bc59f0e1a3b483937cc168f612e1fee83e0216ec` (daté 24/12/2026,
  1691 avis chargés). Commandes `cargo audit --file <Cargo.lock> --db
  <base officielle> --no-fetch --no-yanked --json --deny warnings`,
  aucun avis ignoré ni filtre OS/architecture. Les six lockfiles
  (`src-tauri`, `crates/diskforge-homecloud`, `diskforge-native`,
  `diskforge-scanner`, `diskforge-domain`, `exercises/size-demo`)
  n'ont retourné **aucune vulnérabilité connue recensée dans cette base**.
  Un avis de maintenance unique apparaît dans deux graphes
  (HomeCloud et Tauri) : deux avertissements, deux sorties non nulles
  sous `--deny warnings`, quatre sorties nulles. Le contrôle distinct
  des versions retirées (yanked) était **incomplet** : 240 recherches
  de paquets manquantes dans l'index local ; résultat inconnu, à rejouer
  avec un index à jour. Pas de preuve d'absence de vulnérabilité inconnue
  ou non recensée.
- npm : audit du lockfile interrogé auprès du registre officiel,
  réponse HTTP 200 / sortie 0, 174 dépendances signalées, aucun avis
  connu retourné à cette date. Ce résultat ponctuel ne vaut ni audit
  code ni validation des builds/installeurs.
- [RUSTSEC-2025-0134](https://rustsec.org/advisories/RUSTSEC-2025-0134.html)
  signale que `rustls-pemfile 2.2.0` n'est plus maintenu : recommandation
  de migrer vers le parseur PEM sous-jacent de `rustls-pki-types`.
  Il s'agit d'un signal de maintenance, pas d'une vulnérabilité
  connue démontrée par cet avis. La correction
  [#552](https://github.com/LylianMichel/DiskForge/pull/552) retire ce
  composant, protège les DER temporaires avant leur remise au parseur
  et conserve les refus et limites TLS. Head cumulatif
  `f7dc1055bba9a06fae3f44d9bd899cc8bfb60721`, checkout synthétique
  `a7ccd146d116335efa31c7ea9f4fca9454927bd5`,
  [CI 51880618732](https://github.com/LylianMichel/DiskForge/actions/runs/51880618732)
  réussie sur [Linux](https://github.com/LylianMichel/DiskForge/actions/runs/51880618732/job/160398857633)
  et [Windows ARM64](https://github.com/LylianMichel/DiskForge/actions/runs/51880618732/job/160398857952).
  Le log Linux donne 91 tests unitaires réussis, deux tests enfants
  ignorés par le harnais normal, 11 tests d’intégration TLS locale et
  2 tests CLI réussis (104 résultats positifs distincts). Le test
  `pem_migration_actual_tls_chain_and_reject_mixed_duplicate_or_malformed`
  a réussi. Le log Windows confirme build et garde-fous du runtime
  HomeCloud, pas une activation serveur Windows. Le code comporte
  encore des avertissements de compilation (code inutilisé sous
  Windows) distincts d’un avis de dépendance. Fusion
  `3b2f74999f2bb7df39f22ada17909ef0b6d14a82`, arbre identique au
  checkout testé. Aucun changement de droits, réseau ou activation
  déduit de cette correction.

### Réaudit des lockfiles après correction

Les sept SHA-256 du relevé cumulatif ont été comparés indépendamment
aux blobs Git de dev après la fusion #552 : correspondance **7/7**.

| Lockfile | SHA-256 audité et intégré |
|---|---|
| `crates/diskforge-domain/Cargo.lock` | `97929ee288b883a131bc8e975099a7cc24396237945748101d3c686ff81b9a5e` |
| `crates/diskforge-homecloud/Cargo.lock` | `0258772f1dee64eb776eaefaeeb957b8f112287275c98e0c7e9413a99ccb562b` |
| `crates/diskforge-native/Cargo.lock` | `bd74242667a2892ab4158269c0ba87f7343002d5a8079d22ec96e5551487db64` |
| `crates/diskforge-scanner/Cargo.lock` | `8d4645bc9624d5aa9dde83b682153d19010512b9dcd8199790f547cd10e8856c` |
| `exercises/size-demo/Cargo.lock` | `e90e9b686542516c85c7475cb8305bb302e79600f175178429e5502d67b6d281` |
| `package-lock.json` | `a71c2e0132e1c99e055ed24aab81dd3409ec507461b4ab8c91cd8bd7eece5b25` |
| `src-tauri/Cargo.lock` | `83afdaba2641eb75f06851370afc54dc54994d9401f57e16c3d159ee50edf3d6` |

- RustSec : même base officielle (commit indiqué plus haut), outil
  cargo-audit 0.23.0, archive officielle vérifiée par SHA-256
  `b77993532b253fcbf550996d7716465ec3d734d4e74e7f87bfb65a19add0fb59`.
  Six audits lock-only avec `--no-fetch --no-yanked --json --deny warnings`
  : six sorties 0, aucune vulnérabilité connue ni avertissement RustSec
  recensé. Contrôle yanked **non exécuté** lors de ce réaudit.
- npm : `npm audit --json --package-lock-only --ignore-scripts` auprès
  du registre officiel, sortie 0, 174 dépendances signalées, 0
  vulnérabilité connue retournée à la date du relevé. Aucun script ni
  paquet installé pour cet audit. Les résultats restent ponctuels et
  ne garantissent pas l’absence de vulnérabilité non recensée.

- Confidentialité Git : heuristiques ciblées sur 50 commits accessibles
  (clone peu profond), 794 blobs texte examinés, 16 blobs binaires non
  examinés, 720 chemins texte actuels. Aucune correspondance de valeur
  de secret confirmée dans le texte examiné ; un candidat de nom sensible
  était un message d'aide statique sans interpolation. Des métadonnées
  publiques d'auteur restent observables ; aucune adresse ou valeur
  n'est reproduite ici, aucune réécriture historique autorisée.
  Historique plus ancien, autres branches, binaires, artifacts générés,
  caches, environnements, sources privées/non suivies, journaux réels
  et contenu des fichiers d'environnement restent hors périmètre.
  Ce contrôle n'est pas une certification d'absence de secret.

## Risques à suivre avant décision stable

- **Bloquant si réutilisé comme autorisation :** journal/cache stockent
  des chemins complets en SQLite locale, sans chiffrement applicatif.
  Le journal est un historique, pas une preuve d'identité actuelle.
  Une restauration doit reprendre une sélection native explicite,
  vérifier identité/taille/empreinte/absence de collision et ne jamais
  interpréter un chemin d'un export comme autorisation. Vérifier
  redaction par défaut et confirmation explicite si données sensibles
  exportées après #37.
- Le sandbox de capacité Tauri reste borné ; CSP limitée au contenu local
  et IPC, commandes sensibles relues selon le contrat natif. Toute
  capacité ou nouvelle commande path/URL doit être vérifiée. Le motif
  statique de secrets est volontairement borné et heuristique ; ne valide
  pas les secrets supprimés de l'arbre mais présents dans l'historique.
- Les erreurs scanner/journal peuvent présenter des chemins locaux dans
  l'interface : ne pas publier logs, screenshots ou bases réelles.
  Rapport public limité aux fixtures.
- Réaudit actualisé sur le code et les lockfiles effectivement livrés,
  contrôle yanked/index, couverture de l'historique et des artifacts,
  droits, licences et vérification redaction/restauration restent des
  conditions de RC. Un audit indisponible n'est pas zéro vulnérabilité.

## Décisions et recettes restantes (GO non acquis)

Au relevé, [#39](https://github.com/LylianMichel/DiskForge/issues/39),
[#41](https://github.com/LylianMichel/DiskForge/issues/41),
[#42](https://github.com/LylianMichel/DiskForge/issues/42),
[#43](https://github.com/LylianMichel/DiskForge/issues/43) et
[#44](https://github.com/LylianMichel/DiskForge/issues/44) restent ouverts.
Les trois compléments verts ne sont pas un GO DEV.

- #39 : critère du jalon réel (rapport/déplacement vérifiés sans supprimer
  de fichiers système), décision DEV et validation sur cible. La copie
  avec conservation de la source ne prouve pas un déplacement littéral.
- #41 : réaudit de dépendances #552 effectué sur les lockfiles intégrés ;
  restent arbitrage des anomalies et limites de sécurité, contrôle
  yanked/index et recettes de confidentialité, refus, export et
  restauration. Ne pas fermer pour atteindre un pourcentage.
- #42 : build et installation propre sur machine/VM dédiée, démarrage,
  arrêt, désinstallation, données persistantes, restauration ; aucun
  équivalent prouvé par un runner CI ou une fixture de processus.
  Voir la preuve NSIS limitée ci-dessous.
- #43 : documentation/notes/version et vérification des licences et
  résultats réellement obtenus, sans inventer des droits de diffusion.
- #44 : décision explicite stable ou bêta, aucun tag/publication sans
  critères satisfaits et approbation DEV.

Pas d'arrêt OS/coupure/disque plein matériel ou de recette VM propre
déclarés réussis. Relever SHA, architecture, OS et CI de la RC finale,
résultats dynamiques, tests non exécutés et motifs. Un échec de redaction,
écrasement ou accès hors périmètre bloque la publication stable ; aucune
permission administrative permanente exigée.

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
La nouvelle [CI 51876895536](https://github.com/LylianMichel/DiskForge/actions/runs/51876895536)
sur le head `a6de333ab641ad51542e7b81c4f8cea63298221f`, synthétique
`fecc3559bbca7a807f1aeba7ab3e7b9650d94b2f`, est réussie sur Linux et
Windows ARM64. Les deux logs confirment les tests d’allocation parallèle
et de requêtes malformées/cache non autorisant ; le log Windows confirme
aussi le refus du fichier verrouillé. Fusion `d65d4ac28530716b302fede4387d06098d07d439`.
Une recette Windows ARM64 NTFS isolée sur le même head a également
réussi cinq répétitions de quatre tests parallèles (20 réussites,
zéro échec, zéro résidu des fixtures) : ce ne sont pas 20 cas distincts.
Aucun droit, code de production ou dépendance modifié par ce correctif
du harnais. Les références FileForge sont isolées entre processus ;
la persistance applicative et les parcours WebView restent distincts.

## Preuve NSIS complémentaire, périmètre #42

Le [run 51844881239](https://github.com/LylianMichel/DiskForge/actions/runs/51844881239)
de la PR [#532](https://github.com/LylianMichel/DiskForge/pull/532) a
réussi les deux builds NSIS et les deux jobs d'installation x64/ARM64.
Les deux marqueurs `NSIS_SMOKE_PROOF` attestent le checkout synthétique
`f81733266830e2028791cd8133c4baca6caa8c78` (head antérieur
`bf41694459af2d62caa3ca437d15fc7564c470c7`), et non le commit
de fusion ultérieur. Les deux runners éphémères prééquipés ont
vérifié l'installation utilisateur courant, lancement de fenêtre et
arrêt gracieux, désinstallation (exe/registre), réinstallation et
sentinelles synthétiques inchangées. Ce sont des tests CI sur
environnements prééquipés ; le jeton du runner ARM64 était admin.
Ils ne valident pas Windows vierge, un compte standard, le redémarrage
système ou une restauration utilisateur réelle. Aucun tag ni release
n'en découle. #42 reste ouvert.

## Recette et audit élargis — 26/12/2026, 10 h 35 CET

Référence `66381084aa35bef851c34aa1a91a9f91447baa85` (fusion #557).
Les sept lockfiles sont inchangés par rapport aux SHA-256 du tableau
ci-dessus (7/7). Les résultats ci-dessous complètent, mais ne remplacent
pas, les recettes antérieures et les conditions de décision stable.

- **Export et restauration Windows x64 réels.** Le candidat portable
  `1dd0aab231878ace79c0b2ea8022d2c238cab6cc` de la PR #556 a copié
  une source synthétique de 33 octets vers un dossier de test vide.
  Le rapport JSON (149 octets) a été relu indépendamment : champs
  `schema,id,operation,total_bytes,copied_bytes,status,updated_at_unix,restore_candidate` ;
  aucun chemin, nom de fichier ou hash de la fixture. La restauration
  explicite à partir de la copie a créé un troisième fichier dans un
  autre dossier de test vide ; les trois fichiers font 33 octets et
  leurs SHA-256 concordent. Aucune donnée personnelle, aucun écrasement,
  aucune suppression ou accès réseau. Preuve complémentaire :
  [commentaire #41](https://github.com/LylianMichel/DiskForge/issues/41#issuecomment-8089372849).
  Elle ne démontre ni déplacement littéral (#39), ni restauration après
  coupure électrique, ni confidentialité exhaustive de tous les exports.
- **Historique Git public.** Clone miroir des références annoncées :
  671 références (332 branches, 339 références de PR), 918 commits,
  744 chemins historiques distincts, 1793 blobs uniques (1777 texte,
  16 binaires), 20 804 306 octets traités, aucun blob au-dessus de la
  limite. Heuristiques sur les octets de chaque blob (marqueurs PEM,
  formats de jetons usuels, URL avec identifiants, affectations de
  credentials, JWT), et noms de fichiers sensibles. Deux candidats
  inspectés : un littéral négatif dans un test de rejet de clé PEM,
  une valeur de fixture PostgreSQL locale documentée. Aucun secret
  réel confirmé dans le périmètre, aucun nom sensible détecté.
  Les 918 messages de commit ont également été examinés ; aucun
  candidat. Ne pas déduire une absence de secrets hors signatures,
  références supprimées/non annoncées, historique privé, contenu encodé,
  métadonnées complexes ou archives non décompressées. Aucune
  réécriture d'historique.
- **Archives de candidat** du [run 51923433105](https://github.com/LylianMichel/DiskForge/actions/runs/51923433105)
  : quatre ZIP (portable ARM64 17903165911, portable x64 17902888375,
  NSIS ARM64 17902883114, NSIS x64 17902538489). Pour chacun :
  SHA-256 de l'archive concordant avec le digest GitHub, CRC vérifié,
  trois entrées attendues (`build-info.json`, EXE et `SHA256SUMS.txt`),
  hash de l'EXE concordant, vérification de l'en-tête PE (portables
  AA64/8664, wrappers NSIS 014c). Heuristiques de secrets sur les
  entrées brutes et chaînes UTF-16LE : aucun candidat observé.
  Le payload compressé des wrappers NSIS n'a pas été décompressé
  indépendamment ; ni tous les anciens artifacts ni une installation
  vierge ne sont couverts.
- **Index de crates.io.** 469 couples version/checksum distincts
  issus des six lockfiles, 434 noms de paquets ; requêtes vers
  l'index officiel pour comparer le checksum et le marqueur yanked.
  Le contrôle partiel a démarré mais a été interrompu par une
  restriction réseau ; le checkpoint final n'est pas disponible
  et la couverture exacte n'a pas pu être confirmée. Ne pas déduire
  zéro paquet yanked ou une intégrité complète du registre. Cette
  limitation s'ajoute à la distinction entre RustSec et l'état
  actuel de l'index. Le réaudit RustSec/npm antérieur reste valide
  pour les lockfiles et les bases explicitement cités.

**État : #41 reste ouvert.** Contrôle complet de l'index indisponible,
recette compte standard Windows propre non effectuée, disque plein
injecté et interruption de processus non assimilés à du matériel.
Aucun GO de release stable, aucune modification de droits ni
installation sur les PC. Les limites de la section 6 demeurent
explicites.
