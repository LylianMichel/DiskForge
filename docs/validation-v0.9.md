# P07-039 — Cahier de validation V0.9 (préparation)

**Statut : NO-GO pour déclarer le jalon terminé ou une V1.0 stable en l'état.**
Rapport documentaire basé sur `dev` `21c4afa6225130fa34b628a776efb0c41d436c51`,
le 25/12/2026. Aucune nouvelle manipulation de PC, aucun tag et aucune publication.
Le développeur doit décider explicitement du périmètre et de la clôture.

## Prérequis et traçabilité

- PR des tickets #35 (supports, permissions, chemins longs), #36 (benchmark),
  #37 (export/restauration), #38 (installateur) intégrées dans `dev` et leurs
  CI Linux/Windows pertinentes vertes. Ne jamais fermer #39 sur la seule
  préparation de ces branches.
- Indiquer commit `dev`, ID de chaque run CI, versions Rust / Node, version
  Windows, architecture x64 ou ARM64, type de support confirmé. Vérifier
  l'empreinte SHA-256 de l'exécutable/installeur et son architecture.
- Toutes les opérations interactives se font sous un compte non élevé,
  sur des répertoires de test neufs et des fichiers artificiels (sans données
  utilisateur, bibliothèques de jeux réelles, caches système ou jonctions
  réelles). Aucun débranchement de disque et aucune suppression automatique.

## Scénarios et critères de réception

| ID | Action / fixture | Attendu | Observé / preuve |
|---|---|---|---|
| A | Scanner l'arbre synthétique sur SSD/HDD/USB autorisés | Comptage et taille logique exacts si complet ; erreur/incomplétude explicite sinon | **PARTIEL / preuves bornées** : #35 documente les essais synthétiques sur SSD et HDD portable identifiés par le développeur ; pas de troisième support USB distinct ni de branchement/débranchement testé. Voir les commentaires anonymisés du ticket #35. |
| B | Tester le chemin Unicode >260 unités UTF-16 | Chemin lisible et contenu intact, ou limitation documentée si filesystem incompatible | **RÉUSSI** sur fixture Windows ARM64 du run A et Linux historique ; `long_utf8_path_over_260_units_is_scanned_without_modification` : 2 fichiers, 12 octets, contenus intacts. Pas promesse pour tout support. |
| C | Dossier absent, accès refusé ACL temporaire sur fixture, limites de scan | Aucun faux total, voisin conservé, refus explicite ; ACL restaurée | **RÉUSSI** sur fixtures CI du run A : `missing_selected_folder_fails_without_fabricated_total`, `windows_list_permission_denied_preserves_readable_siblings`, `limit_returns_partial_report`; marqueur `WINDOWS_FIXTURE_ACL_DENIAL_AND_RESTORE_PASS` (DACL restaurée byte-à-byte, 14 octets après rescan). |
| D | Benchmark sur 1 000 et 25 000 fichiers, 3 répétitions | Temps scan/agrégats et pic mémoire mesurés, protocole et limites ; cas partiel sans total | **RÉUSSI historique** sur x64/ARM64 hébergés du run B, 1 000 et 25 000 fichiers ×3, cas limité ; voir mesures ci-dessous. Pas de nouveau benchmark du build actuel ni extrapolation au PC. |
| E | Copier un fichier synthétique sur NTFS local inter-volumes | SHA-256 et taille source/destination concordants, source intacte, journal terminal | **PARTIEL** : #29 copie C:→D: native 65 octets avec hash/journal, #40 parcours 32 octets ; anciens builds. CI actuelle contrôle taille/hash, pas de nouveau parcours inter-volumes exact. Une copie avec source intacte n'est pas un déplacement. |
| F | Relancer même destination, provoquer annulation/interruption injectée par tests | Collision refusée, pas de remplacement, aucun original perdu | **RÉUSSI sur fixtures** : test `transfer::operations::tests::late_collision_is_refused_after_copy_and_retains_verified_part`, `transfer::tests::disconnected_destination_at_publication_is_journaled_and_source_is_preserved`; #29/#40 collision native historique. Pas d'interruption physique. |
| G | Exporter rapport/état uniquement dans destination explicite neuve | Schéma versionné, aucun chemin, nom de fichier, empreinte ni erreur brute ; collision ou format invalide refusé | **PARTIEL** : #37 export natif JSON/CSV historique ; run A Windows `transfer::reports::native::tests::export_redacted_json_csv_refuses_collision`, `late_export_collision_after_verified_part_refused` réussis. Aucun nouvel export GUI exact du candidat actuel. |
| H | Restauration depuis une sauvegarde réelle de fixture correspondant à un rapport local, puis sauvegarde de même nom et taille mais SHA-256 différent | Aperçu et confirmation native, refus hors périmètre, pas d'écrasement ; état intact en erreur, aucun import JSON/CSV | **PARTIEL** : #37 restauration historique distincte 32 octets SHA-256 intact ; run A Windows `transfer::reports::native::tests::late_restore_entries_and_final_collision_refused` et `transfer::reports::native::tests::recovery_requires_matching_backup_and_empty_target` réussis. Rejouer recette de sauvegarde bonne/mauvaise empreinte avec confirmation visible sur candidat exact. |
| I | Installer sur environnement Windows propre x64 et ARM64, sans privilège inutile | Démarrage de l'app native, architecture/empreinte correctes, erreurs explicites si WebView2 absent, désinstallation documentée | **PARTIEL** : run B NSIS x64/ARM64, lancement/arrêt, désinstallation et réinstallation réussis avec sentinelles ; runners prééquipés avec jeton admin, pas preuve Windows vierge/compte standard. Le replay #532 a également réussi sur x64 et ARM64 (run C) ; installation propre actuelle #42 reste ouverte. |
| J | Redémarrage app et contrôle journal / rapport, relecture des fixtures | Historique de test cohérent, hashes originaux inchangés, pas de fichiers système supprimés | **PARTIEL** : #40 journal après actualisation et restauration historique ; run B persistance de sentinelles app-local/hors application. Pas de redémarrage système, ni vraie persistance/restauration après installation propre sur exact candidat ; aucune suppression système dans les fixtures. |

Les scénarios G/H doivent suivre le périmètre réel documenté de #37 :
ne pas transformer un export/une restauration de rapport en opération
sur des fichiers source, cache, registre ou données personnelles. Le scénario
I requiert une VM ou un environnement de test explicitement autorisé ; le
build Windows en CI seul ne prouve pas une installation réelle. Les pannes
matérielles sont simulées uniquement via les tests injectés existants
(P07-029), jamais en débranchant un vrai support.

## Tableau des preuves

### Preuves datées, limites et résultats

- **Run A** : [CI #529 / 51844649720](https://github.com/LylianMichel/DiskForge/actions/runs/51844649720), 2/2 : Linux 160283152689 et Windows ARM64 160283153064. Le checkout synthétique `62085c215a7a97032c2a17b2e1271839e86d4d0f` et le merge dev `21c4afa6225130fa34b628a776efb0c41d436c51` ont exactement l'arbre `5c3c9e4d1feda9d2a5cbec697754d0ed3ef99d8c` et mêmes deux parents. Node v22.24.0, Rust 1.101.0. Linux : build frontend, tests DOM, fixtures, contrôles IPC/privacité, tests Rust verrouillés. Windows ARM64 : scanner, domaine, natif (suite de 198 tests réussis, aucun ignoré dans cette suite), compilation release sans installateur, vérification architecture et SHA-256 ; artefact ZIP SHA-256 `30f1df8ecb7f605a774a837cc94cd7fc4271ba8c9594a1910a92d039e75d891f` (archive, pas hash de l'exe). Le contrôle ACL a réellement reproduit et restauré les droits dans la fixture. La CI push dev [51845848118](https://github.com/LylianMichel/DiskForge/actions/runs/51845848118) était en cours lors de ce relevé ; aucun succès extrapolé.
- **Run B (historique)** : [51473779895](https://github.com/LylianMichel/DiskForge/actions/runs/51473779895), six jobs verts, build `f66c9c43b642e3097d40a423f5fb6d0ca84206b8`, Rust 1.100.1. Benchmark x64 159069247357 et ARM64 159069248024, artefacts 17722576370/17721258193. Packaging 159069247959/159069247995, installation 159072811436/159072811396.
- **Run C** : [PR #532 / 51844881239](https://github.com/LylianMichel/DiskForge/actions/runs/51844881239), packaging et smoke NSIS x64/ARM64 réussis sur le candidat synthétique `f81733266830e2028791cd8133c4baca6caa8c78`. Jobs smoke 160288250456 (ARM64) et 160288250568 (x64) : `NSIS_SMOKE_PROOF` confirme installation, fenêtre native observée, arrêt, désinstallation, réinstallation, vérification des sentinelles et désinstallation finale. Environnement CI prééquipé, pas Windows vierge ni preuve compte standard ; sentinelles synthétiques, pas restauration réelle. Rejoué avec succès dans [run C2 / 51852592651](https://github.com/LylianMichel/DiskForge/actions/runs/51852592651), synthèse `1b2171485399046ace6192d899d162e9c704490f` (CI générale [51852592661](https://github.com/LylianMichel/DiskForge/actions/runs/51852592661)). PR #532 intégrée dans dev `a98668f5bbd1ca6ef92bba518908f7069e24cfaa` ; deux smoke jobs (160312916828 ARM64 et 160312916933 x64) verts. Les limites runner prééquipé restent inchangées.
- **Run D** : [PR #533 / 51854661045](https://github.com/LylianMichel/DiskForge/actions/runs/51854661045), CI Linux/Windows ARM64 réussie sur `43cee42ec56acd8a7cebdbbc574d9fd14f26d16b`. Test Windows fichier verrouillé avant publication réussi, intégré via #533. Ne valide ni interruption matérielle ni déplacement.
- **Recettes historiques** : [#29](https://github.com/LylianMichel/DiskForge/issues/29) et [#34](https://github.com/LylianMichel/DiskForge/issues/34) clos ; [#35](https://github.com/LylianMichel/DiskForge/issues/35), [#36](https://github.com/LylianMichel/DiskForge/issues/36), [#37](https://github.com/LylianMichel/DiskForge/issues/37), [#38](https://github.com/LylianMichel/DiskForge/issues/38) et [#40](https://github.com/LylianMichel/DiskForge/issues/40) clos pour leurs critères propres. #37/#40 : même contenu 32 octets, export et restauration distincte, doublon puis copie vérifiée, collision refusée. Ne pas convertir ces clôtures en preuve de déplacement effectif ou d'installation propre actuelle. [#39](https://github.com/LylianMichel/DiskForge/issues/39), #41, #42, #43, #44 restent ouverts au relevé.

| Mesure du run B (3 répétitions de chaque taille puis un cas limité) | Scan ms min–max | Agrégats ms min–max | Pic résident max |
|---|---:|---:|---:|
| x64 1 000 fichiers | 24,203–47,805 | 6,900–7,276 | 4 362 240 octets |
| x64 25 000 fichiers | 585,697–622,085 | 378,977–407,813 | 11 984 896 octets |
| ARM64 1 000 fichiers | 32,837–35,196 | 5,591–5,770 | 5 898 240 octets |
| ARM64 25 000 fichiers | 779,357–816,394 | 298,558–307,470 | 13 504 512 octets |

Cas limités 25 000 : x64 3,016 ms scan / 0,363 agrégats / 4 046 848 octets ; ARM64 3,879 / 0,308 / 5 484 544 octets. Mesures de fixtures et de runners distincts, pas de comparaison matérielle du PC.

| Source | Commit / run / résultat |
|---|---|
| Tests Linux verrouillés et Windows ARM64 | Run A exact : succès |
| Packaging et smoke x64/ARM64 | Runs B, C et C2 : succès dans runners prééquipés ; pas de validation sur Windows vierge |
| Support(s) SSD/HDD/USB réel(s) | SSD et HDD portable testés dans le périmètre anonymisé de #35 ; troisième support distinct non testé |
| Export/restauration manuels | #37 historique ; tests natifs réexécutés dans run A |
| Installation propre Windows x64/ARM64 | Non testée sur cible propre du candidat actuel, #42 ouverte ; PR #532 intégrée, uniquement runners prééquipés |
| Rapport final sans chemins personnels | Présent rapport (fixtures et IDs publics uniquement) |
| Déplacement effectif | NON TESTÉ / non établi : copie n'efface pas la source |
| Décision développeur GO / NO-GO | En attente, recommandation NO-GO pour V1.0 stable |

## Conditions de GO

Vérifier toutes les preuves correspondant au périmètre réellement annoncé.
Le critère littéral du ticket #39 est **« Rapport et déplacement vérifiés sans supprimer fichiers système »**. Le rapport et la copie vérifiée ne suffisent pas à prouver un déplacement. Le propriétaire doit choisir soit de compléter le déplacement contrôlé et sa preuve (fixture autorisée, cible indépendante vérifiée avant tout retrait de source, jamais système/personnel, résultat et réversibilité), soit de reporter explicitement le déplacement et modifier le périmètre de release et du critère après décision documentée. Ne pas effectuer de suppression ici.

Conditions essentielles : rapport, déplacement selon périmètre approuvé, intégrité des sources, refus des entrées invalides, non-écrasement, journal vérifié après redémarrage, cible et plateformes attestées. Aucune affirmation d'absence universelle de suppression : les données de test seulement sont contrôlées.

Un défaut bloquant, une CI en échec, un contrôle manuel manquant, une
restauration échouée ou une ambiguïté d'intégrité impose NO-GO pour ce
périmètre ; ouvrir un ticket de correction ou garder une bêta avec limites.
Ne pas fermer #39, fusionner vers main ou créer un tag par présomption.
La version V1.0 stable appartient à la validation finale du sprint 7 (#44).
