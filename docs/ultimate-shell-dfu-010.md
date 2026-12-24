# DFU-010 — Coque modulaire (préparation S8, candidat non livré)

Patch préparé sur le candidat S5–S7 `306b855abbe` puis appliqué et vérifié sur le parent exact DFU-005 (#80) `961a9a48f07dad1cdbf901ca7081ae2971ae25f8`. Cette branche préparatoire ne valide ni le candidat Windows, ni la version V1.1 ; il reste soumis aux dépendances du ticket #85 et à la validation du développeur.

## Périmètre

- `src/stitch/moduleRegistry.ts` décrit les trois modules et les routes historiques ; tous les écrans historiques appartiennent encore à DiskForge, **y compris** Explorateur. FileForge et SyncForge ne disposent d'aucune vue opérationnelle.
- Les flags sont une configuration de livraison figée, pas des préférences, et ne constituent pas une autorisation IPC. `storage` est le seul flag actif. Les flags ne sont lus ni depuis le stockage local, ni depuis les URL, ni depuis le réseau. Un flag seul ne suffira jamais à monter une nouvelle route : une implémentation réelle et une capacité backend validée devront être ajoutées explicitement.
- Navigation originale et ordre de présentation conservés. Une variante groupée selon DFU-003 est préparée mais **non activée** avant décision du développeur : Analyse, Fichiers, Opérations, Intégrations ; les groupes vides Synchronisation et Préférences ne s'affichent pas.
- Les liens existants, l'identité visuelle Stitch, la largeur repliable, les icônes, les indicateurs natif/démo et la clé `diskforge-theme` sont conservés. Pas de nouvel écran démo fictif.
- Les routes futures réservées `#/fileforge`, `#/recherche`, `#/syncforge`, `#/synchronisation`, `#/sauvegardes`, `#/parametres` et leurs sous-chemins affichent une indisponibilité explicite et un lien de retour. Une ouverture à froid ne lance aucun appel IPC. Un lien invalide non réservé conserve le repli historique sur le tableau de bord.
- Si l'utilisateur vient d'une vue existante, la coque conserve le moteur d'inventaire et son suivi en mémoire : consulter une indisponibilité n'annule ni ne relance implicitement un scan ou une vérification. La navigation ne rajoute aucune commande ni permission, ni protocole/shell, ni réseau, ni accès fichiers/SQLite.

## Activation future — non incluse

1. Valider le périmètre et la variante visuelle avec le développeur.
2. Implémenter et tester les contrats natifs, garde-fous et capacité de version DFU-005/006.
3. Déclarer une vue nouvelle explicitement dans le registre typé, après contrôle de disponibilité native et de version. Les commandes restent refusées côté moteur si non supportées, même si le renderer est modifié.
4. Ajouter les tests de refus et de non-régression, vie privée, annulation et journal adaptés au module ; conserver routes historiques et accès Historique/Transferts.

## Vérification

`npm run build` et `npm run test:frontend` (tests DOM JSDOM, adapter simulé, aucun fichier utilisateur ni IPC Tauri réel). La suite couvre anciennes routes et thèmes, flags OFF, liens directs indisponibles, absence d’appel natif initial et maintien de l’état natif lors du retour, et non-injection de données fictives. Les preuves exactes sont conservées dans le rapport local de test ; les tests Windows et validations de design restent distincts.

Preuves sur parent exact #80 : `npm ci --offline` avec cache isolé (137 paquets), build TypeScript/Vite réussi (2269 modules), **13/13 tests frontend** (dont coexistence routes anciennes/flags OFF/retour sans nouvel IPC, et parité des contrats v1), 0 échec/ignoré. Lockfile unchanged ; aucun test IPC Tauri réel, Windows ou décision de design DEV. V1.1 non validée.
