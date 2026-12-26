# #39 — hypothèse de cible NTFS non vide épinglée (diagnostic seulement)

La [PR #418](https://github.com/LylianMichel/DiskForge/pull/418) échoue sur le déplacement positif sous partage strict (Win32 32, source intacte) ; la [PR #506](https://github.com/LylianMichel/DiskForge/pull/506) a observé un déplacement de fixture avec partage d'écriture de la cible, mais cette ouverture n'est pas sûre à elle seule. Ne pas modifier le test positif original de #418.

## Hypothèse indépendante à éprouver

Le noyau doit rouvrir le dossier cible pour écrire son entrée de répertoire. Les opérations `FSCTL_SET_REPARSE_POINT` et `FSCTL_SET_REPARSE_POINT_EX` sont documentées comme refusant un dossier non vide. Si un enfant ordinaire, simple lien, est retenu par un handle sans partage écriture/suppression, perdre cette entrée exige un accès DELETE incompatible. Un dossier cible tenu sans partage DELETE et non vide par ce témoin, avec tous ses ancêtres retenus, pourrait donc conserver la liaison malgré l'ouverture d'écriture nécessaire au renommage.

Cette hypothèse n'est pas une nouvelle politique de production. Elle est étudiée exclusivement sur le runner Windows hébergé, pour un arbre de fichiers fictifs neufs. La seule cible de jonction possible est un dossier frère **hors racine sélectionnée mais dans la même fixture jetable**. Aucune entrée réelle, privilège, exécution locale, IPC, chemin utilisateur, fallback, suppression d'original ou activation. Aucun nettoyage récursif : les fixtures, y compris la jonction témoin, restent dans le runner éphémère.

## Scénarios

- Créer un dossier contrôle vide dans la fixture et appeler réellement `FSCTL_SET_REPARSE_POINT` avec une jonction vers le frère fictif. Exiger que la conversion du contrôle réussisse et que l'attribut reparse soit observé. Ce contrôle évite de considérer un manque de droits ou un buffer invalide comme preuve de sécurité.
- Sélection et source retenues en partage strict, dossier cible retenu sans DELETE mais avec ouverture WRITE **uniquement dans le diagnostic**. Vérifier la liaison par identités et attributs de handles. Retenir son enfant témoin sans partage WRITE/DELETE.
- Sur la cible non vide, réel appel FSCTL refusé exactement par Win32 145 ; tentatives de renommage et suppression du seul témoin fictif refusées par partage, cible renommée refusée, témoin et chemins intacts.
- L'accès WRITE_DAC est sondé sans modification d'ACL. Une mutation réelle puis restauration de l'attribut Hidden du dossier synthétique montre expressément que l'épinglage ne scelle pas toutes les métadonnées.
- Collision refusée. Deux threads synchronisés par barrière : une tentative de déplacement atomique sans remplacement par handle (même NTFS) et 64 tentatives concurrentes de changement de reparse de la cible. Exiger le refus 145 de chacune et le succès de la primitive de déplacement. Vérifier l'identité et les octets à la nouvelle place, l'ancienne entrée absente, la collision/le témoin/le dossier frère intacts, pas de publication hors racine.

Cette barrière permet une expérience concurrente bornée, pas une preuve de chevauchement de chaque instruction du noyau ; le contrôle de terminaison et les résultats CI sont requis. Une erreur/refus du scénario positif est un échec du diagnostic, pas un succès de déplacement.

## Conditions d'exécution

Le test ignoré par défaut exige le runner hébergé GitHub Windows, une PR et la branche exacte `test/P07-039-pinned-target-ntfs`. Le pas CI est borné et exige le marqueur `PINNED_TARGET_FIXTURE_VERIFIED` ainsi qu'un vrai test passé. Les autres checks ne sont pas affaiblis. Le fichier de tests normal reste inchangé pour ses anciens scénarios.

**Résultat en attente avant exécution CI du commit exact.** Même si la recette réussit, elle ne valide ni le partage général, ni les ACL et changements d'attributs concurrents, ni la protection de tous les ancêtres hors fixture, ni les ADS/mappages, ni les volumes et points de reparse réels au-delà du scénario, ni le backend/UI du produit. Le contrat de racine propriétaire et les permissions des répertoires arbitraires restent à définir/protéger par une vraie frontière d'autorisation. **#39/#108 ouverts, #418 reste NO-GO, pas de release ni de tag.**

Sources officielles : [FSCTL_SET_REPARSE_POINT](https://learn.microsoft.com/windows-hardware/drivers/ifs/fsctl-set-reparse-point), [FSCTL_SET_REPARSE_POINT_EX](https://learn.microsoft.com/windows-hardware/drivers/ifs/fsctl-set-reparse-point-ex), [FILE_RENAME_INFORMATION](https://learn.microsoft.com/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information), [DeleteFile et partage d'ouverture](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-deletefilea), [flux NTFS](https://learn.microsoft.com/windows/win32/fileio/file-streams), [CreateFileW](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-createfilew).
