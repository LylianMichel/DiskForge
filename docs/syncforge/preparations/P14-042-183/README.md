# [P14-042] Construire et tester une installation propre

GitHub #183 — milestone 22, open, [object Object], [object Object], [object Object]. [Source](https://github.com/LylianMichel/DiskForge/issues/183).

**Sprint / milestone :** Sprint 21 — V3.0 — SyncForge : validation et livraison
**Module :** SyncForge intégré à DiskForge Ultimate
**Type / priorité :** release · P0
**Responsable principal :** PARTAGÉ
**Dépend de :** P14-041 (#182) ; porte transversale DFU-022 (#175)

**Préparation autonome, non intégrée. État de validation réelle : NOT_RUN / PENDING.**

Préparation uniquement, pas de build/release/install. Réutiliser packaging Windows #38 et smoke #42 avec artefacts x64/ARM64 issus exactement du même commit; vérifier SHA256 et version affichée. CI précédente P07 x64/ARM64 ne valide pas SyncForge. VM propre sans outils de dev, compte standard, service OFF. Vérifier démarrage, arrêt, pas de processus résiduel, redémarrage sans sync automatique, désinstallation et réinstallation uniquement sur fixtures ; préserver données et dossiers, restaurer config synthétique sans exporter secrets, pas de changement système. Rapporter machine/OS/arch, installateur SHA, résultats, erreurs, impact et rollback. Aucun test de machine propre S21 effectué.

Réutiliser les références P07 #35/#38/#40–44, contrats #141/#145, modèles S16–20 ; pas de seconde source d'autorité ni installateur. Relire le diff et retester sur la base S20 autorisée avant toute branche. Aucune opération réelle, ni PR, push, tag ou clôture.
