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

## Complément candidat frontend (25/12/2026)

Le premier composant contrôlé ne gérait ni chargement ni requêtes
concurrentes. Le candidat complète cette présentation avec un adaptateur
explicitement fourni (aucun adaptateur ni fixture par défaut) :

- Recherche littérale sur soumission explicite, 64 caractères ASCII ; aucun
  filtrage global simulé. Changement de texte = effacement immédiat de la
  précédente observation, invalidation de la requête ; les résultats tardifs
  ne peuvent pas repeupler l'écran. Aucun chargement au montage.
- Pages de 64 entrées maximum, total limité à 4096 ; la page suivante ou
  précédente transmet exactement la révision déjà observée (y compris
  retour à offset zéro), refuse une révision/total incohérent et n'expose
  jamais de navigation ni de lignes actives pendant chargement/refus.
- Projection stricte : références opaques, libellés selon contrat ASCII,
  taille sûre/null, dossier sans taille, champs exacts, doublons, limites,
  somme et recherche concordantes. Ces contrôles ne sont pas une preuve
  d'autorité sur un serveur ou un fichier. Aucune opération mutation.
- Présentation avec les couleurs et classes existantes de DiskForge (aucune
  nouvelle palette) et formulaire/boutons natifs, focus visible, retour au
  titre quand le résultat de pagination a supprimé l'élément focalisé.
- Changement d'identité de l'adaptateur = remount d'un nouveau scope sans
  données ni requête automatique ; `AbortSignal` plus identité de requête
  protègent aussi contre un adaptateur tardif ignorant l'annulation.

Le composant demeure **dormant** : aucune route de production, aucun RPC,
connexion, appel natif ou fixture affichée dans HomeCloud normal. Le
scope serveur, les ACL et l'intégration native doivent être validés
indépendamment avant toute activation. Le ticket #335 ne doit pas être
clôturé sur la seule preuve DOM. Le navigateur système de la VM cloud
pointe vers un exécutable absent ; téléchargement officiel Playwright
refusé HTTP 403 (tentative arrêtée), donc aucune validation visuelle,
Tab/Entrée réelle ni taille cible sous Windows n'est revendiquée.
