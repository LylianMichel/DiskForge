# P14-029 (#168) — Gate V0.4 SyncForge : PENDING / NO-GO

**Critère exact GitHub : « Édition des deux PC ne détruit aucune version. »** Rejouer les tests des tickets précédents, consigner le réellement testé et limites, tag uniquement si tous les critères satisfaits. Dépend #167 et DFU-020 #163. Aucune décision DEV ni mise en production.

## Ce qui a réellement été exécuté

Préparation cloud Linux x86_64 Rust 1.100.1 et Node 24.24.0, jsdom 31.3.0 du dépôt existant :
- Harnais Rust S19 sur contrats #141/#145 originaux : **23/23 tests** (8 #164, 5 #165, 7 #167 nouveaux, 3 garde-fous du scope S15 réexécutés).
- #166 **6/6 tests DOM** sur fixture, états conflit/vide/erreur/unknown, sélection explicite, confirmation sans effet et annulation.
- Total : **29/29 tests purs/DOM, 0 échec, 0 ignoré**. Ces preuves ne démontrent ni copie réelle, identité cryptographique, réseau, stockage, no-replace sur Windows, reprise, ni véritable préservation de deux contenus. Aucune suite complète S15–S18 intégrée rejouée ici, ni commit de code final, PR, tag ou clôture.

## Recette future DEV (uniquement après #163 et autorisations explicites)

| Cas | Attendu | État actuel |
|---|---|---|
| Deux appareils/VM isolés approuvés, deux dossiers de test distincts, grant et scope revus | Consentements séparés, refus tiers, chiffrement et révision validés, preuve identité | PENDING |
| Base commune vérifiée avant édition, modifications concurrentes distinctes sur les deux dossiers fictifs | Conflit signalé ; conserver les deux en l'état par défaut, pas de choix par horloge | PENDING, modèle pur seulement |
| Proposer deux copies distinctes | Noms revalidés, quota et collision, hash de chaque version avant/après, aucune source supprimée ni écrasée | PENDING |
| Annuler la décision avant effet | Aucun changement de contenu, journal ou partage ; boutons et focus accessibles | PENDING, DOM simulé seulement |
| Observation de suppression locale explicite vs édition pair | Tombstone retenue, copie pair intacte, remote delete OFF ; absence ou scan partiel ≠ suppression | PENDING, type pur seulement |
| Quota insuffisant, cible concurrente, révocation, crash/disque absent | Refus/inconnu, préservation des sources/versions, aucun retry automatique ; revue de journal commun | PENDING |
| Vérifier historique et rapport local expurgé | Deux preuves exactes, aucune donnée privée/clé/chemin brut ni journal distant réutilisé comme autorisation | PENDING |
| Rejouer suites précédentes et build Windows x64/ARM64 | Tests intégrés sur SHA unique, preuves CI et résultats manuels, DA Stitch validée | PENDING |

Ne pas lancer les deux appareils, réseau, mise à disposition de fichiers, mutation ou installation maintenant. Les preuves synthétiques sont celles d'une préparation hors effet, non le critère réel de deux PC. Pas de changement DA sans choix DEV. Le hash calculé d'un futur fichier devra être corroboré par handles réels et contrôles natifs ; ici seuls labels simulés.

**Décision DEV : PENDING.** NO-GO tant que #163 ou l'une des preuves P0 manque ou qu'un risque de perte de version demeure. Aucun tag, release, upload de données, clôture ou synchronisation réelle.
