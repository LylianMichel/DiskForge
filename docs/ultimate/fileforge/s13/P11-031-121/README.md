# #121 aperçu
Texte UTF8 fixture ≤64KiB/2000 lignes, rendu React inerte échappé. Tous autres formats unsupported, aucun fichier lu, pas d'iframe, URL ni exécution. 4 tests purs/SSR; pas WebView natif. Garde OFF jusqu'à intégration.

## Vérification DOM de fixture

Le test frontend `tests/frontend/fileforge-preview-fixture.test.mjs` est inclus dans la suite CI habituelle. Il monte le vrai composant de fixture avec React/JSDOM, vérifie les bornes exactes de texte, le rendu des états vide, annulé, indisponible et refusé, ainsi que l'absence de nœuds exécutables ou de ressources actives dans le DOM. Aucun chemin, accès fichier, WebView système, association OS ou IPC n'est ajouté. Il ne prouve pas une intégration native ni une recette graphique Windows. Les dépendances #120/#119 et la décision #121 restent ouvertes.
