# [P14-040] Rejouer le parcours final utilisateur

GitHub #181 — milestone 22, open, [object Object], [object Object], [object Object]. [Source](https://github.com/LylianMichel/DiskForge/issues/181).

**Sprint / milestone :** Sprint 21 — V3.0 — SyncForge : validation et livraison
**Module :** SyncForge intégré à DiskForge Ultimate
**Type / priorité :** test E2E · P0
**Responsable principal :** PARTAGÉ
**Dépend de :** P14-039 (#180) ; porte transversale DFU-022 (#175)

**Préparation autonome, non intégrée. État de validation réelle : NOT_RUN / PENDING.**

Parcours cible : appairer deux agents en LAN, synchroniser puis conserver deux versions concurrentes. Script de jeu manuel : (1) deux dossiers tests avec versions de base connues/hashes mesurés après consentement, (2) appairage mutuel et droits explicites sur les seules racines, (3) dry-run A→B puis B→A, approuver si scopes valides, (4) éditer le même fichier artificiel sur chaque appareil, comparer plan conflit, (5) choisir conservation distincte, vérifier deux contenus et source intacts, (6) annuler / révoquer ; aucun nouveau travail autorisé, (7) exporter journal sans secret et arrêter. Aucune étape réelle exécutée. Le replay Rust #164–167 local vérifie seulement modèle de conflits, pas E2E application. Interface Stitch doit distinguer simulations/sélection natives, état suspendu et incertitude, aucun bouton réel tant que gates PENDING.

Réutiliser les références P07 #35/#38/#40–44, contrats #141/#145, modèles S16–20 ; pas de seconde source d'autorité ni installateur. Relire le diff et retester sur la base S20 autorisée avant toute branche. Aucune opération réelle, ni PR, push, tag ou clôture.
