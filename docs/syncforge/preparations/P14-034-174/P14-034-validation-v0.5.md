# P14-034 (#174) — Gate SyncForge V0.5 (Sprint 20)

**PENDING — aucun GO, aucune validation humaine, aucun réseau/service/veille/
déconnexion/backup réel, aucun tag.** Source #174, milestone 21, P0 DEV.
Dépend #173 + #169 ; la chaîne #168/#169 → #170–173 doit être validée.
Critère GitHub : « Le service reprend après veille et déconnexion sans double
fichier. Rejouer les tests des tickets précédents. Consigner ce qui a
réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. »

Le code préparatoire #170–173 est pure fixture, aucun owner ni service actif.
La réussite des tests purs ne démontre ni réactivation après veille ni
interruption réelle. #175 dépend de cette porte, et #176 de #174/#175 ;
aucun déroulement réel ne doit être commencé avant approbations des gates
S15–19, choix de design/permissions, revue sécurité et consentement DEV.

## 1. Prérequis

- [ ] SHA exact candidat intégrant #169, #170–173, gates DEV précédents Go.
- [ ] Moteur unique #83/#113, protocole/ACL/anti-replay #157/#163, conflit
  conservateur #169 validés. Journal app-owned #28/#84/#37, preuve hash
  #161, version #147 et quota #171 revalidés.
- [ ] Deux appareils de test autorisés distincts, LAN isolé seulement ;
  dossiers et volumes spécifiquement dédiés, fichiers TXT artificiels,
  aucune donnée personnelle, aucune racine système. Mode automatique
  explicitement désactivé tant que non autorisé, aucune ouverture WAN.
- [ ] Vérifier source/cible, identité pair/volume, consentement et limites.
  Développeur autorise chaque étape native. Jamais de retrait physique du
  disque du projet ou d'un disque pendant écriture ; panne simulée/injectée
  d'abord, essais matériels uniquement sur supports de test avec procédure
  sûre approuvée. Préserver source/cible initiales et journaux.
- [ ] Plan retour non destructif et méthode de revue des partiels ; aucun
  nettoyage, purge, overwrite ou suppression automatique.

## 2. Matrice de recette (PENDING)

| ID | Cas à reproduire | Attendu observable | Preuve |
|---|---|---|---|
| 174-01 | Scheduler OFF ; intervalle dû, pause, reprise manuelle | Pas d'exécution par la seule horloge ; consentement/identité/ACL revalidés | PENDING |
| 174-02 | Débit bas, quota et taille volumineuse (fixture d'abord) | Bornes observables, pas overflow, pause/refus espace insuffisant, aucun purge | PENDING |
| 174-03 | Interruption injectée avant création/pendant partiel | Source et fichiers préexistants intacts, partiel contrôlé et état explicite | PENDING |
| 174-04 | Reprise après pause/veille simulée, même tâche et version | Nouvelle revalidation, checkpoint reconnu, pas duplication, aucun fallback identitaire | PENDING |
| 174-05 | Déconnexion LAN simulée et réaliste après autorisation, reconnexion sur mêmes pairs | Grant/fingerprint/revision revalidés, transfert reprend uniquement si sûr, aucun doublon/corruption | PENDING |
| 174-06 | Déconnexion avec identité, version ou destination changée | Refuser reprise et proposer revue, pas réémission automatique ni publication | PENDING |
| 174-07 | Panne après hash mais avant publication, publication puis journal incertain | Historique « vérifié non publié » / incertain distinct, preuve manquante = revue manuelle, pas replay | PENDING |
| 174-08 | Rejouer même opération publiée / duplicate message | Pas de second fichier final, même job/owner, preuve historique ne redonne pas accès | PENDING |
| 174-09 | Export journal synthétique et relecture invalide | Schéma versionné et minimisé, aucun secret, contenu ou chemin, pas reprise de job depuis export | PENDING |
| 174-10 | Restauration sauvegarde sur cible distincte, hash & tailles | Version choisie correcte, source conservée, aucun overwrite, destination native vérifiée | PENDING |

Vérifier après chaque scène uniquement des fixtures : arbre des noms et nombre
de fichiers final, hash source/destination, tailles, identité de job, état
du journal et partiel si applicable. La lecture d'un historique ne constitue
ni preuve actuelle de fichiers ni autorisation de reprendre. Les scénarios
874/veille peuvent nécessiter simulation préalable : aucune interruption d'un
système utilisateur réel sans accord distinct. Veille et déconnexion réelles
par DEV sur matériel de test uniquement.

## 3. Rejeu automatisé

Au candidat exact, inventorier scripts Rust/DOM/CI existants et lancer tests
#170 planning/pause/timeout et limites débit, #171 quota/arithmétique/taille,
#172 export/réimport et refus, #173 aperçu backup/restore et mismatch,
régressions S15–19 (scope, replay, conflits, transport mock). Réutiliser tests
P07-028/037, #161 hash/partiel, #113 projection sans double moteur. Lancer
tests natifs Windows x64/ARM64 autorisés sur fixtures et runner isolé si
disponible ; distinguer type-check/mock de preuve réelle (veille/LAN).

## 4. Rapport à compléter

| Donnée | État |
|---|---|
| SHA candidat exact et CI | PENDING |
| OS/arch des deux appareils de test, périmètre et consentements | PENDING |
| Tests automatisés, commandes, versions, codes retour, couverture | PENDING |
| Résultats 174-01 à 174-10 et preuves minimisées | PENDING |
| Veille réelle et déconnexion réelle : preuves séparées | PENDING |
| Nombre final unique, hashes et source intacte | PENDING |
| Anomalies, limites, correctifs nécessaires | À relever |
| Décision explicite DEV Go/No-go + date | PENDING |
| Tag Git (seulement après approbation) | Aucun |

Go seulement après critères réellement démontrés, aucun P0 restant et
approbation DEV explicite ; autrement rester PENDING/No-go, pas de fermeture
#174 ni activation #175, PR/fusion/tag suivant règles Git utilisateur.
