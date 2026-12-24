# #173 P14-033 — sauvegarde et récupération (préparation)
Dépend #172 + #169, P0 PARTAGÉ. Preview de conservation version fictive
(scope/objet/version, taille, digest synthétique), opt-in fixture et cible
distincte/absente, quota preview #171. Aucune preuve de volume/objet physique,
aucun hash réel, version de données réelles ou autorisation ; résultat
MatchingFixtureOnly correspond seulement à égalité de fixtures. Collision,
quota inconnu, taille/hash différents, source non préservée et interruption
refusés. Le modèle ne crée ni sauvegarde, ni restore, ni cleanup/version.
Réutiliser FileVersion #147, protection conflits #164–169, transferts #83/#161,
journal #28, restauration contrôlée #37. Native devra revalider sélection,
consentement, identité et capacité, destination distincte, publication
no-replace par handle, hash/tailles, source intacte. Aucune purge automatique :
retention/quota et éventuelles politiques versions à décider par DEV.
