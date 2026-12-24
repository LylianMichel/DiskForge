# DFU-002 — Roadmaps originales gelées et traçabilité

**Relevé de correspondance : 24 décembre 2026.** Les trois sources du 22 décembre 2026 (plan v3.0, fichiers source révision 2) sont conservées **octet pour octet**, séparément de la roadmap active du dépôt. Les cases vierges des plans originaux ne sont pas un statut actuel. Le fichier `../07-diskforge.md` actif n'est **pas remplacé** : il diffère de la source gelée sur la case de création du dépôt, que l'on conserve.

## Sources et contrôle d'intégrité

| Source gelée | Octets | SHA-256 | Identifiants |
|---|---:|---|---|
| [07-diskforge.md](originaux/07-diskforge.md) | 42945 | `ac38d40e1b875c05fe782b98e0386630aeeddcea4416f8bdd7981fec6e3d1278` | `P07-001` à `-044` |
| [11-fileforge.md](originaux/11-fileforge.md) | 42530 | `fbcce6194e971bfa41cf3449ffc3795b7078d977a81ee03278cd9d57275630ce` | `P11-001` à `-044` |
| [14-syncforge.md](originaux/14-syncforge.md) | 43211 | `908140f29bbc7485642d9ccbbff2770b115c1943549ff259e71dadd3eeaade12` | `P14-001` à `-044` |

Contrôle de correspondance : **132/132 identifiants** (44 DiskForge, 44 FileForge, 44 SyncForge), **132 numéros d'issues distincts**, aucun titre différent, aucun doublon, aucune issue à supprimer ou renuméroter. Le numéro GitHub n'est pas l'identifiant métier : P11 et P14 sont intercalés avec les tickets DFU dans l'ordre des sprints. Les sprints de la table sont ceux des issues GitHub, non ceux de la roadmap individuelle (P07-040 à P07-044, jalon « Contrôle final et exploitation », correspondent à S7 / milestone 8). Les 35 tickets DFU d'intégration et les tickets transversaux ultérieurs (p. ex. P07-CI-01) ne font pas partie des 132 sources ; leurs identifiants et dépendances restent intacts.

Le relevé s'appuie sur la lecture de chaque issue d'origine et des lignes de backlog des trois MD. Les sources ont été examinées avant copie en dépôt public : aucun nom utilisateur, email, chemin personnel, lien privé ou indice de secret réel détecté dans ces plans génériques (ce contrôle n'est pas un audit de sécurité du dépôt). Aucun identifiant/lien privé de stockage des fichiers source n'est publié. La copie gelée ne prouve pas l'implémentation des 132 tickets : elle prouve uniquement leur provenance et leur correspondance.

## Vérification reproductible hors ligne

`python3 docs/roadmaps/verify_mapping.py`

Le script vérifie les empreintes des trois copies, les 132 lignes source, l'identité des titres, la continuité 001–044, l'unicité des identifiants et des numéros GitHub. Les liens publics ont été lus lors du relevé ; le script hors ligne ne vérifie pas l'état futur des issues. La table lisible et le fichier [`mapping-original-tickets.json`](mapping-original-tickets.json) se rapportent au même ensemble. Ne jamais modifier les originaux pour mettre à jour un état; créer un addendum ou un relevé de suivi séparé.

## Mapping des 132 tickets

| ID métier (source, ligne) | Issue GitHub | Sprint / milestone | Titre original exact |
|---|---|---|---|
| `P07-001` ([source](originaux/07-diskforge.md), l.256) | [#1](https://github.com/LylianMichel/DiskForge/issues/1) | S0 / 1 | Comprendre le but et préparer un exemple fictif |
| `P07-002` ([source](originaux/07-diskforge.md), l.257) | [#2](https://github.com/LylianMichel/DiskForge/issues/2) | S0 / 1 | Installer et vérifier les outils |
| `P07-003` ([source](originaux/07-diskforge.md), l.258) | [#3](https://github.com/LylianMichel/DiskForge/issues/3) | S0 / 1 | Créer le dossier, Git et le README |
| `P07-004` ([source](originaux/07-diskforge.md), l.259) | [#4](https://github.com/LylianMichel/DiskForge/issues/4) | S0 / 1 | Apprendre les bases du langage et du framework |
| `P07-005` ([source](originaux/07-diskforge.md), l.260) | [#5](https://github.com/LylianMichel/DiskForge/issues/5) | S0 / 1 | Initialiser et démarrer un squelette du projet |
| `P07-006` ([source](originaux/07-diskforge.md), l.261) | [#6](https://github.com/LylianMichel/DiskForge/issues/6) | S0 / 1 | Définir les modules, contrats et données |
| `P07-007` ([source](originaux/07-diskforge.md), l.262) | [#7](https://github.com/LylianMichel/DiskForge/issues/7) | S0 / 1 | Créer le premier test et le cycle Git |
| `P07-008` ([source](originaux/07-diskforge.md), l.263) | [#8](https://github.com/LylianMichel/DiskForge/issues/8) | S0 / 1 | Préparer intégrations et environnement de test |
| `P07-009` ([source](originaux/07-diskforge.md), l.264) | [#9](https://github.com/LylianMichel/DiskForge/issues/9) | S0 / 1 | Configurer le tableau de suivi et la CI |
| `P07-010` ([source](originaux/07-diskforge.md), l.272) | [#10](https://github.com/LylianMichel/DiskForge/issues/10) | S1 / 2 | Lister volumes et espace libre. (tâche roadmap 07.01.01) |
| `P07-011` ([source](originaux/07-diskforge.md), l.273) | [#11](https://github.com/LylianMichel/DiskForge/issues/11) | S1 / 2 | Scanner dossiers choisis avec annulation. (tâche roadmap 07.01.02) |
| `P07-012` ([source](originaux/07-diskforge.md), l.274) | [#12](https://github.com/LylianMichel/DiskForge/issues/12) | S1 / 2 | Gérer accès refusé et liens. (tâche roadmap 07.01.03) |
| `P07-013` ([source](originaux/07-diskforge.md), l.275) | [#13](https://github.com/LylianMichel/DiskForge/issues/13) | S1 / 2 | Calculer taille réelle et logique si possible. (tâche roadmap 07.01.04) |
| `P07-014` ([source](originaux/07-diskforge.md), l.276) | [#14](https://github.com/LylianMichel/DiskForge/issues/14) | S1 / 2 | Valider et clôturer le jalon V0.1 |
| `P07-015` ([source](originaux/07-diskforge.md), l.282) | [#15](https://github.com/LylianMichel/DiskForge/issues/15) | S2 / 3 | Construire agrégats par dossier/type. (tâche roadmap 07.02.01) |
| `P07-016` ([source](originaux/07-diskforge.md), l.283) | [#16](https://github.com/LylianMichel/DiskForge/issues/16) | S2 / 3 | Treemap et tableau triable. (tâche roadmap 07.02.02) |
| `P07-017` ([source](originaux/07-diskforge.md), l.284) | [#17](https://github.com/LylianMichel/DiskForge/issues/17) | S2 / 3 | Recherche par extension/date. (tâche roadmap 07.02.03) |
| `P07-018` ([source](originaux/07-diskforge.md), l.285) | [#18](https://github.com/LylianMichel/DiskForge/issues/18) | S2 / 3 | Stocker cache de scan et rafraîchir. (tâche roadmap 07.02.04) |
| `P07-019` ([source](originaux/07-diskforge.md), l.286) | [#19](https://github.com/LylianMichel/DiskForge/issues/19) | S2 / 3 | Valider et clôturer le jalon V0.2 |
| `P07-020` ([source](originaux/07-diskforge.md), l.292) | [#20](https://github.com/LylianMichel/DiskForge/issues/20) | S3 / 4 | Regrouper d’abord par taille. (tâche roadmap 07.03.01) |
| `P07-021` ([source](originaux/07-diskforge.md), l.293) | [#21](https://github.com/LylianMichel/DiskForge/issues/21) | S3 / 4 | Calculer hash en streaming pour candidats. (tâche roadmap 07.03.02) |
| `P07-022` ([source](originaux/07-diskforge.md), l.294) | [#22](https://github.com/LylianMichel/DiskForge/issues/22) | S3 / 4 | Comparer et afficher chemins. (tâche roadmap 07.03.03) |
| `P07-023` ([source](originaux/07-diskforge.md), l.295) | [#23](https://github.com/LylianMichel/DiskForge/issues/23) | S3 / 4 | Demander validation par groupe. (tâche roadmap 07.03.04) |
| `P07-024` ([source](originaux/07-diskforge.md), l.296) | [#24](https://github.com/LylianMichel/DiskForge/issues/24) | S3 / 4 | Valider et clôturer le jalon V0.3 |
| `P07-025` ([source](originaux/07-diskforge.md), l.302) | [#25](https://github.com/LylianMichel/DiskForge/issues/25) | S4 / 5 | Évaluer espace et collisions destination. (tâche roadmap 07.04.01) |
| `P07-026` ([source](originaux/07-diskforge.md), l.303) | [#26](https://github.com/LylianMichel/DiskForge/issues/26) | S4 / 5 | Copier par blocs avec progression. (tâche roadmap 07.04.02) |
| `P07-027` ([source](originaux/07-diskforge.md), l.304) | [#27](https://github.com/LylianMichel/DiskForge/issues/27) | S4 / 5 | Vérifier taille/hash. (tâche roadmap 07.04.03) |
| `P07-028` ([source](originaux/07-diskforge.md), l.305) | [#28](https://github.com/LylianMichel/DiskForge/issues/28) | S4 / 5 | Conserver source jusqu’à validation et journaliser. (tâche roadmap 07.04.04) |
| `P07-029` ([source](originaux/07-diskforge.md), l.306) | [#29](https://github.com/LylianMichel/DiskForge/issues/29) | S4 / 5 | Valider et clôturer le jalon V0.4 |
| `P07-030` ([source](originaux/07-diskforge.md), l.312) | [#30](https://github.com/LylianMichel/DiskForge/issues/30) | S5 / 6 | Détecter bibliothèques via adaptateurs locaux. (tâche roadmap 07.05.01) |
| `P07-031` ([source](originaux/07-diskforge.md), l.313) | [#31](https://github.com/LylianMichel/DiskForge/issues/31) | S5 / 6 | Proposer fonction de migration native des clients. (tâche roadmap 07.05.02) |
| `P07-032` ([source](originaux/07-diskforge.md), l.314) | [#32](https://github.com/LylianMichel/DiskForge/issues/32) | S5 / 6 | Distinguer dossier déplaçable et application installée. (tâche roadmap 07.05.03) |
| `P07-033` ([source](originaux/07-diskforge.md), l.315) | [#33](https://github.com/LylianMichel/DiskForge/issues/33) | S5 / 6 | Vérifier répertoire après transfert. (tâche roadmap 07.05.04) |
| `P07-034` ([source](originaux/07-diskforge.md), l.316) | [#34](https://github.com/LylianMichel/DiskForge/issues/34) | S5 / 6 | Valider et clôturer le jalon V0.5 |
| `P07-035` ([source](originaux/07-diskforge.md), l.322) | [#35](https://github.com/LylianMichel/DiskForge/issues/35) | S6 / 7 | Tester SSD/HDD/USB, permissions et chemins longs. (tâche roadmap 07.06.01) |
| `P07-036` ([source](originaux/07-diskforge.md), l.323) | [#36](https://github.com/LylianMichel/DiskForge/issues/36) | S6 / 7 | Mesurer RAM/temps sur gros arbre. (tâche roadmap 07.06.02) |
| `P07-037` ([source](originaux/07-diskforge.md), l.324) | [#37](https://github.com/LylianMichel/DiskForge/issues/37) | S6 / 7 | Ajouter export de rapport et restauration. (tâche roadmap 07.06.03) |
| `P07-038` ([source](originaux/07-diskforge.md), l.325) | [#38](https://github.com/LylianMichel/DiskForge/issues/38) | S6 / 7 | Créer installateur. (tâche roadmap 07.06.04) |
| `P07-039` ([source](originaux/07-diskforge.md), l.326) | [#39](https://github.com/LylianMichel/DiskForge/issues/39) | S6 / 7 | Valider et clôturer le jalon V0.9 à V1.0 |
| `P07-040` ([source](originaux/07-diskforge.md), l.332) | [#40](https://github.com/LylianMichel/DiskForge/issues/40) | S7 / 8 | Rejouer le parcours final utilisateur |
| `P07-041` ([source](originaux/07-diskforge.md), l.333) | [#41](https://github.com/LylianMichel/DiskForge/issues/41) | S7 / 8 | Vérifier droits, erreurs et confidentialité |
| `P07-042` ([source](originaux/07-diskforge.md), l.334) | [#42](https://github.com/LylianMichel/DiskForge/issues/42) | S7 / 8 | Construire et tester une installation propre |
| `P07-043` ([source](originaux/07-diskforge.md), l.335) | [#43](https://github.com/LylianMichel/DiskForge/issues/43) | S7 / 8 | Écrire la documentation et préparer la release |
| `P07-044` ([source](originaux/07-diskforge.md), l.336) | [#44](https://github.com/LylianMichel/DiskForge/issues/44) | S7 / 8 | Publier ou rester en bêta |
| `P11-001` ([source](originaux/11-fileforge.md), l.255) | [#87](https://github.com/LylianMichel/DiskForge/issues/87) | S9 / 10 | Comprendre le but et préparer un exemple fictif |
| `P11-002` ([source](originaux/11-fileforge.md), l.256) | [#88](https://github.com/LylianMichel/DiskForge/issues/88) | S9 / 10 | Installer et vérifier les outils |
| `P11-003` ([source](originaux/11-fileforge.md), l.257) | [#89](https://github.com/LylianMichel/DiskForge/issues/89) | S9 / 10 | Créer le dossier, Git et le README |
| `P11-004` ([source](originaux/11-fileforge.md), l.258) | [#90](https://github.com/LylianMichel/DiskForge/issues/90) | S9 / 10 | Apprendre les bases du langage et du framework |
| `P11-005` ([source](originaux/11-fileforge.md), l.259) | [#91](https://github.com/LylianMichel/DiskForge/issues/91) | S9 / 10 | Initialiser et démarrer un squelette du projet |
| `P11-006` ([source](originaux/11-fileforge.md), l.260) | [#92](https://github.com/LylianMichel/DiskForge/issues/92) | S9 / 10 | Définir les modules, contrats et données |
| `P11-007` ([source](originaux/11-fileforge.md), l.261) | [#93](https://github.com/LylianMichel/DiskForge/issues/93) | S9 / 10 | Créer le premier test et le cycle Git |
| `P11-008` ([source](originaux/11-fileforge.md), l.262) | [#94](https://github.com/LylianMichel/DiskForge/issues/94) | S9 / 10 | Préparer intégrations et environnement de test |
| `P11-009` ([source](originaux/11-fileforge.md), l.263) | [#95](https://github.com/LylianMichel/DiskForge/issues/95) | S9 / 10 | Configurer le tableau de suivi et la CI |
| `P11-010` ([source](originaux/11-fileforge.md), l.271) | [#97](https://github.com/LylianMichel/DiskForge/issues/97) | S10 / 11 | Lister dossiers par pagination/virtualisation. (tâche roadmap 11.01.01) |
| `P11-011` ([source](originaux/11-fileforge.md), l.272) | [#98](https://github.com/LylianMichel/DiskForge/issues/98) | S10 / 11 | Gérer racines et accès. (tâche roadmap 11.01.02) |
| `P11-012` ([source](originaux/11-fileforge.md), l.273) | [#99](https://github.com/LylianMichel/DiskForge/issues/99) | S10 / 11 | Afficher métadonnées et fil d’Ariane. (tâche roadmap 11.01.03) |
| `P11-013` ([source](originaux/11-fileforge.md), l.274) | [#100](https://github.com/LylianMichel/DiskForge/issues/100) | S10 / 11 | Ouvrir fichiers via association OS. (tâche roadmap 11.01.04) |
| `P11-014` ([source](originaux/11-fileforge.md), l.275) | [#101](https://github.com/LylianMichel/DiskForge/issues/101) | S10 / 11 | Valider et clôturer le jalon V0.1 |
| `P11-015` ([source](originaux/11-fileforge.md), l.281) | [#102](https://github.com/LylianMichel/DiskForge/issues/102) | S10 / 11 | Créer onglets, précédent/suivant et favoris. (tâche roadmap 11.02.01) |
| `P11-016` ([source](originaux/11-fileforge.md), l.282) | [#103](https://github.com/LylianMichel/DiskForge/issues/103) | S10 / 11 | Vue liste/grille. (tâche roadmap 11.02.02) |
| `P11-017` ([source](originaux/11-fileforge.md), l.283) | [#104](https://github.com/LylianMichel/DiskForge/issues/104) | S10 / 11 | Persister session. (tâche roadmap 11.02.03) |
| `P11-018` ([source](originaux/11-fileforge.md), l.284) | [#105](https://github.com/LylianMichel/DiskForge/issues/105) | S10 / 11 | Ajouter double panneau. (tâche roadmap 11.02.04) |
| `P11-019` ([source](originaux/11-fileforge.md), l.285) | [#106](https://github.com/LylianMichel/DiskForge/issues/106) | S10 / 11 | Valider et clôturer le jalon V0.2 |
| `P11-020` ([source](originaux/11-fileforge.md), l.291) | [#108](https://github.com/LylianMichel/DiskForge/issues/108) | S11 / 12 | Créer dossier/renommer/copier/déplacer. (tâche roadmap 11.03.01) |
| `P11-021` ([source](originaux/11-fileforge.md), l.292) | [#109](https://github.com/LylianMichel/DiskForge/issues/109) | S11 / 12 | Confirmer écrasements. (tâche roadmap 11.03.02) |
| `P11-022` ([source](originaux/11-fileforge.md), l.293) | [#110](https://github.com/LylianMichel/DiskForge/issues/110) | S11 / 12 | Utiliser file de tâches avec progression et annulation. (tâche roadmap 11.03.03) |
| `P11-023` ([source](originaux/11-fileforge.md), l.294) | [#111](https://github.com/LylianMichel/DiskForge/issues/111) | S11 / 12 | Vérifier copies inter-volumes. (tâche roadmap 11.03.04) |
| `P11-024` ([source](originaux/11-fileforge.md), l.295) | [#112](https://github.com/LylianMichel/DiskForge/issues/112) | S11 / 12 | Valider et clôturer le jalon V0.3 |
| `P11-025` ([source](originaux/11-fileforge.md), l.301) | [#114](https://github.com/LylianMichel/DiskForge/issues/114) | S12 / 13 | Recherche locale récursive annulable. (tâche roadmap 11.04.01) |
| `P11-026` ([source](originaux/11-fileforge.md), l.302) | [#115](https://github.com/LylianMichel/DiskForge/issues/115) | S12 / 13 | Index optionnel par dossiers. (tâche roadmap 11.04.02) |
| `P11-027` ([source](originaux/11-fileforge.md), l.303) | [#116](https://github.com/LylianMichel/DiskForge/issues/116) | S12 / 13 | Exclusions et suppression index. (tâche roadmap 11.04.03) |
| `P11-028` ([source](originaux/11-fileforge.md), l.304) | [#117](https://github.com/LylianMichel/DiskForge/issues/117) | S12 / 13 | Interface résultats filtrée. (tâche roadmap 11.04.04) |
| `P11-029` ([source](originaux/11-fileforge.md), l.305) | [#118](https://github.com/LylianMichel/DiskForge/issues/118) | S12 / 13 | Valider et clôturer le jalon V0.4 |
| `P11-030` ([source](originaux/11-fileforge.md), l.311) | [#120](https://github.com/LylianMichel/DiskForge/issues/120) | S13 / 14 | Ajouter menus contextuels propres à application. (tâche roadmap 11.05.01) |
| `P11-031` ([source](originaux/11-fileforge.md), l.312) | [#121](https://github.com/LylianMichel/DiskForge/issues/121) | S13 / 14 | Aperçus types sûrs sans exécuter fichiers. (tâche roadmap 11.05.02) |
| `P11-032` ([source](originaux/11-fileforge.md), l.313) | [#122](https://github.com/LylianMichel/DiskForge/issues/122) | S13 / 14 | Corbeille native si supportée. (tâche roadmap 11.05.03) |
| `P11-033` ([source](originaux/11-fileforge.md), l.314) | [#123](https://github.com/LylianMichel/DiskForge/issues/123) | S13 / 14 | Journaux et reprises. (tâche roadmap 11.05.04) |
| `P11-034` ([source](originaux/11-fileforge.md), l.315) | [#124](https://github.com/LylianMichel/DiskForge/issues/124) | S13 / 14 | Valider et clôturer le jalon V0.5 |
| `P11-035` ([source](originaux/11-fileforge.md), l.321) | [#125](https://github.com/LylianMichel/DiskForge/issues/125) | S14 / 15 | Tester SMB/disques amovibles, grands dossiers et chemins longs. (tâche roadmap 11.06.01) |
| `P11-036` ([source](originaux/11-fileforge.md), l.322) | [#126](https://github.com/LylianMichel/DiskForge/issues/126) | S14 / 15 | Accessibilité. (tâche roadmap 11.06.02) |
| `P11-037` ([source](originaux/11-fileforge.md), l.323) | [#127](https://github.com/LylianMichel/DiskForge/issues/127) | S14 / 15 | Mesurer temps de liste. (tâche roadmap 11.06.03) |
| `P11-038` ([source](originaux/11-fileforge.md), l.324) | [#128](https://github.com/LylianMichel/DiskForge/issues/128) | S14 / 15 | Package installable sans détourner associations Windows. (tâche roadmap 11.06.04) |
| `P11-039` ([source](originaux/11-fileforge.md), l.325) | [#129](https://github.com/LylianMichel/DiskForge/issues/129) | S14 / 15 | Valider et clôturer le jalon V0.9 à V1.0 |
| `P11-040` ([source](originaux/11-fileforge.md), l.331) | [#130](https://github.com/LylianMichel/DiskForge/issues/130) | S14 / 15 | Rejouer le parcours final utilisateur |
| `P11-041` ([source](originaux/11-fileforge.md), l.332) | [#131](https://github.com/LylianMichel/DiskForge/issues/131) | S14 / 15 | Vérifier droits, erreurs et confidentialité |
| `P11-042` ([source](originaux/11-fileforge.md), l.333) | [#132](https://github.com/LylianMichel/DiskForge/issues/132) | S14 / 15 | Construire et tester une installation propre |
| `P11-043` ([source](originaux/11-fileforge.md), l.334) | [#133](https://github.com/LylianMichel/DiskForge/issues/133) | S14 / 15 | Écrire la documentation et préparer la release |
| `P11-044` ([source](originaux/11-fileforge.md), l.335) | [#134](https://github.com/LylianMichel/DiskForge/issues/134) | S14 / 15 | Publier ou rester en bêta |
| `P14-001` ([source](originaux/14-syncforge.md), l.256) | [#136](https://github.com/LylianMichel/DiskForge/issues/136) | S15 / 16 | Comprendre le but et préparer un exemple fictif |
| `P14-002` ([source](originaux/14-syncforge.md), l.257) | [#137](https://github.com/LylianMichel/DiskForge/issues/137) | S15 / 16 | Installer et vérifier les outils |
| `P14-003` ([source](originaux/14-syncforge.md), l.258) | [#138](https://github.com/LylianMichel/DiskForge/issues/138) | S15 / 16 | Créer le dossier, Git et le README |
| `P14-004` ([source](originaux/14-syncforge.md), l.259) | [#139](https://github.com/LylianMichel/DiskForge/issues/139) | S15 / 16 | Apprendre les bases du langage et du framework |
| `P14-005` ([source](originaux/14-syncforge.md), l.260) | [#140](https://github.com/LylianMichel/DiskForge/issues/140) | S15 / 16 | Initialiser et démarrer un squelette du projet |
| `P14-006` ([source](originaux/14-syncforge.md), l.261) | [#141](https://github.com/LylianMichel/DiskForge/issues/141) | S15 / 16 | Définir les modules, contrats et données |
| `P14-007` ([source](originaux/14-syncforge.md), l.262) | [#142](https://github.com/LylianMichel/DiskForge/issues/142) | S15 / 16 | Créer le premier test et le cycle Git |
| `P14-008` ([source](originaux/14-syncforge.md), l.263) | [#143](https://github.com/LylianMichel/DiskForge/issues/143) | S15 / 16 | Préparer intégrations et environnement de test |
| `P14-009` ([source](originaux/14-syncforge.md), l.264) | [#144](https://github.com/LylianMichel/DiskForge/issues/144) | S15 / 16 | Configurer le tableau de suivi et la CI |
| `P14-010` ([source](originaux/14-syncforge.md), l.272) | [#146](https://github.com/LylianMichel/DiskForge/issues/146) | S16 / 17 | Scanner dossier choisi et hash en streaming. (tâche roadmap 14.01.01) |
| `P14-011` ([source](originaux/14-syncforge.md), l.273) | [#147](https://github.com/LylianMichel/DiskForge/issues/147) | S16 / 17 | Stocker versions et métadonnées. (tâche roadmap 14.01.02) |
| `P14-012` ([source](originaux/14-syncforge.md), l.274) | [#148](https://github.com/LylianMichel/DiskForge/issues/148) | S16 / 17 | Watcher avec rescan de réconciliation. (tâche roadmap 14.01.03) |
| `P14-013` ([source](originaux/14-syncforge.md), l.275) | [#149](https://github.com/LylianMichel/DiskForge/issues/149) | S16 / 17 | Détecter liens sortants. (tâche roadmap 14.01.04) |
| `P14-014` ([source](originaux/14-syncforge.md), l.276) | [#150](https://github.com/LylianMichel/DiskForge/issues/150) | S16 / 17 | Valider et clôturer le jalon V0.1 |
| `P14-015` ([source](originaux/14-syncforge.md), l.282) | [#152](https://github.com/LylianMichel/DiskForge/issues/152) | S17 / 18 | Définir manifeste versionné et messages typés. (tâche roadmap 14.02.01) |
| `P14-016` ([source](originaux/14-syncforge.md), l.283) | [#153](https://github.com/LylianMichel/DiskForge/issues/153) | S17 / 18 | Simuler échange de deux index. (tâche roadmap 14.02.02) |
| `P14-017` ([source](originaux/14-syncforge.md), l.284) | [#154](https://github.com/LylianMichel/DiskForge/issues/154) | S17 / 18 | Calculer changements et blocs manquants. (tâche roadmap 14.02.03) |
| `P14-018` ([source](originaux/14-syncforge.md), l.285) | [#155](https://github.com/LylianMichel/DiskForge/issues/155) | S17 / 18 | Rejeter traversées de chemin. (tâche roadmap 14.02.04) |
| `P14-019` ([source](originaux/14-syncforge.md), l.286) | [#156](https://github.com/LylianMichel/DiskForge/issues/156) | S17 / 18 | Valider et clôturer le jalon V0.2 |
| `P14-020` ([source](originaux/14-syncforge.md), l.292) | [#158](https://github.com/LylianMichel/DiskForge/issues/158) | S18 / 19 | Mettre canal TLS et appairage via code/empreinte. (tâche roadmap 14.03.01) |
| `P14-021` ([source](originaux/14-syncforge.md), l.293) | [#159](https://github.com/LylianMichel/DiskForge/issues/159) | S18 / 19 | Autoriser dossier par appareil. (tâche roadmap 14.03.02) |
| `P14-022` ([source](originaux/14-syncforge.md), l.294) | [#160](https://github.com/LylianMichel/DiskForge/issues/160) | S18 / 19 | Transfert par blocs avec limite. (tâche roadmap 14.03.03) |
| `P14-023` ([source](originaux/14-syncforge.md), l.295) | [#161](https://github.com/LylianMichel/DiskForge/issues/161) | S18 / 19 | Vérification hash et écriture atomique. (tâche roadmap 14.03.04) |
| `P14-024` ([source](originaux/14-syncforge.md), l.296) | [#162](https://github.com/LylianMichel/DiskForge/issues/162) | S18 / 19 | Valider et clôturer le jalon V0.3 |
| `P14-025` ([source](originaux/14-syncforge.md), l.302) | [#164](https://github.com/LylianMichel/DiskForge/issues/164) | S19 / 20 | Détecter éditions concurrentes par versions de base. (tâche roadmap 14.04.01) |
| `P14-026` ([source](originaux/14-syncforge.md), l.303) | [#165](https://github.com/LylianMichel/DiskForge/issues/165) | S19 / 20 | Conserver copies distinctes. (tâche roadmap 14.04.02) |
| `P14-027` ([source](originaux/14-syncforge.md), l.304) | [#166](https://github.com/LylianMichel/DiskForge/issues/166) | S19 / 20 | Interface résolution. (tâche roadmap 14.04.03) |
| `P14-028` ([source](originaux/14-syncforge.md), l.305) | [#167](https://github.com/LylianMichel/DiskForge/issues/167) | S19 / 20 | Traiter suppression explicite avec tombstones. (tâche roadmap 14.04.04) |
| `P14-029` ([source](originaux/14-syncforge.md), l.306) | [#168](https://github.com/LylianMichel/DiskForge/issues/168) | S19 / 20 | Valider et clôturer le jalon V0.4 |
| `P14-030` ([source](originaux/14-syncforge.md), l.312) | [#170](https://github.com/LylianMichel/DiskForge/issues/170) | S20 / 21 | Ajouter planification, pause et limites débit. (tâche roadmap 14.05.01) |
| `P14-031` ([source](originaux/14-syncforge.md), l.313) | [#171](https://github.com/LylianMichel/DiskForge/issues/171) | S20 / 21 | Gérer fichiers volumineux et quota. (tâche roadmap 14.05.02) |
| `P14-032` ([source](originaux/14-syncforge.md), l.314) | [#172](https://github.com/LylianMichel/DiskForge/issues/172) | S20 / 21 | Export journal. (tâche roadmap 14.05.03) |
| `P14-033` ([source](originaux/14-syncforge.md), l.315) | [#173](https://github.com/LylianMichel/DiskForge/issues/173) | S20 / 21 | Sauvegarde et récupération. (tâche roadmap 14.05.04) |
| `P14-034` ([source](originaux/14-syncforge.md), l.316) | [#174](https://github.com/LylianMichel/DiskForge/issues/174) | S20 / 21 | Valider et clôturer le jalon V0.5 |
| `P14-035` ([source](originaux/14-syncforge.md), l.322) | [#176](https://github.com/LylianMichel/DiskForge/issues/176) | S21 / 22 | Tester révocation, MITM simulé, chemins malveillants. (tâche roadmap 14.06.01) |
| `P14-036` ([source](originaux/14-syncforge.md), l.323) | [#177](https://github.com/LylianMichel/DiskForge/issues/177) | S21 / 22 | Deux PC LAN avec dossier test. (tâche roadmap 14.06.02) |
| `P14-037` ([source](originaux/14-syncforge.md), l.324) | [#178](https://github.com/LylianMichel/DiskForge/issues/178) | S21 / 22 | Documenter NAT et accès distant hors MVP. (tâche roadmap 14.06.03) |
| `P14-038` ([source](originaux/14-syncforge.md), l.325) | [#179](https://github.com/LylianMichel/DiskForge/issues/179) | S21 / 22 | Installer service optionnel. (tâche roadmap 14.06.04) |
| `P14-039` ([source](originaux/14-syncforge.md), l.326) | [#180](https://github.com/LylianMichel/DiskForge/issues/180) | S21 / 22 | Valider et clôturer le jalon V0.9 à V1.0 |
| `P14-040` ([source](originaux/14-syncforge.md), l.332) | [#181](https://github.com/LylianMichel/DiskForge/issues/181) | S21 / 22 | Rejouer le parcours final utilisateur |
| `P14-041` ([source](originaux/14-syncforge.md), l.333) | [#182](https://github.com/LylianMichel/DiskForge/issues/182) | S21 / 22 | Vérifier droits, erreurs et confidentialité |
| `P14-042` ([source](originaux/14-syncforge.md), l.334) | [#183](https://github.com/LylianMichel/DiskForge/issues/183) | S21 / 22 | Construire et tester une installation propre |
| `P14-043` ([source](originaux/14-syncforge.md), l.335) | [#184](https://github.com/LylianMichel/DiskForge/issues/184) | S21 / 22 | Écrire la documentation et préparer la release |
| `P14-044` ([source](originaux/14-syncforge.md), l.336) | [#185](https://github.com/LylianMichel/DiskForge/issues/185) | S21 / 22 | Publier ou rester en bêta |
