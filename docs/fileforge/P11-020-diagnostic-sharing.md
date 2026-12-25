# #108 / PR #418 — diagnostic du déplacement NTFS local

**Diagnostic uniquement**, non exécuté sur Windows à la date de préparation. Pas de modification de la production, de commande de déplacement, de route IPC, de partage d'accès utilisateur, de privilège, d'activation, de fermeture de ticket ni de fusion de PR.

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

Cette fixture préparatoire **n'a pas été exécutée Windows** et son succès futur ne suffit jamais à clore #108 ou déclarer #418 fusionnable.
