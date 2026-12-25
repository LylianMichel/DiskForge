# P14-030 — Candidat backend : sauvegarde locale planifiée

Ce candidat ne crée aucune commande Tauri, ne change pas la navigation et n'active pas de fonctionnalité en production. La planification existante d'observation seule demeure inchangée. Aucun service en arrière-plan, plan persistant, exécution au démarrage ou répétition automatique.

Le candidat attend une sélection native explicite d'un fichier NTFS local et d'un dossier cible, puis une confirmation native indépendante de la prévisualisation (source, destination distincte fixée, quota, délai 15/30/60 s et débit de copie 1/4/16 Mio/s). Le plan conserve les handles d'origine, le nom sans écrasement et une empreinte SHA-256 indépendante avant confirmation. Il est limité à 64 Mio, expire 180 secondes depuis la sélection et ne peut pas être réutilisé. Le temps d'attente en pause ne consomme pas le délai actif, mais ne prolonge ni la fenêtre du plan ni celle du planificateur. Le permis de sélection partagé interdit le démarrage concurrent d'un autre transfert natif.

Après l'attente le même worker de copie natif revalide les identités de la source/cible, le quota et la capacité effective, l'absence de collision et l'empreinte avant toute écriture. Le nom confirmé reste inchangé même si une collision intervient. La copie par blocs utilise le contrôle de pause existant et un délai réservé avant chaque bloc, limité à la copie (pas aux lectures de confirmation/vérification d'intégrité). L'empreinte du partiel est également revérifiée par rapport au plan avant publication atomique sans remplacement.

Le contrôle d'annulation est à usage unique et sérialise le passage attente/worker. Une annulation durant l'attente empêche le départ ; après le passage au worker, seule l'annulation du transfert existant est utilisée, y compris le refus honnête une fois la publication engagée. La copie interrompue garde un partiel identifiable si nécessaire : aucune suppression/relance automatique.

## Limites de validation

- Le candidat n'a pas d'interface de sélection/confirmation native intégrée, ni de planification de dossier, service autonome, réplication distante ou programmation récurrente.
- Tests Linux synthétiques du cœur commun : délai de bloc, bornes du débit, annulation à usage unique, copie réelle de fixture et vérification SHA-256, annulation sans renommage final.
- Les checks Windows doivent encore compiler et exercer la chaîne de bout en bout avec le véritable dialogue natif, les handles NTFS, une collision tardive, l'expiration, le changement de capacité, le contrôle d'annulation et la publication. Ne pas activer l'interface ni fermer le ticket P14-030 sur ce candidat seul.

## Candidat de preuve Windows hébergée (à exécuter)

Quatre tests `transfer::tests::scheduled_backup_ntfs` utilisent uniquement des répertoires isolés construits par la fixture existante. Ils appellent le préparateur, le permis de sélection partagé et le vrai worker Windows avec la publication NTFS du crate natif. La confirmation est un acteur de test de confiance qui vérifie la prévisualisation exacte de la fixture ; aucun dialogue graphique n'est simulé ni déclaré validé, et aucune commande IPC n'est ajoutée.

- Sauvegarde d'un fichier après un vrai délai de 15 s, pause de l'attente, exclusion d'une ouverture concurrente en écriture, aucun effet avant déclenchement, SHA-256 et journal durable, copie distincte et conservation de l'original/version précédente ; l'annulation après publication est refusée.
- Annulation réelle pendant l'attente : aucun journal ou fichier créé, permis libéré.
- Collision tardive, expiration forcée exclusivement par un crochet `cfg(test)` qui peut seulement raccourcir l'autorité, et refus de la limite absolue 64 Mio malgré un quota supérieur ; aucun écrasement ni relance automatique.

Les vérifications Windows restent **à prouver par la CI hébergée**. La sélection graphique native et le comportement sur le PC final ne sont pas prouvés par ces fixtures ; conserver le runtime désactivé et le ticket ouvert.
