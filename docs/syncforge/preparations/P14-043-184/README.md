# [P14-043] Écrire la documentation et préparer la release

GitHub #184 — milestone 22, open, [object Object], [object Object], [object Object], [object Object]. [Source](https://github.com/LylianMichel/DiskForge/issues/184).

**Sprint / milestone :** Sprint 21 — V3.0 — SyncForge : validation et livraison
**Module :** SyncForge intégré à DiskForge Ultimate
**Type / priorité :** docs / release · P0
**Responsable principal :** IA
**Dépend de :** P14-042 (#183) ; porte transversale DFU-022 (#175)

**Préparation autonome, non intégrée. État de validation réelle : NOT_RUN / PENDING.**

Brouillon README/CHANGELOG/notes de release. Source constatée : commit local e88e74753801725bbe1a5185d3ed79cd37681c88 (base préparatoire S10, pas candidat S21), manifests package et Tauri 0.1.0, LICENSE vide ; choix de licence/version requis. Jalon de roadmap P14 V1.0 intégré dans DFU V3.0 n'est pas version de paquet approuvée. Préconditions : Windows arch supportée, installateur unique DiskForge, LAN test approuvé, no background. Commandes réellement exécutées ici : tests Rust pur hors application (voir TEST-PROOF), aucune commande d'installation. Instructions d'usage futur : sélectionner racines, appairer, vérifier empreintes, aperçu, confirmer une action, vérifier deux versions, journal, arrêter/revoquer. Limites : simulation seulement, réseau/cryptographie/installation non testés, service optionnel OFF, accès distant hors MVP, suppression distante OFF. CHANGELOG proposé : préparation fixtures de refus et protocole QA, pas de fonctionnalité sync livrée. Statuts GitHub #176–186 open lors relevé. Version candidate = null, tag = null, publication = false. Vérifier dépendances/licences et mise à jour avant toute publication.

Réutiliser les références P07 #35/#38/#40–44, contrats #141/#145, modèles S16–20 ; pas de seconde source d'autorité ni installateur. Relire le diff et retester sur la base S20 autorisée avant toute branche. Aucune opération réelle, ni PR, push, tag ou clôture.
