# DFU-021 (#169) — Unifier interface des conflits

**PENDING / aucune intégration ni GO.** Dépend de #163 + #164–168. Critère exact GitHub : modification concurrente conserve les deux contenus, annulation possible avant action ; afficher deux versions, décisions explicites, historique, suppressions opt-in. Cette préparation reste pure, sans transport, IPC, accès fichier, journaux réels ou opérations.

## Contrat commun proposé et limites

| Besoin | FileForge / moteur commun | SyncForge #164–167 | Intégration future |
|---|---|---|---|
| Conflit vs collision | #109 collision d'une destination, confirmation distincte, no-replace | Deux versions divergent d'une base commune corroborée | Adapter états différenciés, ne pas transformer une concurrence en simple choix overwrite |
| Conservation | P07 #25–28, #83/#113 copie vérifiée, conservation source | Propose deux labels distincts, tailles estimées et contrôles artificiels ; zéro effet | Noms/identités/espace/quota et grants revalidés au moment de l'effet, journal commun et hash avant publication no-replace |
| Résolution | Dialogues confirmation et refus communs, DA Stitch | DOM fixture Base/A/B, conserver deux recommandé mais non précoché, revoir/annuler | Un même composant visuel accessible, état dry-run distinct, choix explicite, confirmation d'effet par dialogue natif après gate |
| Historique | JobRef existant P07/DFU-008/014, état incertain et reprise explicite | Base fictive et IDs locaux séparés, état inconnu en cas d'erreur | Vérifier les ACK, preuves de commit, historique et politique de conservation par share; aucune autorisation dérivée du rapport |
| Suppression | Corbeille locale seulement après consentement et support (#122), pas delete automatique | Tombstone explicite locale uniquement retenue/revue, conflit peer edit préservé; may_propagate=false | Même garde politique et revalidation, suppression distante flag OFF; aucune activation par UI, cache, message ou journal |
| Annulation | Annuler plan avant mutation, job/partiel conservés | Annuler proposition de fixture, zéro opération et libération des choix en mémoire | Distinction cancel avant effet / pause ou interruption après effet; aucune relance automatique ou purge de versions |

L'ACK et les labels artificiels ne sont pas un grant. Réutiliser types S15 #141/#145, historique #147, protocole #152–157 et distinction grant/pair/blocks/publication S18 #158–163; aucun nouveau Jeton/JobRef ou format wire ici. Les discussions UI ne justifient pas de capability, route réelle ni IPC. La même autorisation explicite ne peut pas être transférée entre modules sans vérifier scope, action, cible et identité.

## Plan d'intégration après décision

1. Relever SHA exact #163 et #168 et tous prérequis, valider les tests natifs et les contrats de FileForge/SyncForge, fixtures et référence de version commune.
2. Concevoir adaptateur d'affichage de conflits typés en Rust/TS pour un écran commun Stitch ; route et flags restent OFF tant que non approuvés. Afficher explicitement provenance A/B/base, contenu connu/inconnu, quantités, raison du refus et capacité réelle ; expurger chemins et secrets.
3. Relier les seules opérations autorisées au moteur commun via confirmation native, preuves de contenu/identité, quota et révision vérifiés. Annulation avant toute E/S réelle doit laisser les deux originaux intactes. Reprise et rollback ne sont pas validés par la fixture.
4. Recette DEV sur deux PC/VM de test isolés et dossiers fictifs autorisés **après** gates ; modification concurrente puis plan annulé, reprendre de manière contrôlée et vérifier deux hash/tailles sources/versions, absence d'écrasement/suppression, refus collision/unknown/permission/revocation ; histoire et rapport expurgés. Ne pas exécuter aujourd'hui.

## Gate

Tests propres #164–167 : 20 Rust nouveaux + 6 DOM, plus 3 scope S15 réexécutés, **29/29 verts** sur cloud Linux. Aucun test de préservation de deux vrais contenus, interaction native, historique réel ni annulation d'opération réelle. #168 DEV gate reste PENDING, #169 PARTAGÉ PENDING. Toute suppression reste désactivée et une éventuelle option future nécessitera une autorisation explicite distincte. Aucune PR, push, tag, release, clôture ni activation.
