# P07-034 — Validation du jalon V0.5 : bibliothèques de jeux

**État : préparation des scénarios ; résultats d'intégration à compléter après #30–33.** Aucun GO, publication ou tag n'est déduit de ce document initial.

## Critère du jalon

Un plan ne déplace jamais arbitrairement un jeu géré par DRM/client. La détection doit rester en lecture seule ; un plan assisté est une information conditionnelle, jamais une promesse de déplacement réussi. Aucun exécutable de client n'est lancé sans action du développeur ; aucune jonction, suppression ou modification de manifeste/registre n'est requise par ce scénario.

## Scénarios reproductibles

| Test | Préparation | Résultat attendu | Preuve observée |
| --- | --- | --- | --- |
| Détection d'une bibliothèque | Fixtures artificielles de manifeste et répertoire, sans lire l'installation personnelle | Données et provenance explicites, client identifié seulement si prouvé | À consigner |
| Source inexistante, manifeste invalide/ambigu | Fixtures invalides et accès refusé simulé | Refus ou diagnostic lisible, aucun inventaire fictif | À consigner |
| Jeu client/DRM | Jeu fictif identifié comme géré par client, ou protection inconnue | Aucun déplacement autonome ; instructions natives seulement quand la provenance est établie | À consigner |
| Dossier ordinaire contre application | Répertoire fictif et preuve d'installation distinctes | Classe conservatrice ; inconnu ou application = refus | À consigner |
| Vérification d'un arbre | Créer deux dossiers artificiels avec fichiers et dossiers vides, comparer manifests | Tous les chemins, tailles et SHA-256 concordent | À consigner |
| Arbre divergent | Modifier un fichier fictif ou ajouter un chemin à une copie | Échec explicite, source intacte, aucun résultat annoncé comme publié | À consigner |
| Interface Stitch | Page Bibliothèques de jeux, états chargement, erreur, vide, filtre | UI cohérente, taille inconnue explicite, aucune action fictive en mode natif | À consigner |

## Validation sur Windows ARM64

1. Télécharger l'artefact de CI du commit intégré ou démarrer l'application native. N'utiliser que les fixtures de test. Vérifier la détection réelle en lecture seule seulement si le développeur autorise explicitement la consultation des bibliothèques installées. Ne pas exporter de chemins personnels sur GitHub.
2. Sélectionner un jeu et consulter le plan. Si le client, le DRM, la provenance ou la destination ne sont pas prouvés, le logiciel doit refuser tout déplacement autonome. Ne pas lancer un transfert de jeu réel pour valider cette étape.
3. Vérifier que les résultats sont explicitement qualifiés (estimé/mesuré, inconnu, non vérifié), et distinguent recommandations et opérations exécutées.
4. Rejouer les tests des tickets #30–33 sur les runners Linux et Windows ARM64. Reporter les résultats, le SHA de commit et les anomalies ; si un cas échoue, NO-GO jusqu'à résolution.

## Décision

Les résultats CI et la validation développeur sont requis. Quand la fonctionnalité est réellement intégrée et les critères satisfaits, consigner le GO et ouvrir la PR dev → main. Aucun tag n'est prévu sans accord explicite. Le sprint 6 peut être préparé en parallèle, mais les validations sur le socle intégré attendent le jalon V0.5.
