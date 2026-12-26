# #108 / PR #418 — diagnostic du déplacement NTFS local

**Diagnostic uniquement**, exécuté sur runner Windows ARM64 le 25/12/2026 (résultats contrôlés ci-dessous). Pas de modification de la production, de commande de déplacement, de route IPC, de partage d'accès utilisateur, de privilège, d'activation, de fermeture de ticket ni d'autorisation de fusion du candidat de déplacement #418.

## Observation déjà obtenue

- PR #418 `bd7470af6f78f041c24bd666cd4ee0c0cd235854`; [CI 51617655781](https://github.com/LylianMichel/DiskForge/actions/runs/51617655781). Linux vert; [job ARM64 159759817700](https://github.com/LylianMichel/DiskForge/actions/runs/51617655781/job/159759817700) rouge dans `fileforge_native_edits.rs:362`, `ntfs_move_regular_file_cancel_collision_then_apply` : 7/8, Win32 32, `uncertain` au lieu d'`applied`. Source témoin conservée, destination absente, collision témoin intacte. Ne pas remplacer l'assertion de succès ni ignorer le test existant.
- Le code de cette PR ouvre les répertoires avec `FILE_SHARE_READ`, y compris la cible. [FILE_RENAME_INFORMATION — Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/content/ntifs/ns-ntifs-_file_rename_information) explique que le noyau ouvre la cible relativement avec `FILE_WRITE_DATA | SYNCHRONIZE`. Le conflit de partage est une hypothèse fortement étayée, pas une preuve d'une correction sûre.

## Exécution isolée (uniquement runner NTFS Windows autorisé)

Un test séparé, ignoré par défaut, crée un répertoire temporaire exclusivement, sur disque fixe local NTFS. Le nom combine l'instant système (nanosecondes), le PID et un compteur du processus ; une collision de création est fatale et ne réutilise jamais l'existant. Un handle racine no-follow reste ouvert pendant la fixture et l'identité volume/fichier, le type et l'absence de reparse sont recontrôlés sur ce handle et un nouveau handle au nom original. **Aucun nettoyage destructif n'est tenté**, même en cas de panne ou d'identité incertaine : les quelques octets synthétiques sont conservés dans le runner hébergé éphémère. Aucun appel de suppression ni récursif n'est introduit. Les entrées sont toujours synthétiques; aucun chemin arbitraire ni paramètre utilisateur, aucune lecture de données utilisateur ou PC requis. Le test ouvre les handles sur les objets de sa fixture; la primitive NT de diagnostic utilise des noms constants, un handle cible exact, et `ReplaceIfExists=false`. Aucun fallback copy-delete ou retry. Le test relève le résultat brut de chaque condition et vérifie que l'identité, les bytes et témoins correspondent à l'état attendu. **Ne pas utiliser ce test pour rendre verte la PR #418** : l'assertion positive de la PR reste inchangée.

```powershell
cargo test --manifest-path crates/diskforge-native/Cargo.toml --locked --test fileforge_move_diagnostic -- --ignored --nocapture
```

| Condition strictement synthétique | Rôle |
|---|---|
| Partage lecture seul | Comparer au refus historique 32, préserver source et cible en cas d'erreur. |
| Partage lecture + écriture, sans suppression | Contrôle expérimental de compatibilité du noyau **dans le test uniquement**, jamais une proposition de partage pour la production. |
| Ouverture concurrente d'un répertoire vide séparé, attributs / data / DELETE | Observer les accès accordés ou refusés. Aucune mutation des métadonnées ni reparse dans cette première fixture. |
| Collision puis destination neuve | Aucun remplacement, original ou destination exacte suivant résultat observé, témoin indépendant inchangé. |

Le workflow CI Windows ARM64 exécute ce test explicitement, avec liste et preuve `1 passed; 0 failed`, **uniquement** pour une pull request du même dépôt dont la branche source est `test/P11-020-move-sharing-diagnostic`. Le pas est borné à 5 minutes et réutilise la compilation native habituelle. Il est ignoré sur toutes les autres branches, aucune autorisation ou variable secrète ajoutée, aucun `pull_request_target`. Les CI usuelles restent obligatoires. Ne pas lancer cette fixture sur le PC de l'utilisateur.

Les valeurs d'accès ou de publication sont des **observations**, pas des assertions de sécurité. Les refus inconnus restent des refus, une publication doit préserver l'identité. Le diagnostic n'est pas une preuve de réussite du chemin de production.

## Ce qui bloque toujours une correction en production

[CreateFileW — Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew) précise que les indicateurs de partage ne couvrent pas les demandes d'accès aux attributs ou attributs étendus. [MS-FSA FSCTL_SET_REPARSE_POINT](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-fsa/4aeefef8-92c3-4abc-af7a-a610caf8a165) définit une opération autorisée par `FILE_WRITE_DATA` **ou** `FILE_WRITE_ATTRIBUTES`, et refuse un répertoire non vide. La documentation ne suffit donc pas à établir que le partage restrictif seul bloque la conversion d'un répertoire vide en reparse point. Même le contrôle de l'identité du handle avant/après ne prouve pas l'absence de redirection pendant l'appel. [FSCTL_REQUEST_OPLOCK — Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ni-winioctl-fsctl_request_oplock) précise que certaines ruptures d'oplock de répertoire sont consultatives et ne doivent pas être acquittées avant que les changements surviennent. Un oplock seul n'est pas une barrière d'autorisation.

Pour autoriser un futur correctif :
1. Prouver sur fixtures NTFS dédiées la portée de l'ouverture relative en présence d'un répertoire renommé/remplacé, d'un hardlink et d'un point reparse inséré avant ou pendant la tentative; vérifier cible et témoin hors racine **mais à l'intérieur du périmètre synthétique**. Tester l'absence d'effet hors périmètre, pas seulement la détection a posteriori.
2. Montrer que chaque barrière est atomique ou empêche la mutation concurrente **pendant** l'appel noyau. Aucun joker, chemin absolu, élévation, assouplissement de partage non prouvé, réessai ou copy/delete. Si l'API ne permet pas cette preuve, conserver la fonctionnalité indisponible.
3. Rejouer le test positif original de #418, les négatifs, l'invalidation du scan/selection, la cible Windows ARM64 et x64 réelles, puis CI complète de l'arbre exact sur `dev` actualisé. Le test actuel ne valide aucune de ces portes.

La fixture préparatoire a été exécutée sur Windows ARM64 (voir relevé ci-dessous). Son succès en tant que diagnostic ne valide pas le déplacement FileForge, ne suffit pas à clore #108/#39 et ne rend pas #418 fusionnable.

## Résultat réellement observé — relevé du 26/12/2026

La PR de diagnostic [#506](https://github.com/LylianMichel/DiskForge/pull/506), head `4e38bb254147f8198f386663473169b90e246b20`, est fusionnée. Le [run 51788422256](https://github.com/LylianMichel/DiskForge/actions/runs/51788422256) est vert ; le [job Windows ARM64 160103875085](https://github.com/LylianMichel/DiskForge/actions/runs/51788422256/job/160103875085) confirme l'exécution explicite de `observe_cross_parent_target_share_compatibility` dans le pas dédié. Les résultats bruts ont été relevés dans ce log, pas extrapolés du succès du job :

| Condition de diagnostic | Ouverture concurrente attributs | Ouverture concurrente data | Ouverture concurrente DELETE | Collision | Nom neuf |
|---|---|---|---|---|---|
| Strict `FILE_SHARE_READ` | Ouverte | Refus Win32 32 | Refus Win32 32 | Refus Win32 32 | Refus Win32 32 |
| Contrôle expérimental `FILE_SHARE_READ\|FILE_SHARE_WRITE` | Ouverte | Ouverte | Refus Win32 32 | Refus Win32 183 | Publication réussie |

Le test confirme identité et contenu de l'objet à son emplacement observé, témoin de collision inchangé, témoin indépendant inchangé ; les fixtures sont restées dans le runner éphémère. Le contrôle expérimental est un déplacement NTFS réel de **fixture**, mais utilise une politique différente du produit et admet l'ouverture concurrente data. Une sonde d'ouverture n'est pas une preuve d'absence de mutation. Aucune conversion reparse n'a été tentée ni exclue atomiquement ; aucune garantie de verrouillage alternatif n'est démontrée. La documentation Microsoft citée plus haut explique la réouverture de la cible par le noyau avec un accès en écriture ; pas de correction valable par simple ajout de ce partage. Aucun changement de production, aucun nouvel essai destructif, ni relâchement des verrous n'est justifié.

## Conséquence pour le jalon #39 (P07-039)

- Le critère de rapport est documenté par la [recette x64 de copie, export JSON et restauration](../verification-P07-041-securite.md) du candidat portable `1dd0aab231878ace79c0b2ea8022d2c238cab6cc`. Les trois fichiers synthétiques de 33 octets ont la même empreinte ; la source a été volontairement conservée. Ce scénario est une **copie**, pas un déplacement.
- Le déplacement produit reste non démontré : #418 est rouge sur l'assertion positive, #506 montre seulement le mécanisme de refus strict et un contrôle expérimental non admissible en production. La création/renommage dans un seul dossier ne prouve pas non plus le déplacement entre deux dossiers.
- **NO-GO pour considérer #39 achevé** : #38 est fermé, mais #39 et #108 restent ouverts. Le code de déplacement ne doit pas être activé tant que la portée autorisée, la concurrence pendant l'appel et le résultat positif ne sont pas prouvés sans affaiblir les garanties. Aucun tag, release, suppression de fichier système ou merge vers main.
