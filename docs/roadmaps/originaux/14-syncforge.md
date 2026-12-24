# SyncForge — Synchronisation multi-PC

> Cahier des charges et roadmap autonome • Projet 14/31 • Version du plan : 3.0 (backlog et répartition IA / développeur) • 22 décembre 2026

## 1. Objectif et périmètre

Synchroniser des dossiers sélectionnés entre appareils en préservant les versions en cas de conflits.

**Livrable V1.0 :** Deux appareils, sync chiffrée LAN, reprise, conflits et export historique.

**Effort indicatif :** 8–14 semaines (estimation de conception pour un étudiant développant régulièrement ; à revoir après prototype).

Ce document est un plan de développement, pas une application déjà réalisée. Les intégrations, dépendances, licences, tarifs et versions doivent être confirmés sur leurs documentations officielles avant implémentation.

## 2. Stack et architecture proposées

**Technologies :** Rust + Tauri + React/TS + SQLite; service pair-à-pair ou serveur TLS.

**Flux :** Watcher → index et empreintes → négociation changements → transfert par blocs → validation/commit → conflits et historique.

**Structure initiale du dépôt (à adapter au framework retenu)**

~~~text
syncforge/
  src-tauri/src/{commands,domain,services,adapters}/
  src/{pages,components,features,lib}/
  migrations/
  tests/{fixtures,integration,e2e}/
  docs/
  README.md
  LICENSE
  .gitignore
~~~

### Modèle de données initial

Les structures sont des entités de conception ; les champs, clés étrangères, index et contraintes seront finalisés lors de V0.1.

| Entité | Champs initiaux |
|---|---|
| `Device` | `id,public_key` |
| `Folder` | `id,root,policy` |
| `FileVersion` | `path,hash,rev,device` |
| `Transfer` | `id,blocks,status` |
| `Conflict` | `path,versions` |
| `Tombstone` | `path,rev` |

Règles : identifiants stables, migrations versionnées, validation aux frontières, champs inconnus conservés comme tels, dates stockées sans ambiguïté et sauvegardes testées lorsque des données persistent.

### Écrans à concevoir

- Appareils jumelés.
- Dossiers.
- État de synchronisation.
- Conflits.
- Historique.
- Sauvegarde.

## 3. Préparation — avant V0.1

- [ ] Créer le dépôt Git, le README, une licence choisie selon le projet, un .gitignore et une branche de développement.
- [ ] Créer les issues de chaque version ci-dessous, distinguer tâches bloquantes et améliorations, et préparer un jeu de données fictif ou de test légalement utilisable.
- [ ] Installer les outils de la stack retenue, verrouiller les versions de dépendances, documenter le démarrage et établir les cibles OS.
- [ ] Confirmer dans les docs officielles les mécanismes externes nécessaires ; pour chaque intégration, noter URL, date, authentification, droits, quotas, formats, limites et solution de repli.
- [ ] Définir les interfaces des services, la stratégie de stockage, les permissions, les cas d’erreur et le choix d’une interface originale accessible.
- [ ] Configurer lint, formatage, tests unitaires et intégration dans la CI ; protéger les secrets et garder les données réelles hors des fixtures.

## 4. Roadmap exécutable

Traiter chaque version dans l’ordre ; ne créer le tag Git correspondant qu’une fois les critères validés. Si une intégration reste bloquée, documenter une solution de repli ou repousser la fonctionnalité, sans annoncer qu’elle fonctionne.

### V0.1 — Index local

- [ ] **14.01.01** — Scanner dossier choisi et hash en streaming.
- [ ] **14.01.02** — Stocker versions et métadonnées.
- [ ] **14.01.03** — Watcher avec rescan de réconciliation.
- [ ] **14.01.04** — Détecter liens sortants.

**Critère de validation :** Renommer/modifier fichier met index à jour et ne suit pas liens interdits.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

### V0.2 — Protocole

- [ ] **14.02.01** — Définir manifeste versionné et messages typés.
- [ ] **14.02.02** — Simuler échange de deux index.
- [ ] **14.02.03** — Calculer changements et blocs manquants.
- [ ] **14.02.04** — Rejeter traversées de chemin.

**Critère de validation :** Deux arbres identiques produisent zéro transfert; messages invalides rejetés.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

### V0.3 — Transport

- [ ] **14.03.01** — Mettre canal TLS et appairage via code/empreinte.
- [ ] **14.03.02** — Autoriser dossier par appareil.
- [ ] **14.03.03** — Transfert par blocs avec limite.
- [ ] **14.03.04** — Vérification hash et écriture atomique.

**Critère de validation :** Un appareil non approuvé ne lit rien; transfert interrompu reprend sans corruption.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

### V0.4 — Conflits

- [ ] **14.04.01** — Détecter éditions concurrentes par versions de base.
- [ ] **14.04.02** — Conserver copies distinctes.
- [ ] **14.04.03** — Interface résolution.
- [ ] **14.04.04** — Traiter suppression explicite avec tombstones.

**Critère de validation :** Édition des deux PC ne détruit aucune version.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

### V0.5 — Exploitation

- [ ] **14.05.01** — Ajouter planification, pause et limites débit.
- [ ] **14.05.02** — Gérer fichiers volumineux et quota.
- [ ] **14.05.03** — Export journal.
- [ ] **14.05.04** — Sauvegarde et récupération.

**Critère de validation :** Le service reprend après veille et déconnexion sans double fichier.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

### V0.9 à V1.0 — Sécurité

- [ ] **14.06.01** — Tester révocation, MITM simulé, chemins malveillants.
- [ ] **14.06.02** — Deux PC LAN avec dossier test.
- [ ] **14.06.03** — Documenter NAT et accès distant hors MVP.
- [ ] **14.06.04** — Installer service optionnel.

**Critère de validation :** Synchronisation bidirectionnelle chiffrée, restaurable, confinée aux dossiers autorisés.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

## 5. Sécurité, contraintes et cas limites

Chiffrement en transit, appairage explicite, révocation, chemin borné; suppression distante désactivée initialement; préserver fichiers modifiés des deux côtés; pas de partage public par défaut.

- Ne jamais persister de secrets en clair dans Git, les fichiers de configuration exportés ou les logs.
- Contrôler et valider entrées, chemins, schémas de données et permissions au niveau du service qui effectue l’action.
- Prévoir des erreurs explicites, délais d’attente, annulation et reprise lorsque nécessaire ; ne pas signaler de succès en cas de résultat non vérifié.

## 6. Plan de tests

| Type | Vérifications attendues |
|---|---|
| Unitaire | Modèles, validation, transformations, règles métier, formats et calculs. |
| Intégration | Adaptateurs, base/migrations, opérations de fichiers ou services réels en environnement de test, gestion des erreurs. |
| E2E | Parcours principal depuis l’interface et scénario utilisateur en échec, sur environnement cible. |
| Sécurité | Refus de permissions, entrées malformées, données sensibles, opérations destructives et limites d’accès. |
| Régression | Rejouer les cas critiques à chaque version, vérifier mise à jour et comportement après redémarrage. |

**Cas spécifiques obligatoires :**

- [ ] Conflit simultané.
- [ ] suppression.
- [ ] hash différent.
- [ ] lien.
- [ ] appareil révoqué.
- [ ] crash.
- [ ] disque plein.
- [ ] fichier verrouillé.

Pour chaque cas, consigner préconditions, action, résultat attendu, résultat observé, test automatisé éventuel et version testée. Les mocks ne valident pas à eux seuls une intégration externe réelle.

## 7. Mise en production / distribution

- [ ] Préparer un build de production et le tester sur environnement propre sans dépendances de développement.
- [ ] Vérifier les migrations, l’installation/désinstallation ou le déploiement, et les possibilités d’export ou de sauvegarde.
- [ ] Rédiger README : installation, lancement, utilisation, configuration, FAQ, limites et licences des dépendances.
- [ ] Publier changelog, version sémantique, captures de l’interface originale et démo ; documenter les plateformes réellement testées.
- [ ] Créer une release candidate, recueillir des retours, corriger les blocages, puis publier la V1.0. Si des blocages subsistent, rester en bêta.

## 8. Définition de terminé (V1.0)

- [ ] Deux appareils, sync chiffrée LAN, reprise, conflits et export historique.
- [ ] Tous les critères de chaque version sont validés, ou toute fonctionnalité reportée est explicitement exclue de la release.
- [ ] Les tests critiques passent ; aucune erreur bloquante connue n’est masquée.
- [ ] Une nouvelle personne peut installer et reproduire le parcours principal en suivant la documentation.
- [ ] Les données et les erreurs sont traçables ; les sources externes et limitations sont indiquées.

## 9. Suite après la V1.0

Prioriser les améliorations selon retours, mesures réelles, maintenabilité et disponibilité des intégrations. Ne pas élargir le périmètre avant stabilisation des fonctionnalités essentielles.

---

## 10. Parcours de zéro à la V1.0 — backlog d’issues ordonné

> Extension du cahier des charges : les issues ci-dessous sont une proposition de travail, à créer dans GitHub ou GitLab. Elles ne sont ni réalisées ni créées sur un dépôt distant.

### 10.1 Ce qu’il faut savoir avant de commencer

- **Stack de départ proposée :** Rust/Tauri + React/TypeScript + SQLite. Si la section 2 donne plusieurs alternatives, rester sur celle choisie ici pour le MVP ; étudier les autres après validation.
- **Outils :** Git, éditeur de code (VS Code par exemple), Rust stable, Cargo, Node.js LTS et npm, prérequis Tauri pour l’OS cible, notamment Windows, SQLite via bibliothèque ou outil de développement. Deux dossiers, puis deux machines LAN de test et bibliothèque TLS reconnue. Ne pas installer les composants facultatifs avant qu’une issue ne les nécessite.
- **Mini-exercice d’apprentissage :** Comparer deux dossiers locaux, créer un manifeste d’empreintes et lister les différences.
- **Démonstration cible (V1.0) :** Appairer deux agents sur LAN, synchroniser puis conserver deux versions concurrentes.
- **Notions de base :** terminal et chemins, Git (commit/branche), types et fonctions, erreurs/exception ou Result, tests unitaires, JSON et SQL si la stack utilise une base, HTTP si une API est requise.
- **Sources :** utiliser les instructions officielles des outils et noter les versions réellement installées. Ce guide n’affirme pas que tous les SDK, commandes de scaffolding ou intégrations sont disponibles sur chaque OS.


**Vérifications de départ dans le terminal**

```bash
git --version
rustc --version
cargo --version
node --version
npm --version
```

Si une commande est introuvable, ne pas continuer à l’aveugle : ouvrir le site officiel de l’outil, installer la version stable adaptée à l’OS, relancer le terminal, puis revérifier. Pour PostgreSQL, psql peut être facultatif si un autre client est retenu ; pour Python sous Windows, le lanceur py peut être disponible. Pour Docker, un refus d’accès ne justifie pas une élévation permanente.

**Premier code à écrire, sans dépendance externe**

1. Créer une donnée fictive conforme au mini-exercice et un type/modèle avec champs nommés. Écrire une fonction pure qui transforme ou valide cette donnée ; afficher son résultat dans le terminal.
2. Ajouter un test qui passe, puis un cas invalide qui échoue proprement. Corriger le code avant de continuer. Tester le modèle sans interface ni appel réseau.
3. Initialiser le framework retenu avec son guide officiel ; afficher ce résultat fictif dans une page ou une commande CLI. Une fois le squelette fonctionnel, brancher le vrai service métier sur cet écran.
4. Ajouter une base de test uniquement si le projet la requiert ; commencer avec des données synthétiques, une migration et un test de lecture/écriture. Ne connecter aucun compte personnel ou outil système privilégié avant le ticket dédié.

**Après chaque ticket :** vérifier l’entrée normale et un cas limite, lancer les commandes de test existantes (par exemple cargo test dans un crate Rust, python -m pytest si pytest est installé, npm test si le script est configuré), relire git diff et git status, noter le résultat puis committer.

### 10.2 Méthode de travail (une issue à la fois)

1. Lire le titre, le ticket précédent et le critère attendu. Créer une branche feat/PXX-NNN-description (ou fix/…, docs/…).
2. Commencer par une fixture ou un exemple minimal ; écrire un test de comportement avant de connecter un système réel lorsque possible.
3. Implémenter seulement le périmètre de l’issue, avec validation des entrées et gestion des erreurs ; lancer les tests et compiler.
4. Vérifier le critère d’acceptation, joindre la preuve (capture, sortie de test, rapport ou diff), puis faire un commit avec l’ID dans le message et une MR/PR vers dev si cette branche existe.
5. Fermer l’issue seulement si le résultat est validé. En cas de blocage, garder le ticket ouvert et inscrire raison/solution de repli. Passer au ticket suivant uniquement quand la dépendance est satisfaite.

**Priorités :** P0 = nécessaire au parcours de départ ou au jalon ; P1 = amélioration conditionnelle à arbitrer ; P2 = option après V1.0. Le chaînage est volontairement séquentiel pour un débutant ; les tickets P1/P2 non requis peuvent être déplacés avec mise à jour des dépendances.

**Commandes Git minimales (dans un nouveau dossier vide de ton projet)**

```bash
git init
git status
# Créer README.md et .gitignore avant d’ajouter les fichiers.
git add README.md .gitignore
git commit -m "Initialisation du projet"
# Créer la branche de développement après le premier commit.
git switch -c dev
# Pour chaque ticket : créer une branche dédiée depuis dev.
git switch -c feat/PXX-NNN-description
```

Remplacer PXX-NNN-description par l’identifiant et le titre de l’issue. Configurer l’auteur Git si nécessaire. Pour Windows, utiliser PowerShell ou Git Bash selon les outils ; les commandes spécifiques au framework sont à consigner après vérification de sa documentation.

### 10.3 Sprint 0 — installation et premier projet

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P14-001 | Comprendre le but et préparer un exemple fictif | — | learning · P0 | docs/objectif.md : écrire le problème utilisateur, la V1.0, les exclusions et le scénario final de ce projet. | **DEV** | Proposer un exemple, expliquer le problème et suggérer des critères. | Choisir le besoin, le périmètre et les exclusions ; valider le scénario final. |
| ☐ P14-002 | Installer et vérifier les outils | P14-001 | setup · P0 | Installer uniquement les outils retenus depuis les sources officielles : Git, éditeur de code (VS Code par exemple), Rust stable, Cargo, Node.js LTS et npm, prérequis Tauri pour l’OS cible, notamment Windows, SQLite via bibliothèque ou outil de développement. Deux dossiers, puis deux machines LAN de test et bibliothèque TLS reconnue. Ouvrir un terminal, vérifier leurs versions, noter versions et OS dans docs/setup.md. Si un outil manque, le corriger avant la suite. | **DEV** | Expliquer les prérequis, rédiger la checklist et diagnostiquer les erreurs. | Installer les outils officiels, autoriser les opérations et vérifier versions/OS sur sa machine. |
| ☐ P14-003 | Créer le dossier, Git et le README | P14-002 | setup · P0 | Dépôt local initialisé ; git status fonctionne ; README et .gitignore présents, aucune clé ni donnée réelle dans Git. | **IA** | Créer le squelette Git, README, gitignore et les fichiers initiaux. | Confirmer le dossier, la visibilité et la licence ; vérifier le dépôt et les secrets. |
| ☐ P14-004 | Apprendre les bases du langage et du framework | P14-003 | learning · P0 | Réaliser le mini-exercice ci-dessus dans un dossier de test ; expliquer ses entrées, sorties et une erreur. Ne pas commencer les intégrations réelles. | **DEV** | Expliquer les concepts, proposer un exercice et donner des indices. | Faire le mini-exercice, comprendre et expliquer le code avant de poursuivre. |
| ☐ P14-005 | Initialiser et démarrer un squelette du projet | P14-004 | setup · P0 | Suivre la documentation officielle du framework choisi, figer les dépendances ; le squelette démarre et affiche le nom du projet ou un résultat CLI. Noter la commande réellement utilisée dans le README. | **IA** | Initialiser le squelette, configurer dépendances et lancer les vérifications disponibles. | Ouvrir l’application sur l’environnement cible, confirmer commandes et choix de stack. |
| ☐ P14-006 | Définir les modules, contrats et données | P14-005 | architecture · P0 | Créer les dossiers de la section 2 ; écrire les interfaces (entrées, sorties, erreurs), le modèle et une fixture. Aucun réseau ni privilège requis dans ce premier socle. | **PARTAGÉ** | Proposer contrats, modèles, fixtures et structure, implémenter les décisions validées. | Choisir l’architecture, relire contrats et décider du périmètre des services. |
| ☐ P14-007 | Créer le premier test et le cycle Git | P14-006 | test · P0 | Ajouter un test minimal du domaine et un test invalide ; lancer les tests, le formatage et le build documentés ; premier commit local propre. | **IA** | Écrire les premiers tests, configurer scripts et automatiser les checks locaux. | Relire les assertions, reproduire un test et autoriser le commit si pertinent. |
| ☐ P14-008 | Préparer intégrations et environnement de test | P14-007 | research / sécurité · P0 | Identifier les points externes du schéma, vérifier docs, permissions, licences, tarifs et outils disponibles ; inscrire les inconnues, créer mocks/fixtures ; prévoir VM ou sandbox si action système. | **PARTAGÉ** | Recenser les intégrations, documenter options, mocks et scénarios de refus. | Vérifier droits, licences, tarifs, accès et environnement réel ; donner les autorisations nécessaires. |
| ☐ P14-009 | Configurer le tableau de suivi et la CI | P14-008 | project / CI · P0 | Créer les milestones et issues selon les identifiants de ce document, labels et priorités ; pipeline de tests du squelette vert ou blocage expliqué. Aucun ticket distant n’est créé par ce document. | **PARTAGÉ** | Préparer issues, labels, milestones et pipeline local. | Valider le backlog, choisir dépôt et branche, autoriser la création distante et vérifier CI. |

**Gate Sprint 0 :** le mini-exercice, le squelette et le premier test fonctionnent localement, et les versions/commandes sont documentées. Rien n’est encore annoncé comme fonctionnalité V1.0.

### 10.4 Sprint 1 — V0.1 — Index local

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P14-010 | Scanner dossier choisi et hash en streaming. (tâche roadmap 14.01.01) | P14-009 | sécurité · P0 | services/ ou adapters/ — Cas autorisé réussi et cas refusé explicite ; opération interrompue ou invalide sans corruption. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Coder validations/contrôles et tests négatifs, préparer preuve sans données sensibles. | Relire les frontières, valider cas de refus et vérifier les opérations réelles autorisées. |
| ☐ P14-011 | Stocker versions et métadonnées. (tâche roadmap 14.01.02) | P14-010 | data / backend · P0 | migrations/ ou services/ — Données de test valides traitées comme prévu ; entrée invalide rejetée ; redémarrage/réimport contrôlé si pertinent. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter modèle, service/migration ou import/export, fixtures et contrôles de validation. | Valider modèle et contraintes, vérifier persistance, exactitude et respect des données. |
| ☐ P14-012 | Watcher avec rescan de réconciliation. (tâche roadmap 14.01.03) | P14-011 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P14-013 | Détecter liens sortants. (tâche roadmap 14.01.04) | P14-012 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P14-014 | Valider et clôturer le jalon V0.1 | P14-013 | QA / milestone · P0 | Critère du jalon : Renommer/modifier fichier met index à jour et ne suit pas liens interdits. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.5 Sprint 2 — V0.2 — Protocole

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P14-015 | Définir manifeste versionné et messages typés. (tâche roadmap 14.02.01) | P14-014 | data / backend · P0 | migrations/ ou services/ — Données de test valides traitées comme prévu ; entrée invalide rejetée ; redémarrage/réimport contrôlé si pertinent. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter modèle, service/migration ou import/export, fixtures et contrôles de validation. | Valider modèle et contraintes, vérifier persistance, exactitude et respect des données. |
| ☐ P14-016 | Simuler échange de deux index. (tâche roadmap 14.02.02) | P14-015 | data / backend · P0 | migrations/ ou services/ — Données de test valides traitées comme prévu ; entrée invalide rejetée ; redémarrage/réimport contrôlé si pertinent. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter modèle, service/migration ou import/export, fixtures et contrôles de validation. | Valider modèle et contraintes, vérifier persistance, exactitude et respect des données. |
| ☐ P14-017 | Calculer changements et blocs manquants. (tâche roadmap 14.02.03) | P14-016 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P14-018 | Rejeter traversées de chemin. (tâche roadmap 14.02.04) | P14-017 | sécurité · P0 | services/ ou adapters/ — Cas autorisé réussi et cas refusé explicite ; opération interrompue ou invalide sans corruption. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Coder validations/contrôles et tests négatifs, préparer preuve sans données sensibles. | Relire les frontières, valider cas de refus et vérifier les opérations réelles autorisées. |
| ☐ P14-019 | Valider et clôturer le jalon V0.2 | P14-018 | QA / milestone · P0 | Critère du jalon : Deux arbres identiques produisent zéro transfert; messages invalides rejetés. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.6 Sprint 3 — V0.3 — Transport

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P14-020 | Mettre canal TLS et appairage via code/empreinte. (tâche roadmap 14.03.01) | P14-019 | sécurité · P0 | services/ ou adapters/ — Cas autorisé réussi et cas refusé explicite ; opération interrompue ou invalide sans corruption. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Implémenter logique contrôlée, aperçu, mocks, tests négatifs et gestion d’erreur/rollback selon le cas. | Autoriser toute action réelle, vérifier protections, résultat et réversibilité sur une cible de test ; refuser si non sûr. |
| ☐ P14-021 | Autoriser dossier par appareil. (tâche roadmap 14.03.02) | P14-020 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P14-022 | Transfert par blocs avec limite. (tâche roadmap 14.03.03) | P14-021 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Implémenter logique contrôlée, aperçu, mocks, tests négatifs et gestion d’erreur/rollback selon le cas. | Autoriser toute action réelle, vérifier protections, résultat et réversibilité sur une cible de test ; refuser si non sûr. |
| ☐ P14-023 | Vérification hash et écriture atomique. (tâche roadmap 14.03.04) | P14-022 | sécurité · P0 | services/ ou adapters/ — Cas autorisé réussi et cas refusé explicite ; opération interrompue ou invalide sans corruption. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Coder validations/contrôles et tests négatifs, préparer preuve sans données sensibles. | Relire les frontières, valider cas de refus et vérifier les opérations réelles autorisées. |
| ☐ P14-024 | Valider et clôturer le jalon V0.3 | P14-023 | QA / milestone · P0 | Critère du jalon : Un appareil non approuvé ne lit rien; transfert interrompu reprend sans corruption. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.7 Sprint 4 — V0.4 — Conflits

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P14-025 | Détecter éditions concurrentes par versions de base. (tâche roadmap 14.04.01) | P14-024 | data / backend · P0 | migrations/ ou services/ — Données de test valides traitées comme prévu ; entrée invalide rejetée ; redémarrage/réimport contrôlé si pertinent. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter modèle, service/migration ou import/export, fixtures et contrôles de validation. | Valider modèle et contraintes, vérifier persistance, exactitude et respect des données. |
| ☐ P14-026 | Conserver copies distinctes. (tâche roadmap 14.04.02) | P14-025 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P14-027 | Interface résolution. (tâche roadmap 14.04.03) | P14-026 | frontend · P0 | src/ ou apps/web/ — Parcours visible avec fixture ; montrer aussi état vide, erreur ou donnée indisponible selon le cas. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter écran/composant et état, fixtures, états vides/erreurs et tests UI. | Choisir ou valider UX originale, tester au clavier et sur taille d’écran cible. |
| ☐ P14-028 | Traiter suppression explicite avec tombstones. (tâche roadmap 14.04.04) | P14-027 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P14-029 | Valider et clôturer le jalon V0.4 | P14-028 | QA / milestone · P0 | Critère du jalon : Édition des deux PC ne détruit aucune version. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.8 Sprint 5 — V0.5 — Exploitation

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P14-030 | Ajouter planification, pause et limites débit. (tâche roadmap 14.05.01) | P14-029 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P14-031 | Gérer fichiers volumineux et quota. (tâche roadmap 14.05.02) | P14-030 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P14-032 | Export journal. (tâche roadmap 14.05.03) | P14-031 | data / backend · P0 | migrations/ ou services/ — Données de test valides traitées comme prévu ; entrée invalide rejetée ; redémarrage/réimport contrôlé si pertinent. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter modèle, service/migration ou import/export, fixtures et contrôles de validation. | Valider modèle et contraintes, vérifier persistance, exactitude et respect des données. |
| ☐ P14-033 | Sauvegarde et récupération. (tâche roadmap 14.05.04) | P14-032 | sécurité · P0 | services/ ou adapters/ — Cas autorisé réussi et cas refusé explicite ; opération interrompue ou invalide sans corruption. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Implémenter logique contrôlée, aperçu, mocks, tests négatifs et gestion d’erreur/rollback selon le cas. | Autoriser toute action réelle, vérifier protections, résultat et réversibilité sur une cible de test ; refuser si non sûr. |
| ☐ P14-034 | Valider et clôturer le jalon V0.5 | P14-033 | QA / milestone · P0 | Critère du jalon : Le service reprend après veille et déconnexion sans double fichier. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.9 Sprint 6 — V0.9 à V1.0 — Sécurité

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P14-035 | Tester révocation, MITM simulé, chemins malveillants. (tâche roadmap 14.06.01) | P14-034 | test / qualité · P0 | tests/ ou docs/ — Scénario reproductible : entrées, résultat attendu et observé ; cas positif et échec pertinent. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Implémenter logique contrôlée, aperçu, mocks, tests négatifs et gestion d’erreur/rollback selon le cas. | Autoriser toute action réelle, vérifier protections, résultat et réversibilité sur une cible de test ; refuser si non sûr. |
| ☐ P14-036 | Deux PC LAN avec dossier test. (tâche roadmap 14.06.02) | P14-035 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P14-037 | Documenter NAT et accès distant hors MVP. (tâche roadmap 14.06.03) | P14-036 | docs / recherche · P0 | docs/ — Note datée : décision, source, limites et solution de repli ; aucun résultat non vérifié annoncé. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Rechercher options et documentation, préparer comparaison, fixtures et note de décision. | Vérifier sources/conditions réelles, choisir l’option et confirmer les limites. |
| ☐ P14-038 | Installer service optionnel. (tâche roadmap 14.06.04) | P14-037 | release / build / conditionnel · P1 | docs/ ou CI/ — Résultat reproductible en environnement de test, avec instructions, état d’échec et limitations documentées. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Implémenter logique contrôlée, aperçu, mocks, tests négatifs et gestion d’erreur/rollback selon le cas. | Autoriser toute action réelle, vérifier protections, résultat et réversibilité sur une cible de test ; refuser si non sûr. |
| ☐ P14-039 | Valider et clôturer le jalon V0.9 à V1.0 | P14-038 | QA / milestone · P0 | Critère du jalon : Synchronisation bidirectionnelle chiffrée, restaurable, confinée aux dossiers autorisés. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.10 — Contrôle final et exploitation

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P14-040 | Rejouer le parcours final utilisateur | P14-039 | test E2E · P0 | Faire la démonstration cible : Appairer deux agents sur LAN, synchroniser puis conserver deux versions concurrentes. Enregistrer résultat observé et blocages. | **PARTAGÉ** | Automatiser le scénario E2E, préparer fixtures et rapport. | Jouer le parcours complet en environnement réel autorisé et vérifier la démonstration cible. |
| ☐ P14-041 | Vérifier droits, erreurs et confidentialité | P14-040 | sécurité · P0 | Exécuter les cas spécifiques de la section 6 ; tester les entrées invalides, refus de droit, secrets et limites. Documenter les anomalies ; pas de release stable avec un défaut bloquant. | **PARTAGÉ** | Écrire tests de droits, entrées invalides, confidentialité et limites, analyser logs. | Effectuer les vérifications sensibles du projet, arbitrer anomalies et refuser release en cas de blocage. |
| ☐ P14-042 | Construire et tester une installation propre | P14-041 | release · P0 | Générer le build de production et le tester sur environnement propre ; confirmer démarrage/arrêt, désinstallation, données persistantes et restauration le cas échéant. | **PARTAGÉ** | Générer le build et les scripts de packaging, tester dans environnement de développement. | Installer sur machine/VM propre, vérifier démarrage, désinstallation et restauration. |
| ☐ P14-043 | Écrire la documentation et préparer la release | P14-042 | docs / release · P0 | README : prérequis, commandes réellement testées, démarrage, démo, limites, licences ; CHANGELOG et fichier de version ; finaliser l’état de chaque issue. | **IA** | Rédiger README, changelog, instructions et notes de release à partir des résultats observés. | Relire les informations, vérifier installation et licences, approuver la publication. |
| ☐ P14-044 | Publier ou rester en bêta | P14-043 | release · P0 | Vérifier tous les critères V1.0 de la section 8. Tagger/publier V1.0 seulement si les résultats sont satisfaisants ; sinon conserver une release candidate et ouvrir les issues de correction. | **DEV** | Préparer la release candidate, artifacts, rapport et checklist de publication. | Décider stable ou bêta, vérifier blocages, autoriser tag/push/publication. |

### Après V1.0 — backlog facultatif

- [ ] P1 : recueillir les retours des premiers utilisateurs et ouvrir une issue distincte pour chaque problème reproductible.
- [ ] P2 : étudier une amélioration identifiée dans la section 9 et ne la planifier qu’après validation de sa faisabilité.

**Total backlog ordonné : 44 issues (dont 6 gates de version).**

### Modèle pour copier une issue dans GitHub ou GitLab

```markdown
Titre : [PXX-NNN] Verbe + fonctionnalité
Milestone : Sprint 0 / V0.x / V1.0
Labels : type, priorité
Dépend de : PXX-NNN

## Objectif
Décrire le résultat utilisateur attendu.

## À faire
- [ ] Créer une fixture ou reproduire le besoin.
- [ ] Implémenter le périmètre en respectant les contrats.
- [ ] Ajouter ou actualiser un test ciblé.

## Critères d’acceptation
Reprendre le critère du tableau et préciser l’entrée et la sortie réellement observées.

## Preuves
Joindre résultats de tests, capture ou rapport et indiquer les limitations.
```

---

## 11. Collaboration IA + développeur — répartition et règles

**IA** : Codex réalise principalement le code, les tests automatisables ou la documentation, dans le dépôt et l’environnement autorisés. Le développeur relit et accepte la preuve.
**DEV** : le développeur prend la décision ou réalise l’action/validation sur le poste cible, avec assistance IA si utile.
**PARTAGÉ** : l’IA prépare ou implémente ; le développeur autorise, vérifie les intégrations et valide le résultat. Ce n’est pas une double affectation simultanée dans les mêmes fichiers.

**Répartition proposée :** 19 IA, 10 développeur, 15 partagées (total 44).

**Point de contrôle humain propre à SyncForge :** Appairer deux appareils de test ; valider chiffrement, révocation, conflit concurrent, reprise et absence de perte de données.

### Workflow de collaboration

1. Lire les dépendances et affecter l’issue à son responsable principal. Fixer les contrats d’API, types et fichiers que chacun va modifier avant de travailler en parallèle.
2. L’IA travaille sur une branche/worktree dédiée, produit le diff et des tests avec données fictives. Le développeur effectue la revue, les essais propres au matériel/OS et les décisions d’architecture.
3. Si deux tâches semblent indépendantes, vérifier qu’elles partagent ni fichiers modifiés ni dépendance réelle. Modifier explicitement le graphe de dépendances avant de paralléliser ; par défaut le backlog reste séquentiel.
4. Au moment du merge, exécuter les tests communs, vérifier les diff et preuves, résoudre toute divergence. Le développeur valide le jalon, et autorise les actions vers un dépôt ou système externe.
5. Les tests non exécutés restent non exécutés ; les mocks ne prouvent pas le fonctionnement réel. L’IA ne marque pas une issue terminée sans preuve. Ne pas faire d’opérations privilégiées, de suppression, d’envoi de secrets, de publication ou d’appel payant sans autorisation explicite.

### Prompt de lancement pour Codex (à adapter à l’issue)

Lire ce cahier des charges et identifier la prochaine issue dont les dépendances sont validées. Vérifier la colonne de responsabilité. Si IA : réaliser uniquement le périmètre prévu, écrire les tests et livrer le diff avec les résultats réellement observés. Si DEV ou PARTAGÉ : préparer la contribution IA, puis expliquer précisément l’action ou le choix restant au développeur et attendre son accord pour les actions sensibles. Ne pas inventer de résultats, ne pas contourner les permissions, ne pas toucher aux issues suivantes avant validation.
