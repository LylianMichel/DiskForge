# P07-034 — Validation du jalon V0.5 : bibliothèques de jeux

**État : #30–33 intégrés dans dev, tests automatisés réussis. Validation manuelle et décision GO encore attendues.** Aucune publication ou tag n'est déduit des seuls tests automatisés.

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

## Preuves automatisées observées

- PR [#207](https://github.com/LylianMichel/DiskForge/pull/207), [#208](https://github.com/LylianMichel/DiskForge/pull/208), [#209](https://github.com/LylianMichel/DiskForge/pull/209), [#210](https://github.com/LylianMichel/DiskForge/pull/210) fusionnées dans dev ; CI de chaque PR réussie sur Linux et Windows ARM64 après correction de la fixture Windows #207.
- Dernier run intégré des fonctionnalités : [51466562257](https://github.com/LylianMichel/DiskForge/actions/runs/51466562257), head `19b2a9ac008dca4d07b6ad6aefa19b55a3b86725`. Linux : 100 tests Rust (65 natifs, 20 scanner, 13 domaine, 2 exercice), 9 tests frontend, build et formatage. Windows ARM64 : 63 tests natifs + 18 scanner, compilation Tauri et contrôle PE/SHA-256 réussis.
- Le véritable entrypoint Windows de sélection de métadonnées Steam/Epic a passé les fixtures ; les tests de policy refusent le déplacement autonome lorsque les preuves de protection/droits manquent. La classification reste conservatrice, et les plans affichés ne sont pas des commandes exécutables.
- Les tests de comparaison de dossiers prouvent l'égalité (y compris dossiers vides), le refus de divergences, liens, racines, ambiguïtés et annulation. Aucun fichier source n'est effacé. Le frontend utilise des mocks pour les dialogues/IPC ; l'interaction réelle reste à vérifier par le développeur.
- **Limites** : détection Steam/Epic par dossiers de manifestes explicitement choisis ; autres clients non pris en charge ; tailles déclarées et chemins non corroborés indiqués comme tels ; aucun déplacement automatique de jeu ; comparaison de dossiers en lecture seule. Pas de preuve d'installation personnelle ni de mouvement réel de jeu.

## Validation sur Windows ARM64

1. Télécharger l'artefact de CI du commit intégré ou démarrer l'application native. N'utiliser que les fixtures de test. Vérifier la détection réelle en lecture seule seulement si le développeur autorise explicitement la consultation des bibliothèques installées. Ne pas exporter de chemins personnels sur GitHub.
2. Sélectionner un jeu et consulter le plan. Si le client, le DRM, la provenance ou la destination ne sont pas prouvés, le logiciel doit refuser tout déplacement autonome. Ne pas lancer un transfert de jeu réel pour valider cette étape.
3. Vérifier que les résultats sont explicitement qualifiés (estimé/mesuré, inconnu, non vérifié), et distinguent recommandations et opérations exécutées.
4. Rejouer les tests des tickets #30–33 sur les runners Linux et Windows ARM64. Reporter les résultats, le SHA de commit et les anomalies ; si un cas échoue, NO-GO jusqu'à résolution.

## Décision

Les résultats CI ont été obtenus ; la validation développeur est toujours requise. Les cases de preuve manuelle restent à renseigner, et le ticket #34 ne doit pas être clôturé en leur absence. Quand la fonctionnalité est réellement intégrée et les critères satisfaits, consigner le GO et ouvrir la PR dev → main. Aucun tag n'est prévu sans accord explicite. Le sprint 6 peut être préparé en parallèle, mais les validations sur le socle intégré attendent le jalon V0.5.
