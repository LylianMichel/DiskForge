# DiskForge — Analyse et gestion du stockage

> Cahier des charges et roadmap autonome • Projet 07/31 • Version du plan : 3.0 (backlog et répartition IA / développeur) • 22 décembre 2026

## 1. Objectif et périmètre

Identifier ce qui occupe l’espace et déplacer les fichiers ou jeux de manière sûre sur plusieurs disques.

**Livrable V1.0 :** Inventaire, visualisation, doublons, déplacements validés, journal et exports.

**Effort indicatif :** 4–7 semaines (estimation de conception pour un étudiant développant régulièrement ; à revoir après prototype).

Ce document est un plan de développement, pas une application déjà réalisée. Les intégrations, dépendances, licences, tarifs et versions doivent être confirmés sur leurs documentations officielles avant implémentation.

## 2. Stack et architecture proposées

**Technologies :** Rust + Tauri + React/TS + SQLite.

**Flux :** Scanner asynchrone → index tailles → analyse doublons → plan de déplacement → journal de copies vérifiées → UI.

**Structure initiale du dépôt (à adapter au framework retenu)**

~~~text
diskforge/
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
| `Volume` | `id,root,free` |
| `Scan` | `id,path,status` |
| `Entry` | `path,size,mtime,kind` |
| `Duplicate` | `hash,size` |
| `MovePlan` | `src,dst,status` |
| `TransferJournal` | `action,hash` |

Règles : identifiants stables, migrations versionnées, validation aux frontières, champs inconnus conservés comme tels, dates stockées sans ambiguïté et sauvegardes testées lorsque des données persistent.

### Écrans à concevoir

- Vue disques.
- Arbre et graphique tailles.
- Gros fichiers.
- Doublons.
- Assistant transfert.
- Historique.

## 3. Préparation — avant V0.1

- [ ] Créer le dépôt Git, le README, une licence choisie selon le projet, un .gitignore et une branche de développement.
- [ ] Créer les issues de chaque version ci-dessous, distinguer tâches bloquantes et améliorations, et préparer un jeu de données fictif ou de test légalement utilisable.
- [ ] Installer les outils de la stack retenue, verrouiller les versions de dépendances, documenter le démarrage et établir les cibles OS.
- [ ] Confirmer dans les docs officielles les mécanismes externes nécessaires ; pour chaque intégration, noter URL, date, authentification, droits, quotas, formats, limites et solution de repli.
- [ ] Définir les interfaces des services, la stratégie de stockage, les permissions, les cas d’erreur et le choix d’une interface originale accessible.
- [ ] Configurer lint, formatage, tests unitaires et intégration dans la CI ; protéger les secrets et garder les données réelles hors des fixtures.

## 4. Roadmap exécutable

Traiter chaque version dans l’ordre ; ne créer le tag Git correspondant qu’une fois les critères validés. Si une intégration reste bloquée, documenter une solution de repli ou repousser la fonctionnalité, sans annoncer qu’elle fonctionne.

### V0.1 — Scan

- [ ] **07.01.01** — Lister volumes et espace libre.
- [ ] **07.01.02** — Scanner dossiers choisis avec annulation.
- [ ] **07.01.03** — Gérer accès refusé et liens.
- [ ] **07.01.04** — Calculer taille réelle et logique si possible.

**Critère de validation :** Total cohérent sur arborescence test et aucune boucle sur lien symbolique.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

### V0.2 — Visualisation

- [ ] **07.02.01** — Construire agrégats par dossier/type.
- [ ] **07.02.02** — Treemap et tableau triable.
- [ ] **07.02.03** — Recherche par extension/date.
- [ ] **07.02.04** — Stocker cache de scan et rafraîchir.

**Critère de validation :** Les fichiers volumineux remontent en premier, ancienneté du scan indiquée.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

### V0.3 — Doublons

- [ ] **07.03.01** — Regrouper d’abord par taille.
- [ ] **07.03.02** — Calculer hash en streaming pour candidats.
- [ ] **07.03.03** — Comparer et afficher chemins.
- [ ] **07.03.04** — Demander validation par groupe.

**Critère de validation :** Fichiers de même taille mais différents contenus non fusionnés.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

### V0.4 — Transfert

- [ ] **07.04.01** — Évaluer espace et collisions destination.
- [ ] **07.04.02** — Copier par blocs avec progression.
- [ ] **07.04.03** — Vérifier taille/hash.
- [ ] **07.04.04** — Conserver source jusqu’à validation et journaliser.

**Critère de validation :** Débrancher destination simulée conserve source; reprise ou annulation documentée.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

### V0.5 — Jeux

- [ ] **07.05.01** — Détecter bibliothèques via adaptateurs locaux.
- [ ] **07.05.02** — Proposer fonction de migration native des clients.
- [ ] **07.05.03** — Distinguer dossier déplaçable et application installée.
- [ ] **07.05.04** — Vérifier répertoire après transfert.

**Critère de validation :** Un plan ne déplace jamais arbitrairement un jeu géré par DRM/client.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

### V0.9 à V1.0 — Livraison

- [ ] **07.06.01** — Tester SSD/HDD/USB, permissions et chemins longs.
- [ ] **07.06.02** — Mesurer RAM/temps sur gros arbre.
- [ ] **07.06.03** — Ajouter export de rapport et restauration.
- [ ] **07.06.04** — Créer installateur.

**Critère de validation :** Rapport et déplacement vérifiés sans supprimer fichiers système.

**Livraison :** démonstration reproductible, tests du lot, documentation du résultat et des limites, commit puis tag uniquement si validé.

## 5. Sécurité, contraintes et cas limites

Lecture seule par défaut; exclure dossiers système et liens circulaires; ne jamais supprimer automatiquement doublons ou caches; utiliser fonctions officielles de déplacement des clients gaming quand disponibles.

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

- [ ] Liens cycliques.
- [ ] fichiers ouverts.
- [ ] accès refusé.
- [ ] disque plein.
- [ ] interruption brutale.
- [ ] doublons.
- [ ] chemins Unicode.
- [ ] vérification hash.

Pour chaque cas, consigner préconditions, action, résultat attendu, résultat observé, test automatisé éventuel et version testée. Les mocks ne valident pas à eux seuls une intégration externe réelle.

## 7. Mise en production / distribution

- [ ] Préparer un build de production et le tester sur environnement propre sans dépendances de développement.
- [ ] Vérifier les migrations, l’installation/désinstallation ou le déploiement, et les possibilités d’export ou de sauvegarde.
- [ ] Rédiger README : installation, lancement, utilisation, configuration, FAQ, limites et licences des dépendances.
- [ ] Publier changelog, version sémantique, captures de l’interface originale et démo ; documenter les plateformes réellement testées.
- [ ] Créer une release candidate, recueillir des retours, corriger les blocages, puis publier la V1.0. Si des blocages subsistent, rester en bêta.

## 8. Définition de terminé (V1.0)

- [ ] Inventaire, visualisation, doublons, déplacements validés, journal et exports.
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
- **Outils :** Git, éditeur de code (VS Code par exemple), Rust stable, Cargo, Node.js LTS et npm, prérequis Tauri pour l’OS cible, notamment Windows, SQLite via bibliothèque ou outil de développement. Dossiers et volumes de test contenant uniquement des données fictives. Ne pas installer les composants facultatifs avant qu’une issue ne les nécessite.
- **Mini-exercice d’apprentissage :** Créer trois fichiers de taille connue et calculer leur taille cumulée sans supprimer quoi que ce soit.
- **Démonstration cible (V1.0) :** Repérer un doublon puis copier un fichier avec vérification d’empreinte.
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
| ☐ P07-001 | Comprendre le but et préparer un exemple fictif | — | learning · P0 | docs/objectif.md : écrire le problème utilisateur, la V1.0, les exclusions et le scénario final de ce projet. | **DEV** | Proposer un exemple, expliquer le problème et suggérer des critères. | Choisir le besoin, le périmètre et les exclusions ; valider le scénario final. |
| ☐ P07-002 | Installer et vérifier les outils | P07-001 | setup · P0 | Installer uniquement les outils retenus depuis les sources officielles : Git, éditeur de code (VS Code par exemple), Rust stable, Cargo, Node.js LTS et npm, prérequis Tauri pour l’OS cible, notamment Windows, SQLite via bibliothèque ou outil de développement. Dossiers et volumes de test contenant uniquement des données fictives. Ouvrir un terminal, vérifier leurs versions, noter versions et OS dans docs/setup.md. Si un outil manque, le corriger avant la suite. | **DEV** | Expliquer les prérequis, rédiger la checklist et diagnostiquer les erreurs. | Installer les outils officiels, autoriser les opérations et vérifier versions/OS sur sa machine. |
| ☐ P07-003 | Créer le dossier, Git et le README | P07-002 | setup · P0 | Dépôt local initialisé ; git status fonctionne ; README et .gitignore présents, aucune clé ni donnée réelle dans Git. | **IA** | Créer le squelette Git, README, gitignore et les fichiers initiaux. | Confirmer le dossier, la visibilité et la licence ; vérifier le dépôt et les secrets. |
| ☐ P07-004 | Apprendre les bases du langage et du framework | P07-003 | learning · P0 | Réaliser le mini-exercice ci-dessus dans un dossier de test ; expliquer ses entrées, sorties et une erreur. Ne pas commencer les intégrations réelles. | **DEV** | Expliquer les concepts, proposer un exercice et donner des indices. | Faire le mini-exercice, comprendre et expliquer le code avant de poursuivre. |
| ☐ P07-005 | Initialiser et démarrer un squelette du projet | P07-004 | setup · P0 | Suivre la documentation officielle du framework choisi, figer les dépendances ; le squelette démarre et affiche le nom du projet ou un résultat CLI. Noter la commande réellement utilisée dans le README. | **IA** | Initialiser le squelette, configurer dépendances et lancer les vérifications disponibles. | Ouvrir l’application sur l’environnement cible, confirmer commandes et choix de stack. |
| ☐ P07-006 | Définir les modules, contrats et données | P07-005 | architecture · P0 | Créer les dossiers de la section 2 ; écrire les interfaces (entrées, sorties, erreurs), le modèle et une fixture. Aucun réseau ni privilège requis dans ce premier socle. | **PARTAGÉ** | Proposer contrats, modèles, fixtures et structure, implémenter les décisions validées. | Choisir l’architecture, relire contrats et décider du périmètre des services. |
| ☐ P07-007 | Créer le premier test et le cycle Git | P07-006 | test · P0 | Ajouter un test minimal du domaine et un test invalide ; lancer les tests, le formatage et le build documentés ; premier commit local propre. | **IA** | Écrire les premiers tests, configurer scripts et automatiser les checks locaux. | Relire les assertions, reproduire un test et autoriser le commit si pertinent. |
| ☐ P07-008 | Préparer intégrations et environnement de test | P07-007 | research / sécurité · P0 | Identifier les points externes du schéma, vérifier docs, permissions, licences, tarifs et outils disponibles ; inscrire les inconnues, créer mocks/fixtures ; prévoir VM ou sandbox si action système. | **PARTAGÉ** | Recenser les intégrations, documenter options, mocks et scénarios de refus. | Vérifier droits, licences, tarifs, accès et environnement réel ; donner les autorisations nécessaires. |
| ☐ P07-009 | Configurer le tableau de suivi et la CI | P07-008 | project / CI · P0 | Créer les milestones et issues selon les identifiants de ce document, labels et priorités ; pipeline de tests du squelette vert ou blocage expliqué. Aucun ticket distant n’est créé par ce document. | **PARTAGÉ** | Préparer issues, labels, milestones et pipeline local. | Valider le backlog, choisir dépôt et branche, autoriser la création distante et vérifier CI. |

**Gate Sprint 0 :** le mini-exercice, le squelette et le premier test fonctionnent localement, et les versions/commandes sont documentées. Rien n’est encore annoncé comme fonctionnalité V1.0.

### 10.4 Sprint 1 — V0.1 — Scan

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P07-010 | Lister volumes et espace libre. (tâche roadmap 07.01.01) | P07-009 | frontend · P0 | src/ ou apps/web/ — Parcours visible avec fixture ; montrer aussi état vide, erreur ou donnée indisponible selon le cas. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter écran/composant et état, fixtures, états vides/erreurs et tests UI. | Choisir ou valider UX originale, tester au clavier et sur taille d’écran cible. |
| ☐ P07-011 | Scanner dossiers choisis avec annulation. (tâche roadmap 07.01.02) | P07-010 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P07-012 | Gérer accès refusé et liens. (tâche roadmap 07.01.03) | P07-011 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P07-013 | Calculer taille réelle et logique si possible. (tâche roadmap 07.01.04) | P07-012 | backend / métier / conditionnel · P1 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P07-014 | Valider et clôturer le jalon V0.1 | P07-013 | QA / milestone · P0 | Critère du jalon : Total cohérent sur arborescence test et aucune boucle sur lien symbolique. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.5 Sprint 2 — V0.2 — Visualisation

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P07-015 | Construire agrégats par dossier/type. (tâche roadmap 07.02.01) | P07-014 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P07-016 | Treemap et tableau triable. (tâche roadmap 07.02.02) | P07-015 | frontend · P0 | src/ ou apps/web/ — Parcours visible avec fixture ; montrer aussi état vide, erreur ou donnée indisponible selon le cas. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter écran/composant et état, fixtures, états vides/erreurs et tests UI. | Choisir ou valider UX originale, tester au clavier et sur taille d’écran cible. |
| ☐ P07-017 | Recherche par extension/date. (tâche roadmap 07.02.03) | P07-016 | frontend · P0 | src/ ou apps/web/ — Parcours visible avec fixture ; montrer aussi état vide, erreur ou donnée indisponible selon le cas. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter écran/composant et état, fixtures, états vides/erreurs et tests UI. | Choisir ou valider UX originale, tester au clavier et sur taille d’écran cible. |
| ☐ P07-018 | Stocker cache de scan et rafraîchir. (tâche roadmap 07.02.04) | P07-017 | data / backend · P0 | migrations/ ou services/ — Données de test valides traitées comme prévu ; entrée invalide rejetée ; redémarrage/réimport contrôlé si pertinent. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter modèle, service/migration ou import/export, fixtures et contrôles de validation. | Valider modèle et contraintes, vérifier persistance, exactitude et respect des données. |
| ☐ P07-019 | Valider et clôturer le jalon V0.2 | P07-018 | QA / milestone · P0 | Critère du jalon : Les fichiers volumineux remontent en premier, ancienneté du scan indiquée. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.6 Sprint 3 — V0.3 — Doublons

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P07-020 | Regrouper d’abord par taille. (tâche roadmap 07.03.01) | P07-019 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P07-021 | Calculer hash en streaming pour candidats. (tâche roadmap 07.03.02) | P07-020 | sécurité · P0 | services/ ou adapters/ — Cas autorisé réussi et cas refusé explicite ; opération interrompue ou invalide sans corruption. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Coder validations/contrôles et tests négatifs, préparer preuve sans données sensibles. | Relire les frontières, valider cas de refus et vérifier les opérations réelles autorisées. |
| ☐ P07-022 | Comparer et afficher chemins. (tâche roadmap 07.03.03) | P07-021 | frontend · P0 | src/ ou apps/web/ — Parcours visible avec fixture ; montrer aussi état vide, erreur ou donnée indisponible selon le cas. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter écran/composant et état, fixtures, états vides/erreurs et tests UI. | Choisir ou valider UX originale, tester au clavier et sur taille d’écran cible. |
| ☐ P07-023 | Demander validation par groupe. (tâche roadmap 07.03.04) | P07-022 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P07-024 | Valider et clôturer le jalon V0.3 | P07-023 | QA / milestone · P0 | Critère du jalon : Fichiers de même taille mais différents contenus non fusionnés. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.7 Sprint 4 — V0.4 — Transfert

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P07-025 | Évaluer espace et collisions destination. (tâche roadmap 07.04.01) | P07-024 | docs / recherche · P0 | docs/ — Note datée : décision, source, limites et solution de repli ; aucun résultat non vérifié annoncé. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Rechercher options et documentation, préparer comparaison, fixtures et note de décision. | Vérifier sources/conditions réelles, choisir l’option et confirmer les limites. |
| ☐ P07-026 | Copier par blocs avec progression. (tâche roadmap 07.04.02) | P07-025 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter le comportement demandé, fixtures, tests unitaires et gestion des cas limites. | Relire le diff, vérifier résultat métier et lancer les tests sur la cible si nécessaire. |
| ☐ P07-027 | Vérifier taille/hash. (tâche roadmap 07.04.03) | P07-026 | sécurité · P0 | services/ ou adapters/ — Cas autorisé réussi et cas refusé explicite ; opération interrompue ou invalide sans corruption. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Coder validations/contrôles et tests négatifs, préparer preuve sans données sensibles. | Relire les frontières, valider cas de refus et vérifier les opérations réelles autorisées. |
| ☐ P07-028 | Conserver source jusqu’à validation et journaliser. (tâche roadmap 07.04.04) | P07-027 | intégration · P0 | adapters/ — Fixture valide et erreur simulée ; intégration réelle testée dans environnement autorisé avant annonce de fonctionnement. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Coder adaptateur et tests de contrat, gérer erreurs, timeouts et sources indisponibles. | Vérifier docs, droits, configuration et résultat d’intégration sur environnement autorisé. |
| ☐ P07-029 | Valider et clôturer le jalon V0.4 | P07-028 | QA / milestone · P0 | Critère du jalon : Débrancher destination simulée conserve source; reprise ou annulation documentée. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.8 Sprint 5 — V0.5 — Jeux

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P07-030 | Détecter bibliothèques via adaptateurs locaux. (tâche roadmap 07.05.01) | P07-029 | intégration · P0 | adapters/ — Fixture valide et erreur simulée ; intégration réelle testée dans environnement autorisé avant annonce de fonctionnement. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Coder adaptateur et tests de contrat, gérer erreurs, timeouts et sources indisponibles. | Vérifier docs, droits, configuration et résultat d’intégration sur environnement autorisé. |
| ☐ P07-031 | Proposer fonction de migration native des clients. (tâche roadmap 07.05.02) | P07-030 | data / backend · P0 | migrations/ ou services/ — Données de test valides traitées comme prévu ; entrée invalide rejetée ; redémarrage/réimport contrôlé si pertinent. Vérifier spécifiquement la tâche décrite à gauche. | **IA** | Implémenter modèle, service/migration ou import/export, fixtures et contrôles de validation. | Valider modèle et contraintes, vérifier persistance, exactitude et respect des données. |
| ☐ P07-032 | Distinguer dossier déplaçable et application installée. (tâche roadmap 07.05.03) | P07-031 | release / build · P0 | docs/ ou CI/ — Résultat reproductible en environnement de test, avec instructions, état d’échec et limitations documentées. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Préparer scripts/build et tester en environnement disponible ; documenter les limites. | Valider build/installation réelle et autoriser toute distribution. |
| ☐ P07-033 | Vérifier répertoire après transfert. (tâche roadmap 07.05.04) | P07-032 | backend / métier · P0 | domain/ ou services/ — Test ciblé de l’effet demandé et d’un cas limite ; aucune fonctionnalité hors périmètre. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Implémenter logique contrôlée, aperçu, mocks, tests négatifs et gestion d’erreur/rollback selon le cas. | Autoriser toute action réelle, vérifier protections, résultat et réversibilité sur une cible de test ; refuser si non sûr. |
| ☐ P07-034 | Valider et clôturer le jalon V0.5 | P07-033 | QA / milestone · P0 | Critère du jalon : Un plan ne déplace jamais arbitrairement un jeu géré par DRM/client. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.9 Sprint 6 — V0.9 à V1.0 — Livraison

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P07-035 | Tester SSD/HDD/USB, permissions et chemins longs. (tâche roadmap 07.06.01) | P07-034 | test / qualité · P0 | tests/ ou docs/ — Scénario reproductible : entrées, résultat attendu et observé ; cas positif et échec pertinent. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Implémenter logique contrôlée, aperçu, mocks, tests négatifs et gestion d’erreur/rollback selon le cas. | Autoriser toute action réelle, vérifier protections, résultat et réversibilité sur une cible de test ; refuser si non sûr. |
| ☐ P07-036 | Mesurer RAM/temps sur gros arbre. (tâche roadmap 07.06.02) | P07-035 | test / qualité · P0 | tests/ ou docs/ — Scénario reproductible : entrées, résultat attendu et observé ; cas positif et échec pertinent. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Préparer protocole, fixtures, collecte automatisée et rapport avec données observées. | Exécuter le scénario sur machine/environnement autorisé, contrôler mesures et conditions, approuver les résultats. |
| ☐ P07-037 | Ajouter export de rapport et restauration. (tâche roadmap 07.06.03) | P07-036 | sécurité · P0 | services/ ou adapters/ — Cas autorisé réussi et cas refusé explicite ; opération interrompue ou invalide sans corruption. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Implémenter logique contrôlée, aperçu, mocks, tests négatifs et gestion d’erreur/rollback selon le cas. | Autoriser toute action réelle, vérifier protections, résultat et réversibilité sur une cible de test ; refuser si non sûr. |
| ☐ P07-038 | Créer installateur. (tâche roadmap 07.06.04) | P07-037 | release / build · P0 | docs/ ou CI/ — Résultat reproductible en environnement de test, avec instructions, état d’échec et limitations documentées. Vérifier spécifiquement la tâche décrite à gauche. | **PARTAGÉ** | Préparer scripts/build et tester en environnement disponible ; documenter les limites. | Valider build/installation réelle et autoriser toute distribution. |
| ☐ P07-039 | Valider et clôturer le jalon V0.9 à V1.0 | P07-038 | QA / milestone · P0 | Critère du jalon : Rapport et déplacement vérifiés sans supprimer fichiers système. Rejouer les tests des tickets précédents. Consigner ce qui a réellement été testé, les limites et le tag Git si tous les critères sont satisfaits. | **DEV** | Rejouer les tests automatisés, rassembler résultats, signaler les anomalies et préparer le rapport. | Reproduire le critère du jalon sur la cible, décider Go/No-go et approuver la clôture/tag. |

### 10.10 — Contrôle final et exploitation

| Ordre / issue | Titre et travail à faire | Dépend de | Label / priorité | Livrable et critères d’acceptation | Responsable principal | Travail IA (Codex) | Travail / validation développeur |
|---|---|---|---|---|---|---|---|
| ☐ P07-040 | Rejouer le parcours final utilisateur | P07-039 | test E2E · P0 | Faire la démonstration cible : Repérer un doublon puis copier un fichier avec vérification d’empreinte. Enregistrer résultat observé et blocages. | **PARTAGÉ** | Automatiser le scénario E2E, préparer fixtures et rapport. | Jouer le parcours complet en environnement réel autorisé et vérifier la démonstration cible. |
| ☐ P07-041 | Vérifier droits, erreurs et confidentialité | P07-040 | sécurité · P0 | Exécuter les cas spécifiques de la section 6 ; tester les entrées invalides, refus de droit, secrets et limites. Documenter les anomalies ; pas de release stable avec un défaut bloquant. | **PARTAGÉ** | Écrire tests de droits, entrées invalides, confidentialité et limites, analyser logs. | Effectuer les vérifications sensibles du projet, arbitrer anomalies et refuser release en cas de blocage. |
| ☐ P07-042 | Construire et tester une installation propre | P07-041 | release · P0 | Générer le build de production et le tester sur environnement propre ; confirmer démarrage/arrêt, désinstallation, données persistantes et restauration le cas échéant. | **PARTAGÉ** | Générer le build et les scripts de packaging, tester dans environnement de développement. | Installer sur machine/VM propre, vérifier démarrage, désinstallation et restauration. |
| ☐ P07-043 | Écrire la documentation et préparer la release | P07-042 | docs / release · P0 | README : prérequis, commandes réellement testées, démarrage, démo, limites, licences ; CHANGELOG et fichier de version ; finaliser l’état de chaque issue. | **IA** | Rédiger README, changelog, instructions et notes de release à partir des résultats observés. | Relire les informations, vérifier installation et licences, approuver la publication. |
| ☐ P07-044 | Publier ou rester en bêta | P07-043 | release · P0 | Vérifier tous les critères V1.0 de la section 8. Tagger/publier V1.0 seulement si les résultats sont satisfaisants ; sinon conserver une release candidate et ouvrir les issues de correction. | **DEV** | Préparer la release candidate, artifacts, rapport et checklist de publication. | Décider stable ou bêta, vérifier blocages, autoriser tag/push/publication. |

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

**Répartition proposée :** 17 IA, 10 développeur, 17 partagées (total 44).

**Point de contrôle humain propre à DiskForge :** Tester sur dossiers factices puis disque de test ; confirmer copies, collisions, empreintes et conservation de la source.

### Workflow de collaboration

1. Lire les dépendances et affecter l’issue à son responsable principal. Fixer les contrats d’API, types et fichiers que chacun va modifier avant de travailler en parallèle.
2. L’IA travaille sur une branche/worktree dédiée, produit le diff et des tests avec données fictives. Le développeur effectue la revue, les essais propres au matériel/OS et les décisions d’architecture.
3. Si deux tâches semblent indépendantes, vérifier qu’elles partagent ni fichiers modifiés ni dépendance réelle. Modifier explicitement le graphe de dépendances avant de paralléliser ; par défaut le backlog reste séquentiel.
4. Au moment du merge, exécuter les tests communs, vérifier les diff et preuves, résoudre toute divergence. Le développeur valide le jalon, et autorise les actions vers un dépôt ou système externe.
5. Les tests non exécutés restent non exécutés ; les mocks ne prouvent pas le fonctionnement réel. L’IA ne marque pas une issue terminée sans preuve. Ne pas faire d’opérations privilégiées, de suppression, d’envoi de secrets, de publication ou d’appel payant sans autorisation explicite.

### Prompt de lancement pour Codex (à adapter à l’issue)

Lire ce cahier des charges et identifier la prochaine issue dont les dépendances sont validées. Vérifier la colonne de responsabilité. Si IA : réaliser uniquement le périmètre prévu, écrire les tests et livrer le diff avec les résultats réellement observés. Si DEV ou PARTAGÉ : préparer la contribution IA, puis expliquer précisément l’action ou le choix restant au développeur et attendre son accord pour les actions sensibles. Ne pas inventer de résultats, ne pas contourner les permissions, ne pas toucher aux issues suivantes avant validation.
