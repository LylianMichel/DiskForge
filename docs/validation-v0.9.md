# P07-039 — Cahier de validation V0.9 (préparation)

**Statut : EN ATTENTE.** Ce document définit la validation ; aucun GO, tag,
déploiement ou résultat d'un sprint non intégré n'est présumé. Le développeur
valide sur sa cible et donne la décision explicite avant clôture. Les sprints
précédents restent dans leur ordre d'intégration.

## Prérequis et traçabilité

- PR des tickets #35 (supports, permissions, chemins longs), #36 (benchmark),
  #37 (export/restauration), #38 (installateur) intégrées dans `dev` et leurs
  CI Linux/Windows pertinentes vertes. Ne jamais fermer #39 sur la seule
  préparation de ces branches.
- Indiquer commit `dev`, ID de chaque run CI, versions Rust / Node, version
  Windows, architecture x64 ou ARM64, type de support confirmé. Vérifier
  l'empreinte SHA-256 de l'exécutable/installeur et son architecture.
- Toutes les opérations interactives se font sous un compte non élevé,
  sur des répertoires de test neufs et des fichiers artificiels (sans données
  utilisateur, bibliothèques de jeux réelles, caches système ou jonctions
  réelles). Aucun débranchement de disque et aucune suppression automatique.

## Scénarios et critères de réception

| ID | Action / fixture | Attendu | Observé / preuve |
|---|---|---|---|
| A | Scanner l'arbre synthétique sur SSD/HDD/USB autorisés | Comptage et taille logique exacts si complet ; erreur/incomplétude explicite sinon | À faire |
| B | Tester le chemin Unicode >260 unités UTF-16 | Chemin lisible et contenu intact, ou limitation documentée si filesystem incompatible | À faire |
| C | Dossier absent, accès refusé ACL temporaire sur fixture, limites de scan | Aucun faux total, voisin conservé, refus explicite ; ACL restaurée | À faire |
| D | Benchmark sur 1 000 et 25 000 fichiers, 3 répétitions | Temps scan/agrégats et pic mémoire mesurés, protocole et limites ; cas partiel sans total | À faire |
| E | Copier un fichier synthétique sur NTFS local inter-volumes | SHA-256 et taille source/destination concordants, source intacte, journal terminal | À faire |
| F | Relancer même destination, provoquer annulation/interruption injectée par tests | Collision refusée, pas de remplacement, aucun original perdu | À faire |
| G | Exporter rapport/état uniquement dans destination explicite neuve | Schéma versionné, aucun chemin, nom de fichier, empreinte ni erreur brute ; collision ou format invalide refusé | À faire |
| H | Restauration depuis une sauvegarde réelle de fixture correspondant à un rapport local, puis sauvegarde de même nom et taille mais SHA-256 différent | Aperçu et confirmation native, refus hors périmètre, pas d'écrasement ; état intact en erreur, aucun import JSON/CSV | À faire |
| I | Installer sur environnement Windows propre x64 et ARM64, sans privilège inutile | Démarrage de l'app native, architecture/empreinte correctes, erreurs explicites si WebView2 absent, désinstallation documentée | À faire |
| J | Redémarrage app et contrôle journal / rapport, relecture des fixtures | Historique de test cohérent, hashes originaux inchangés, pas de fichiers système supprimés | À faire |

Les scénarios G/H doivent suivre le périmètre réel documenté de #37 :
ne pas transformer un export/une restauration de rapport en opération
sur des fichiers source, cache, registre ou données personnelles. Le scénario
I est réalisé en VM ou environnement de test explicitement autorisé ; le
build Windows en CI seul ne prouve pas une installation réelle. Les pannes
matérielles sont simulées uniquement via les tests injectés existants
(P07-029), jamais en débranchant un vrai support.

## Tableau des preuves

Compléter après exécution effective :

| Source | Commit / run / résultat |
|---|---|
| Test Linux verrouillé | En attente |
| CI Windows ARM64 verrouillée | En attente |
| CI packaging Windows x64 | En attente |
| CI packaging Windows ARM64 | En attente |
| Support(s) SSD/HDD/USB réel(s) | En attente |
| Benchmark Linux et Windows | En attente |
| Export/restauration manuels | En attente |
| Installation propre Windows x64 et ARM64 | En attente |
| Rapport final sans chemins personnels | En attente |
| Décision développeur GO / NO-GO | En attente |

## Conditions de GO

Vérifier toutes les preuves correspondant au périmètre réellement annoncé.
Conditions essentielles : rapport et copie vérifiés, aucune suppression de
fichier système, données sources intactes, refus des entrées invalides,
non-écrasement, possibilité de lisibilité du journal après redémarrage,
limitations et plateformes non vérifiées clairement annoncées.

Un défaut bloquant, une CI en échec, un contrôle manuel manquant, une
restauration échouée ou une ambiguïté d'intégrité impose NO-GO pour ce
périmètre ; ouvrir un ticket de correction ou garder une bêta avec limites.
Ne pas fermer #39, fusionner vers main ou créer un tag par présomption.
La version V1.0 stable appartient à la validation finale du sprint 7 (#44).
