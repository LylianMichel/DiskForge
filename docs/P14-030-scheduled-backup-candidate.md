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

## Candidat de confirmation native Rust (runtime toujours interdit)

Le texte de confirmation indique le **quota demandé exact** (64/256/1024 Mio), le plafond absolu effectif de 64 Mio par fichier, la marge de 64 Kio, la source et la destination distincte fixée issues du plan, le délai actif, le débit de copie, l'expiration de 180 secondes depuis la sélection, la collision refusée sans changement de nom et les limites de l'annulation. Une annulation durant l'attente refuse tout départ ; une annulation acceptée pendant la copie conserve le partiel identifiable sans le publier ; une publication déjà engagée ne peut pas être annulée.

L'orchestrateur Rust exige le permis partagé avant les deux sélections et consomme la confirmation du plan natif exact avant d'attendre ou de lancer le worker. Le refus de confirmation consomme le contrôle ; aucune attente, journal ou écriture n'est créée, et ce contrôle ne peut pas être réutilisé. Les tests existants passent maintenant par cette frontière, dont le succès complet via les sélections de fixture ; un nouveau test Windows vérifie le refus exact du quota 256 Mio, l'ordre des sélections et la libération du permis, ainsi que l'annulation du premier sélecteur. Le test Linux de texte ne prouve pas le dialogue GUI.

L'adaptateur Tauri candidat utilise les sélecteurs et la boîte de confirmation Rust existants, sans annotation IPC, enregistrement de handler, état de démarrage ou appel depuis le renderer. Son garde constant est **false** et refuse avant tout accès. Il constitue un candidat de compilation/revue, pas une fonctionnalité accessible. L'activation exige encore un propriétaire natif avec invalidation de génération lors des rechargements/fermetures, conservation du contrôle d'annulation et présentation effective pause/annulation, puis une recette GUI Windows réelle. La vérification de l'origine seule ne prouve pas ce cycle de vie. Aucun service, plan persistant, reprise après processus/veille, synchronisation distante ni restauration nouvelle ; #170 et #175 restent ouverts jusqu'aux preuves adaptées à leur périmètre.
