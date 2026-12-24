# #175 DFU-022 — relier planning et sauvegardes (préparation)

**PENDING, pas de GO**, dépend #169 + #170–174 et gates DEV de S15–19.
Critère interruption/reprise sans doublon et restauration cible distincte
vérifiée. Ce code pure ne reprend rien et ne crée aucun fichier.
#170 planner consultatif, #171 arithmétique quota, #173 preview backup/restore,
#172 rapport minimisé restent séparés. Réutilisation directe des modèles
purs #170/#171/#173, pas de second scheduler, quota, worker, journal ou moteur.

## Interfaces et garde-fous

S15 FixtureShareScope/FixtureObservation, Manifest/FileVersion/RelativeName/
Digest ; S16 version_store mémoire et watcher/index pure ; S17
WireEnvelope/FixtureExchange avec pair/share/folder/generation/policy, nonces
et anti-replay, résultat can_apply=false. La préparation S20 conserve une
projection synthétique des corrélations, pas des identités/grants/permissions.
Le contexte natif futur réutilisera S18 grant/blocks/hash/session et S19
conflits/tombstones explicites (delete OFF). Version et base ne sont pas
résolues par l'heure ni par absence. Aucune réécriture/suppression.

Propriétaire unique #83/#113 (NativeTransferState), #110 queue/display et
#160/161 limites blocs/hash/écriture exclusive ; #28 journal et #37 export
restauration ; #84 migration DB sauvegardée. K générique reçoit une
corrélation fixture de l'owner ; ne génère ni nouveau JobId, ni type
d'identifiant concurrent, ni session/token. #80 JobRef réel sera utilisé
seulement après revue de son évolution sync et binding natif. Aucun type
JobKind fictif injecté dans protocole existant, aucun route/IPC/capability.

Opérations pure review: checkpoint immutable, même job/scope generation/
policy/version exigés ; cible réputée absente + quota preview + revalidation
explicitement fictive ; interruption/partial exige preuve fictive préfixe ;
résultat RecheckOwnerOnly sans effet. PublishedObserved = déjà observé,
aucun retry (pas preuve actuelle). VerifiedUnpublished ou uncertain =
revue manuelle, aucun replay. Aucun état de publication généré par progression.
Une nouvelle génération, ACL/identité/nonce, version ou cible changée
oblige nouvelle décision et contrôle natif. Booléens de fixture ne sont
surtout pas un permis. #173 restaure seulement MatchingFixtureOnly si
cible distincte/hash égaux/source préservée; pas de restauration effective.

## Intégration future

Avant toute action : gates #169/#174 approuvées, réutiliser actual versions,
journal durable, consentement, grant/expiry, no-follow handles, hash et
identité source/cible. Revalider au démarrage/reprise ; taille et préfixe
vérifiés, job owner unique, collision/rollback non destructif. Journal
incertain → inspection manuelle, aucune suppression/overwrite/purge. Tests
injectés puis deux pairs LAN autorisés isolés, veille/coupure DEV, restaurer
copie vers dossier distinct de fixture et vérifier digest/tailles/source,
aucune répétition de publication ; pas de service/background auto jusqu'à
consentement, revue de sécurité et DA. Gate #174, audit S21 #176–186 restent
PENDING; aucun tag ou release.

Coordination S18 : MockPairing::active_fixture(tick,revision) et MockGrant
pair/requester/local_side/folder/revision/expiry/rights/revoked (EligibleFixtureOnly)
restent le préalable côté fixture. BlockPlan plan_id/generation/total/quota,
ReceiptLedger::record et resume_mock(plan_id,generation,new decision) fournissent
les offsets manquants de test ; aucune reprise S20 ne doit recréer ces reçus.
Notre scope inclut plan_id et version en plus des corrélations S17. Relecture
du vrai préfixe et contexte par l'owner exigée pour une reprise réelle ;
ReceiptLedger ou hash déclaré ne vaut pas preuve de contenu. CommitIntent et
CommitObservation #161 doivent revalider hash, source intacte, cible absente,
temp/journal/quota/confirmation mock ; aucune publication réelle actuellement.
