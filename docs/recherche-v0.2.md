# P07-017 — Recherche des fichiers observés

L'explorateur et les fichiers volumineux interrogent l'inventaire natif complet, paginé. Le filtre de chemin (sous-chaîne, sans distinction de casse), l'extension exacte (sans distinction de casse, point facultatif), la catégorie sans extension et les dates UTC se combinent avec le seuil de la page.

Les entrées sont validées dans Rust : longueur de texte, extension sans séparateur de chemin, période cohérente, limites timestamp ; toute requête invalide affiche une erreur. La recherche ne prend jamais un chemin à ouvrir et ne relit pas le disque. Les modifications inconnues sont exclues seulement lorsque la période est activée. Les bornes de dates visibles sont inclusives à la journée UTC ; la borne supérieure transmise est exclusive. Le tableau ajoute la date et son tri, inconnues en dernier.

L'interface conserve la DA Stitch. Le formulaire ne déclenche la recherche que sur validation, revient à la première page et permet de réinitialiser sans ambiguïté. Les résultats d'une réponse obsolète sont ignorés. Aucun accès privilégié ni opération de fichier.

Vérification Linux : 9/9 tests natifs, dont combinaison de filtres et données au-delà de la 100e entrée, et rejets ; build TypeScript/Vite réussi ; 3/3 tests DOM étendus (formulaire, date UTC, tri, période invalide, réinitialisation, pagination et erreur). Vérification CI ARM64 restante.
