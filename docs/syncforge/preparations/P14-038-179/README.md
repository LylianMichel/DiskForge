# [P14-038] Installer service optionnel. (tâche roadmap 14.06.04)

GitHub #179 — milestone 22, open, [object Object], [object Object], [object Object], [object Object], [object Object]. [Source](https://github.com/LylianMichel/DiskForge/issues/179).

**Sprint / milestone :** Sprint 21 — V3.0 — SyncForge : validation et livraison
**Module :** SyncForge intégré à DiskForge Ultimate
**Type / priorité :** release / build / conditionnel · P1
**Responsable principal :** PARTAGÉ
**Dépend de :** P14-037 (#178) ; porte transversale DFU-022 (#175)

**Préparation autonome, non intégrée. État de validation réelle : NOT_RUN / PENDING.**

P1, strictement OFF, sans enregistrement Windows, lancement automatique/scheduler/service ou persistance. Préparation : contrat de preuve `service_enabled=false` ; option d'installation absente tant que service non validé, foreground uniquement. Surtout aucun service SYSTEM, changement de pare-feu, tâche planifiée, clé de registre ou élévation. Pour examen futur : installer sur VM propre avec compte limité lorsque et seulement lorsque l'option est autorisée ; vérifier start/stop, redémarrage, collision, rollback si échec, retrait service sans toucher aux dossiers, conversion vers usage foreground ; journaux redigés. Si refus/échec, laisser option OFF et documenter exclusion explicite de release. Aucun script installateur exécutable fourni.

Réutiliser les références P07 #35/#38/#40–44, contrats #141/#145, modèles S16–20 ; pas de seconde source d'autorité ni installateur. Relire le diff et retester sur la base S20 autorisée avant toute branche. Aucune opération réelle, ni PR, push, tag ou clôture.
