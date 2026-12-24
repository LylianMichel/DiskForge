# DFU-028 (#191) — inventaire de jeux optionnel

**Statut :** adaptateur de projection et tests préparés sur branche par ticket.
Option OFF : aucun nouveau handler IPC, aucune lecture automatique, aucun accès
au registre, réseau, compte joueur, jeu réel, lancement, modification de fichiers
ou privilège ajouté. La validation P07-034 (#34) et les clients Windows réels
restent des dépendances de mise en service.

Le point d'entrée natif `inspect_ultimate_selection` réemploie le lecteur de
manifestes P07 et son confinement par sélection explicite. À partir du rapport,
`InventorySnapshot` stocke une observation en mémoire (horodatage, complétude),
et projette une taille **déclarée ou inconnue** et un emplacement **dossier
observé, chemin de manifeste non vérifié ou inconnu**. Aucun chemin déclaré n'est
ouvert. Le dossier Steam observé ne prouve ni installation complète ni droit de
migration. Les chaînes de chemin restent locales, à titre d'affichage. Aucune
taille mesurée n'est inventée. Le total déclaré est absent pour inventaire partiel,
conflit d'identité client/titre entre bibliothèques, taille inconnue ou débordement
JS. Les titres distincts et les occurrences de manifestes sont distingués.
Max. 16 bibliothèques et limites P07 par sélection conservées. Pas de cache ni de
persistance.

| Client | Source et portée | Limite |
|---|---|---|
| Steam | AppState .acf P07, dossier steamapps choisi, présence ordinaire dans common | format interne non contractuel, taille déclarée |
| Epic Games | .item P07 du dossier Manifests choisi | chemin déclaré non suivi, taille déclarée; pas d'installation prouvée |
| Xbox / Battle.net / Riot | aucun nouvel adaptateur | non pris en charge |
| Autres | aucune détection présumée | inconnu |

Sources officielles consultées le 24/12/2026 : [Steam Support](https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327) pour bibliothèques et vérification via client officiel ; [Epic documentation](https://dev.epicgames.com/documentation/unreal-engine/academic-installation-of-unreal-engine) confirme le dossier Manifests et AppName dans le cas de distribution académique UE ; [Epic Support](https://www.epicgames.com/help/c-32735058/c-36403860/a12469649) confirme que la méthode de changement d'emplacement dépend de la version du client. Ce ne sont pas des contrats d'API génériques ou de migration ; ne pas rétroconcevoir de commandes ni étendre aux clients non validés.

## Vérification

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml games::
```

Fixtures synthétiques : Steam dossier présent/absent, Epic déclaré, zéro vs
inconnu, manifeste partiel, doublon d'identité inter-bibliothèques, débordement et
client inconnu/non supporté. Inspection P07 réelle sur ces seuls fichiers,
contrôle de non-modification du manifeste. Accepter le ticket seulement après
essai DEV x64/ARM64 avec titres de test autorisés et #34, sans déplacer de jeu ;
les options ne sont pas activées par la présence de ce code.

## Intégration lecture seule dans la bibliothèque native existante

L'écran Jeux réutilise désormais le rapport courant du lecteur Steam/Epic, en
sélection manuelle ou découverte locale déclenchée explicitement. Les champs
de taille déclarée et de chemin observé/déclaré sont indiqués séparément ; le
total n'est affiché que pour un inventaire non partiel, non ambigu et toutes les
tailles connues sans dépassement. Identités répétées, y compris les occurrences
identiques fusionnées pour l'affichage, ne produisent pas de total. Les
manifestes rejetés restent des incidents clairement non reconnus, sans titre,
taille ou installation inventés. Le filtre Inconnu et la liste des adaptateurs
non disponibles n'impliquent aucune recherche de jeux hors Steam/Epic.
La projection native préparée ci-dessus reste réutilisable pour #192 ; aucune
nouvelle lecture ou autorité n'est ajoutée par cet enrichissement d'interface.
