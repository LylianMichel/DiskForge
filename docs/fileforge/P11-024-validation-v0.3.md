# P11-024 (#112) — Gate FileForge V0.3 / opérations, Sprint 11

**PENDING — aucun GO, aucune validation d'opérations réelles, aucun tag.**
Source : [#112](https://github.com/LylianMichel/DiskForge/issues/112), Sprint
11 global V2.0 FileForge : opérations, milestone 12, priorité P0, DEV.
Critère historique exact : « Collision et interruption n’écrasent pas
silencieusement les fichiers. Rejouer les tests des tickets précédents.
Consigner ce qui a réellement été testé, les limites et le tag Git si tous
les critères sont satisfaits. »

Dépendances directes #111 et #107 ; #106/#101, #96 et #86 (gates humaines)
doivent être approuvées, puis #108–111 réellement intégrés. #109 table de
refus pure, #110 projection fixture et #111 classificateur de preuves
synthétiques ne constituent pas une implémentation d'opérations.
#108 et #113 sont encore en attente ; aucun déplacement, écrasement,
suppression, nouveau IPC ni corbeille activés par ces brouillons.

## Prérequis

- [ ] SHA exact candidat avec #108–111, ancêtres/branches, gates S9/S10 et
      DFU-013 (#107) approuvés ; preuve #83 et #84 intégrées et non régression.
- [ ] DA FileForge Stitch (double panneau, détail/confirmation, progression)
      approuvée ; captures de référence identifiées par DEV.
- [ ] Contrats effectifs #80 et #83 : capacité et identité live, moteur et
      journal uniques, même JobRef, contrôle des racines/volumes/handles.
- [ ] Cas réel autorisé de #108 (créer, rename, copy, move) défini par
      développeur, preuve résultat et réversibilité ; refus clair si non sûr.
- [ ] Politique remplacement #109 décidée. La copie historique est
      no-replace : le cas de remplacement **réel** ne doit pas être annoncé
      si aucune stratégie sûre et autorisée n'existe. Une proposition de
      renommer la cible n'est pas un remplacement réussi.
- [ ] Windows x64/ARM64 et tests natifs au SHA exact ; version OS/compte,
      build et règles de protection relevées.
- [ ] Uniquement fixtures neuves et sentinelles synthétiques. Pour
      matériel, développeur choisit deux supports/volumes distincts
      explicitement dédiés aux tests ; aucun D: du projet ni dossier
      personnel, ni autorisation de débrancher pendant scan/transfert.
- [ ] Vérifier absence de fichier utilisateur, définir manifestes,
      tailles/SHA mesurés avant/après, préserver journaux de test isolés.

## Recette reproductible (une ligne de preuve par cas)

| ID | Ticket / action | Attendu | État / preuve |
|---|---|---|---|
| V03-1 | #108 création dossier/renommage autorisés sur fixtures | Effet attendu uniquement, identités/empreintes préservées, refus si cible existe | PENDING |
| V03-2 | #108 copie vers cible absente | Hash/bytes exacts, source conservée, journal et résultat publié cohérents | PENDING |
| V03-3 | #108 déplacement même volume/inter-volume, séparément | Effet natif réellement supporté, aucune suppression source avant preuve et décision ; si non supporté, limite/gate non validé, ne pas annoncer un move | PENDING |
| V03-4 | #108/107 stale/cached/cross-root, identifiant forgé ou panneau incorrect | Refus explicite, source/cible et autre panneau intacts | PENDING |
| V03-5 | #109 collision initiale et tardive après prévisualisation | Cible concurrente octets exacts et source intacte, aucun écrasement silencieux, aucun remplacement implicite | PENDING |
| V03-6 | #109 autre nom/cible puis nouvelle confirmation et, si et seulement si autorisé, remplacement contrôlé | Alternative non destructive réussie ; remplacement réel exige contenu antérieur récupérable et vérifications. Aucune substitution ou suppression+copie cachée | PENDING |
| V03-7 | #110 progression, annulation avant/pendant/vérification et après publication | JobRef exact, 100 % ≠ publication, annulation coopérative et aucune modification silencieuse, partiel/état incertain explicites | PENDING |
| V03-8 | #110 collision de jobs et panne journal | Pas de second moteur, pas de réutilisation d'ID ni de reprise automatique ; conserver les fichiers | PENDING |
| V03-9 | #111 copie entre deux volumes réellement distingués | Hash source/destination après, source intacte et journal durable ; distinguer emulation et matériel | PENDING |
| V03-10 | #111 espace insuffisant, changement source, erreur I/O partielle, hash invalide | Refus/panne sans publication incorrecte ni substitution ; sentinelles préservées | PENDING |
| V03-11 | #112 UX/DA au clavier, focus, thème clair/sombre et navigation | Confirmation claire, source/destination explicites, état de refus affiché, aucun effet caché | PENDING |
| V03-12 | #112 non-régression S8/S9/S10 et historique P07 | Tests ciblés plus suite complète, compte standard/volume absent/permission selon gates déjà décidées | PENDING |

Le scénario « disque absent » s'éprouve d'abord par adaptateur injectable
ou éjection sécurisée après arrêt des activités sur support de test,
jamais en débranchant le disque utilisateur. Une panne simulée n'est pas
une preuve de coupure réelle ; conserver explicitement la distinction.

## Rejeu et rapport

Commandes à vérifier au SHA intégré avant exécution :
`cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml`,
suites scanner/domain, `npm run build`, `npm run test:frontend`,
CI Windows x64/ARM64. Ajouter les tests ciblés effectivement intégrés
#108–111. Ne pas compter deux fois les mêmes tests. Type-check, fixture,
tests DOM et essai réel sont des niveaux distincts.

| Preuve | Valeur |
|---|---|
| SHA candidat et commits/PR #108–111 | PENDING |
| Gate #86/#96/#101/#106 et preuve #107 | PENDING |
| DA #78 et maquettes choisies | PENDING |
| Run CI / versions / compte / profil | PENDING |
| Manifestes source/cible et empreintes réelles (fixtures) | PENDING |
| V03-1 à V03-12 résultats observés et références | PENDING |
| Cas de remplacement autorisé/refus et stratégie récupération | PENDING |
| Cas inter-volume distinct, matériel vs simulation | PENDING |
| Anomalies, limitations et actions correctives | PENDING |
| Décision développeur GO/No-go datée et motivée | PENDING |
| Tag Git (autorisation spécifique après validation) | Aucun |

**Sortie :** GO uniquement si la recette réelle établit absence d'écrasement
silencieux en collision/interruption, effets demandés et limites
effectivement acceptés, non-régressions, décisions humaines documentées.
Sinon No-go/PENDING avec ticket ouvert. #113 (DFU-014) exige ce gate
et liaison même JobRef entre Explorateur et Transferts, mais ne doit pas
activer corbeille avant #122/S13. Ne pas déclarer V0.3/V2.0 publique,
créer un tag ou fusionner dev/main sur la seule base de ce rapport.

## Preuves préparatoires effectivement observées (cloud Linux, 24/12/2026)

Ce relevé est ajouté pour documenter **les tests de préparation**, pas pour
valider la recette V0.3. Les branches suivantes ont été publiées seules en
chaîne, sans PR, sans merge et sans activation ni changement d'IPC ; elles
ne constituent encore aucune cible opérationnelle validée.

| Ticket | SHA exact (branche préparée) | Tests Rust cloud observés |
|---|---|---|
| #108 | `caea97b07b3140dc6f4be503cbefa1e27c2986d3` | 45/45 domaine signalés sur l'intention non autorisante. |
| #109 | `c3b957c1cca8f4731fe976ecc793f016fac9ba51` | 49/49 domaine, dont 4 tests collision purs : 60 combinaisons abstraites, remplacement toujours indisponible. |
| #110 | `43bf1afd4c991ee41147e8713255d8ef34242f3e` | 112/112 natifs, dont 6 tests projection JobRef fixture ; pas de seconde file ni worker. |
| #111 | `d6f78debaee774b04b0ec86204b59826c84db0ed` | 49/49 domaine, 119/119 natifs (dont 7 nouveaux tests #111), 22/22 scanner, soit 190 tests distincts cumulés. |

Exécution locale Linux x86_64, Rust stable 1.100.1, Cargo `--locked --offline`,
fixtures synthétiques. Formatage et contrôle diff réussis ; #111 compare
les SHA-256 de cinq recettes artificielles calculées en mémoire et
classe les pannes injectées ; aucun test de copie inter-volume physique,
de remplacement autorisé réel, de déplacement ou corbeille dans les ajouts S11.
Le premier build du test SHA a refusé le format LowerHex du type Array
sha2 ; correction limitée à formatter individuellement les 32 octets,
puis toutes les suites ci-dessus réussies. Les avertissements Linux
historiques n'ont pas été modifiés.

Les cases de recette humaine et Windows restent **PENDING**. L'original
et les volumes/permission/confirmation des opérations FileForge doivent
être prouvés réellement avant fermeture. **Aucun GO, aucune clôture ni
tag ; FileForge reste OFF.** #113 reste une intégration préparatoire, pas
une autorisation de lancer un transfert depuis l'Explorateur.
