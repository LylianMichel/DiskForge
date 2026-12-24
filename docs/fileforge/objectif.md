# P11-001 (#87) — Objectif du module FileForge

**Proposition à valider par DEV.** FileForge sera un module de DiskForge Ultimate, sans nouveau dépôt, installateur ni remplacement de l'Explorateur Windows. Référence conservée : [P07-001](https://github.com/LylianMichel/DiskForge/issues/1) et [objectif DiskForge](../Objectif.md). La porte V1.1 #86 et le choix final du périmètre restent obligatoires.

## Problème utilisateur

L'utilisateur veut retrouver un fichier, parcourir ses dossiers et déplacer/coller des documents vers un autre emplacement sans quitter DiskForge et sans perdre de données. Le scanner existant connaît déjà les tailles, les chemins et les opérations vérifiées ; une seconde implémentation créerait des incohérences.

## V1.0 FileForge, correspondant au module V2.0 Ultimate

- Navigation dans une racine choisie explicitement : affichage paginé/virtualisé, métadonnées et fil d'Ariane, ouverture via l'association OS existante.
- Onglets, favoris locaux, historique précédent/suivant, liste/grille, double panneau.
- Création de dossier/renommage/copie/déplacement avec aperçu, confirmation, collisions, file de tâches, progression, annulation et contrôle des copies inter-volumes ; politique commune #81/#83.
- Recherche récursive annulable, index facultatif partagé #82, exclusions et invalidation ; résultats filtrés.
- Menus contextuels internes, aperçus de types sûrs sans exécuter le contenu, corbeille native seulement si supportée et confirmée, journal/reprise explicite.
- Accessibilité, grands dossiers/chemins longs et supports autorisés, packaging commun DiskForge.

Ces fonctions reprennent les tickets P11-010 à P11-044 ; elles constituent une cible, non des fonctionnalités déjà implémentées. Priorité P0 : navigation et refus de sortie de racine, opération non destructive vérifiée, aucune autorisation dérivée d'un index.

## Hors périmètre de la préparation Sprint 9

Aucune mutation réelle, suppression ou déplacement automatique, modification système/associations, accès sans sélection, exécution de fichiers pour produire un aperçu, index forcé, synchronisation en arrière-plan ni stockage cloud. Ne pas introduire FileForge dans les routes actives avant validation du shell et du design. SyncForge reste un autre module et une autre roadmap. Pas d'extension de privilèges administrateur.

## Scénario final reproductible (proposé)

Deux racines **fictives** A et B, aucun disque réel visé. A est un dossier contenant :

| Nom | Taille logique | Type/extension |
|---|---:|---|
| cours.txt | 12 octets | texte |
| image.png | 30 octets | image |
| notes.txt | 18 octets | texte |

B est vide au départ. En mode FileForge, le visiteur choisit A via le dialogue natif, ouvre la vue liste ; recherche `txt` (2 résultats, 30 octets) puis utilise le volet B choisi séparément. Prévisualiser le plan de copie de `notes.txt` de 18 octets et confirmer sur fixture. Une future intégration native doit comparer la taille et SHA-256 ; l'original reste identique après copie. Une seconde copie vers B doit signaler la collision sans écraser automatiquement. Un chemin sortant ou une racine absente doit être refusé avant toute opération.

Données de l'exercice #90 uniquement simulées sous forme de métadonnées ; aucune image ou document réel n'est nécessaire.

## Critères à valider

- Navigation conforme à la DA Stitch existante ; au moins un parcours clavier/focus.
- 3 éléments en A, recherche 2 éléments txt et somme exacte 30 octets ; ordre déterministe.
- Copie fictive future de 18 octets à B, intégrité des deux exemplaires, original préservé.
- Collision, annulation, erreurs, chemin non autorisé : refus lisible sans modification.
- Journal/état de tâche durable avec données locales ; cache ne donne pas droit d'accès.
- DEV confirme objectif, exclusions et scénario avant de clôturer #87.

**Décision DEV :** EN ATTENTE. Aucun nouveau dépôt, aucune modification de l'application.
