# [P14-041] Vérifier droits, erreurs et confidentialité

GitHub #182 — milestone 22, open, [object Object], [object Object], [object Object]. [Source](https://github.com/LylianMichel/DiskForge/issues/182).

**Sprint / milestone :** Sprint 21 — V3.0 — SyncForge : validation et livraison
**Module :** SyncForge intégré à DiskForge Ultimate
**Type / priorité :** sécurité · P0
**Responsable principal :** PARTAGÉ
**Dépend de :** P14-040 (#181) ; porte transversale DFU-022 (#175)

**Préparation autonome, non intégrée. État de validation réelle : NOT_RUN / PENDING.**

Roadmap §6 : 8 cas obligatoires consignés dans matrice. Tests de droit : pair non approuvé, révoqué, dossier différent, expiré, direction interdite, scope périmé ; tests entrées invalides : taille excessive, double nom, chemin absolu/traversée/liaison, hash incohérent, perte de manifeste ; erreurs typées sans chemin personnel, token, empreinte réelle ni contenu. Pour logs réels, inspecter/exporter un rapport minimal sur données artificielles et vérifier absence des secrets factices marqués ; aucune collecte ici. Critère réel : 8 cas OK, aucune lecture/écriture hors partage même lors d'erreur, zéro défaut bloquant. Rejouer tests #41 et revue permissions IPC existante sur branche exacte à intégrer.

Réutiliser les références P07 #35/#38/#40–44, contrats #141/#145, modèles S16–20 ; pas de seconde source d'autorité ni installateur. Relire le diff et retester sur la base S20 autorisée avant toute branche. Aucune opération réelle, ni PR, push, tag ou clôture.
