# #172 P14-032 — export journal (préparation)
Dépend #171 + #169, P0 IA. CSV versionné in-memory démonstration ; allowlist
ordinal local au rapport, statut historique explicite, compteurs bornés,
unknown distinct de zéro et indicateur revue. Aucun path, identifiant pair,
clé/secret/token, hash brut, contenu, message libre ou donnée réelle. Réimport
strict comme rapport uniquement, pas de réhydratation de tâche, aucun chemin
d'export ni fichier créé. Refus version/malformed/formule/incohérence/limite.
Format fixture à adapter au pur export #37/#28, ne pas introduire nouvel
exporteur production. L'export réel reste le dialogue natif + minimisation
du journal commun, migration #84 et validation confidentialité DEV.
