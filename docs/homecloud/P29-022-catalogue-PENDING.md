# P29-022 (#335) — catalogue borné

Backend local : session/ACL propriétaire, enfant direct de dossier
opaque, requête SQL paramétrée, recherche littérale ASCII insensible
à la casse (aucun wildcard/chemin) ; union dossiers/fichiers, ordre
déterministe, page 1..64, offset borné, révision catalogue vérifiée en
transaction. Toute mutation catalogue invalide la suite de page ;
pas de mélange de résultats obsolètes. Recherche limitée au dossier
courant, pas de recherche globale ou index production.

Composant React de présentation dormant et contrôlé (aucun RPC,
route active, DA finale ou token) : recherche et pages précédent/
suivant, états vide, refus, périmé, indisponible, hors ligne masquant
métadonnées précédentes. #97/#119/#194 historiques. Vérification
clavier/Windows et design réel restent DEV PENDING.

Tests cloud : 26/26 Rust, 1/1 SSR ciblé et build React/Vite réussis.
