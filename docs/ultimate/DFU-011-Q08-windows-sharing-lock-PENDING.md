# DFU-011 (#86) — Complément Q08 : partage Windows

**NOT_RUN** au 27/12/2026. Candidat test-only préparé depuis
`3d4162f934243e3c2913bf7a2e29ae73b34d98f5`.
La recette précédente de Q08 couvre les journaux SQLite/WAL et les
fichiers corrompus ; elle ne prouve pas le refus d'une ouverture Windows
sans sidecar. Ce complément ne modifie aucun helper ni runtime.

- Quatre essais distincts, sur des fixtures synthétiques neuves, uniquement
  sous Windows : base cache ou journal, lors de la sauvegarde initiale ou
  de la migration après une sauvegarde validée. Un handle en lecture
  seule, sans partage, et une seconde ouverture indépendante doivent
  constater le véritable code 32 (`ERROR_SHARING_VIOLATION`) avant et
  après le refus du helper.
- Aucun WAL/SHM/journal rollback présent dans les deux bases avant et
  après la tentative. Après libération du handle : originaux et éventuelle
  sauvegarde validée identiques octet pour octet ; absence de staging et
  restauration au moment des assertions. En cas de refus initial,
  seule une copie antérieure vérifiée peut subsister dans le dossier
  de sauvegarde incomplet, sans `BackupProof` retournée.
- Contrôle positif indépendant sur une cinquième fixture neuve non
  verrouillée : sauvegarde, migration, comptages et restauration attendus,
  contrôle byte-for-byte des deux originaux, copies et fichiers restaurés.

Tests ciblés :
`dfu_011_q08_windows_sharing_lock_without_sidecars_refuses_backup_and_staging`
et
`dfu_011_q08_windows_fresh_unlocked_fixture_control_preserves_sources`.

Aucune exécution Windows ni compilation du candidat n'est revendiquée
au stade de la préparation ; la CI exacte doit confirmer les deux tests
et leurs marqueurs. Ces assertions de fin d'opération ne démontrent pas
l'absence d'une création transitoire, la sécurité de toutes les écritures
concurrentes SQLite (verrous byte-range), une migration de production,
un arrêt matériel ni une installation Windows vierge. Aucune donnée
personnelle, aucune modification de droits, aucune activation et aucun
tag. **#86 demeure ouvert** : Q09/Q10, #79 et la décision DEV restent
indépendants.
