# FileForge QA #106 — contrôles fictifs explicites, vrai backend/GUI

L'hôte de cette recette est séparé du produit **et** de l'hôte QA sélecteur
natif précédent. AppId `com.diskforge.qa.fileforge.resume.controls`, binaire
`fileforge-resume-qa-controls.exe`, opt-in compile-time, runner GitHub Windows
hébergé exact seulement. Il refuse le lancement sur un PC personnel. Les
gardes produit de #563 restent constants false, le produit ne registre aucun
de ces IPC. Aucun plugin de dialogue, sélecteur OS, réseau, édition, scan,
transfert, volume ni permission ajouté. Le pipeline du sélecteur natif
précédent reste inchangé et NOT_RUN au-delà de la sélection de l'item.

Le testeur UIAutomation clique les vrais boutons de `NativeFileForge`, monté
dans une WebView réelle, puis les contrôles QA explicites proposés par cet
hôte. Chaque action de sélection/sauvegarde/reprise est d'abord staged avec
un jeton en mémoire unique du processus, TTL 120 s et thème d'action exact.
Le backend QA conserve le DTO de sauvegarde ou le `NativeResumePreview`
non sérialisable. Une annulation consomme le jeton et invalide le témoin natif
sans publier de racine ni réécrire SQLite. La confirmation appelle le vrai
owner Rust (choix/sauvegarde/reprise) uniquement avec l'enum `Selected` ou
`Wrong` résolu dans les deux dossiers fictifs pré-provisionnés. Aucun chemin
IPC, aucune autorité depuis un cache, aucun booléen libre ni preuve en clair
ne traversent le renderer. Toutes les revalidations du propriétaire restent
obligatoires.

## Recette et preuves attendues

- Artefact ARM64 sans installateur, SHA et commit exact du runner ; compte
  Windows éphémère, AppLocalData QA et dossier WebView séparés. Préflight UIA
  réellement interactif ; si indisponible : NOT_RUN, pas de remplacement par
  un mock ou un debug port.
- GUI initiale : compteurs natifs zéro, génération nulle, DB absente.
- Sélection fixture via contrôles QA, confirmation explicite ; deux onglets
  et panneau droit. Historique/favoris si les contrôles UIA sont observables.
- Sauvegarde annulée sans DB, sauvegarde explicitement confirmée, SHA/mtime
  DB et manifeste de quatre fichiers fictifs. Fermeture racine puis processus.
- Second PID, aucun appel automatique à la reprise ou au catalogue, hash
  DB inchangé ; preview annulé ; mauvaise fixture refusée ; racine fictive
  renommée temporairement (absence synthétique, pas VHD), refus sans
  publication/réécriture, remise de son nom ; reprise confirmée avec nouvelle
  génération et layout restitué (les états historiques/favoris sont confirmés
  en tests Rust et, uniquement si lisibles, dans la GUI).
- Fermeture et empreintes inchangées. Les preuves synthétiques sont dans
  l'artefact JSON du run. Les résultats restent différenciés : tests Rust,
  React DOM, GUI réelle WebView/owner, état partiel/non exécuté.

**OS_PICKER_NOT_RUN ; NATIVE_CONFIRMATION_DIALOG_NOT_RUN ;
PHYSICAL_VHD_USB_NOT_RUN.** Aucun dialogue système n'est contourné : cette
recette est un hôte QA différent et des contrôles QA déclarés, jamais une
activation du produit. Le #106, #563 et le GO produit demeurent ouverts. 
