# [P14-036] Deux PC LAN avec dossier test. (tâche roadmap 14.06.02)

GitHub #177 — milestone 22, open, [object Object], [object Object], [object Object], [object Object]. [Source](https://github.com/LylianMichel/DiskForge/issues/177).

**Sprint / milestone :** Sprint 21 — V3.0 — SyncForge : validation et livraison
**Module :** SyncForge intégré à DiskForge Ultimate
**Type / priorité :** backend / métier · P0
**Responsable principal :** IA
**Dépend de :** P14-035 (#176) ; porte transversale DFU-022 (#175)

**Préparation autonome, non intégrée. État de validation réelle : NOT_RUN / PENDING.**

Deux appareils fictifs A/B, deux racines fictives distinctes, même partage, générations 3 et 4. Scope et direction contrôlés dans la fixture. Test ciblé : échange de folder_id et génération obsolète refusés. Préparer plus tard deux machines de test LAN explicitement autorisées (pas de données personnelles), versions et hash d'artefact identiques ; dossiers nouveaux, sous-dossier sentinelle hors partage. Mode foreground uniquement, confirmer empreintes via canal indépendant et consentement mutuel ; comparer inventaires, versions et contenus avant/après, aucune suppression. Tester conflit simultané, interruption et révocation, puis arrêt. Isoler du WAN par réseau test approuvé, aucun contournement pare-feu, aucune ouverture auto. Si machine absente, résultat LAN = NOT_RUN. Aucun accès réseau n'a été exécuté ici.

Réutiliser les références P07 #35/#38/#40–44, contrats #141/#145, modèles S16–20 ; pas de seconde source d'autorité ni installateur. Relire le diff et retester sur la base S20 autorisée avant toute branche. Aucune opération réelle, ni PR, push, tag ou clôture.
