# Fixtures d’intégration fictives

Contrat version 1 : `id`, `operation`, `input`, `expected`. Les chemins X: et Y: sont des exemples et ne doivent jamais être ouverts. Les identifiants, erreurs et hashes sont des données de test ; aucune donnée utilisateur.

- filesystem : Unicode, boucle via jonction, lien sortant, répertoire système, accès refusé, placeholder, lien physique, doublon réel et même taille/hash différent.
- transfers : confirmation manquante, verrou, refus d'accès, quota, disque saturé en cours, collision, réanalyse, source modifiée, volume déconnecté, crash, hash différent et hash conforme.
- sqlite : verrouillage, disque plein, erreur E/S.
- launchers : Steam/Xbox pris en charge ou non ; disponibilité Xbox inconnue.

`python3 tests/fixtures/integrations/check_fixtures.py` valide les invariants de ces données sans toucher les volumes représentés. Les tests de production devront injecter ces cas dans des adaptateurs simulés et comparer les sorties réelles à `expected` ; ce contrôle n'est pas un test de production.
