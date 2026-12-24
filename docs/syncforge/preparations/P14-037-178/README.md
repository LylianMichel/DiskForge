# [P14-037] Documenter NAT et accès distant hors MVP. (tâche roadmap 14.06.03)

GitHub #178 — milestone 22, open, [object Object], [object Object], [object Object], [object Object]. [Source](https://github.com/LylianMichel/DiskForge/issues/178).

**Sprint / milestone :** Sprint 21 — V3.0 — SyncForge : validation et livraison
**Module :** SyncForge intégré à DiskForge Ultimate
**Type / priorité :** docs / recherche · P0
**Responsable principal :** PARTAGÉ
**Dépend de :** P14-036 (#177) ; porte transversale DFU-022 (#175)

**Préparation autonome, non intégrée. État de validation réelle : NOT_RUN / PENDING.**

Décision proposée (24/12/2026, approbation DEV en attente) : LAN uniquement en V3.0, pas d'accès distant. NAT traduit/associe les adresses et ports ; caractéristiques et filtrages peuvent empêcher les connexions entrantes (RFC4787, UDP). ICE organise découverte et sélection des chemins de connectivité pour flux UDP, sans résoudre la signalisation ; STUN/TURN introduisent des services et une surface supplémentaire. TLS 1.3 fournit le mécanisme de sécurité du canal, mais le protocole applicatif doit déterminer comment valider l'identité, et l'autorisation du dossier reste indépendante. Sources primaires : https://www.rfc-editor.org/rfc/rfc4787.html ; https://www.rfc-editor.org/rfc/rfc8445.html ; https://www.rfc-editor.org/rfc/rfc8446.html. Comparaison : LAN sans relais = coût minimal et limitation connue ; VPN administré = routage et identité à vérifier, pas une permission de partage ; ICE/STUN/TURN = opérations/relay, signalisation et modèle de menace supplémentaires, hors MVP. Aucune configuration, sondage, relais ou redirection de port. Repli : désactiver réseau inaccessible, documenter erreur, utiliser démo locale dry-run. Pas de fallback non chiffré.

Réutiliser les références P07 #35/#38/#40–44, contrats #141/#145, modèles S16–20 ; pas de seconde source d'autorité ni installateur. Relire le diff et retester sur la base S20 autorisée avant toute branche. Aucune opération réelle, ni PR, push, tag ou clôture.
