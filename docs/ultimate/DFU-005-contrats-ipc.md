# DFU-005 — Contrat IPC stable (préparation)

Statut : DTO versionnés et tests partagés préparatoires. Aucun nouveau handler
Tauri, aucune permission, aucun accès disque ou changement d'écran. Ni migration
des wire DTO actuels ni release V1.1. Intégration conditionnée à DFU-004/#79 et
la validation de la base native.

## Frontières et inventaire (candidat S7, 1dcdf5b7)

Le renderer appelle Tauri (commandes Rust); les commandes sélectionnent les
dossiers par dialogue natif et la couche native gère l'état et les handles.
Le scanner et le domaine restent indépendants de Tauri et du renderer.
Les paramètres de pagination, IDs, filtres et formats ne sont pas des chemins.
L'IPC existante reste inchangée : 24 commandes, sans autorité filesystem générique.

| Service | Commandes existantes (sans modification) |
|---|---|
| Scan | list_native_volumes, choose_and_start_scan, scan_snapshot, scan_files, cancel_native_scan |
| Cache | save_scan_cache, load_scan_cache, clear_scan_cache |
| Doublons | start_duplicates, duplicate_summary, cancel_duplicates, duplicate_groups, duplicate_paths, review_duplicate_group |
| Transfert | choose_and_start_transfer, transfer_status, cancel_transfer, transfer_history |
| Comparaison | choose_and_compare_directories, cancel_directory_comparison |
| Jeux | choose_game_library |
| Rapports | list_reports, export_report, restore_report |

## Contrat proposé

Enveloppe JSON : `{version:1,payload:{type,data}}`. Les types discriminants sont
`root`, `entry`, `job`, `error`, `job_event`. Les valeurs inconnues et les champs
supplémentaires/manquants sont rejetés, notamment des droits d'écriture inventés.
Champs optionnels présents avec null. Nombres de tailles, compteurs, séquences :
entiers positifs ou zéro, bornés à 2^53−1 ; timestamps Unix secondes signés et
bornés. Identifiants opaques ASCII de 1 à 64 caractères (lettres/chiffres/-/_)
sans chemin. Les valeurs de ces identifiants doivent être attribuées par le
registre natif à venir, scoped session/usage et génération. Le format seul ne
rend pas l'identifiant authentique. Aucun registre ni résolution n'est ajouté ici.

Root expose le chemin d'affichage, une référence de sélection live, provenance
et identifiant de volume opaque éventuel. Une racine cache possède obligatoirement
root_id=null. Entry expose une référence d'index optionnelle, métadonnées et type
d'entrée. Ni chaîne d'affichage ni ID ne permettent d'ouvrir un chemin. JobRef
namespace kind/id ; le job connaît son statut, complétude, résultat discriminé,
progression et code d'erreur. Le résultat de ce patch est un discriminateur minimal,
pas encore la projection exhaustive des résultats de chaque domaine. Le protocole
historique de transfert garde ses champs détaillés; verified_unpublished n'est
jamais un succès, et published n'est pas preuve d'intégrité actuelle. Le statut
completed et complete restent séparés pour les scans, doublons et inventaires
partiels. Aucun compteur à 100 % ne vaut publication ou vérification finale.

Erreurs stables, sans messages OS, chemins, empreintes ou détails personnels :
le client choisit la traduction. Aucun mapping par chaînes localisées existantes.
JobEvent est un contrat interne consultatif contenant uniquement JobRef, séquence,
statut, complétude, progression et code d'erreur; aucun écouteur n'est activé,
l'interrogation native reste autoritative. Les consommateurs devront ignorer
les événements désordonnés/anciens et confirmer l'état final par poll.

Rust : utiliser Contract::decode/encode (validation structure+invariants);
ne pas utiliser directement une désérialisation comme autorité. TS : isContract
sur valeur unknown reçue du transport JSON. Le test commun vérifie les deux
implémentations sur les mêmes fixtures, les valeurs incohérentes et les refus.
Aucune sécurité d'autorisation ne repose sur le guard TS.

## Intégration ultérieure, changements séparés

1. Stabilisation et validation native complète avant d'adopter ces contrats.
2. Projections compatibles à partir des états natifs, avec IDs natifs bornés et
   scopes réels, uniquement pour snapshots/jobs existants. Pas de capacité depuis
   un cache; ne pas inventer d'ID pour une opération synchrone.
3. Préserver les DTOs et signatures legacy jusqu'à validation des consommateurs;
   traduire les erreurs à leur source, pas à partir de texte. Garder les détails
   métier, résultats partiels et risques spécifiques par service.
4. DFU-006 : mutualiser les primitives de politique des chemins sans élargir les
   autorisations ni centraliser prématurément les opérations destructives.
5. Tests adverses sur ID expiré, type incorrect, état incohérent, parsing strict,
   limites et fixtures native Windows. Contrat v1 admis ne signifie ni sécurité
   de chemin ni preuve d'accès ni migration achevée.
