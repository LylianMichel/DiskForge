# [P14-035] Tester révocation, MITM simulé, chemins malveillants. (tâche roadmap 14.06.01)

GitHub #176 — milestone 22, open, [object Object], [object Object], [object Object], [object Object]. [Source](https://github.com/LylianMichel/DiskForge/issues/176).

**Sprint / milestone :** Sprint 21 — V3.0 — SyncForge : validation et livraison
**Module :** SyncForge intégré à DiskForge Ultimate
**Type / priorité :** test / qualité · P0
**Responsable principal :** PARTAGÉ
**Dépend de :** P14-034 (#174) ; porte transversale DFU-022 (#175)

**Préparation autonome, non intégrée. État de validation réelle : NOT_RUN / PENDING.**

Rejouer les tests des contrats #141, #145, #158–163 et #167–175. Le nouveau test lexical réutilise le contrat S15 ; les cas d'appairage/révocation/TLS simulé restent dans le runner S18 existant, sans exécuter de socket. Cas attendu : handshake fictif cohérent -> observation approuvée mais can_apply=false ; révocation -> refus ; fingerprint label différent / TLS observation WrongIdentity -> refus ; chemins absolus, colon, .., ADS, noms réservés, separators, bidi et segment trop long -> refus. L'assertion de path est lexicale : la cible Windows doit encore démontrer la résolution nofollow/identité, ACL, course de substitution et rejet d'un lien/reparse/hardlink hors partage. Le MITM réel n'est pas testé ; aucune cryptographie développée. Réutiliser #41, #35, #38.

Réutiliser les références P07 #35/#38/#40–44, contrats #141/#145, modèles S16–20 ; pas de seconde source d'autorité ni installateur. Relire le diff et retester sur la base S20 autorisée avant toute branche. Aucune opération réelle, ni PR, push, tag ou clôture.

## Parent exact #163 et preuve préparatoire

Les tests de révocation/identité/TLS simulé restent dans le runner natif
existant syncforge_protocol_preparation (#163, 35/35 ciblés sur Linux).
Le test ajouté ici vérifie uniquement les chemins lexicaux malveillants.
Aucune duplication de pairing_mock, grant_mock ou protocole ; rejouer les
tests existants avec le nouveau runner lexical au candidat exact. Les
versions S18 intégrées référencent le vrai PROTOCOL_VERSION de S17 :
ne pas réintroduire un faux constant ou un second moteur.
