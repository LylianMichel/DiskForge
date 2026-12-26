# FileForge QA #106 — hôte Windows de recette isolé (candidat, non produit)

Ce lot est lié à #106 et **empilé sur le candidat #563**, pas une activation ni
une clôture. L'exécutable distinct `fileforge-resume-qa.exe` est une cible
Cargo opt-in, sans installateur, sans publication produit. `diskforge.exe`
reste la cible par défaut. Les deux gardes produit demeurent constants false.

## Isolation

- AppId Tauri : `com.diskforge.qa.fileforge.resume` (jamais `com.diskforge.app`).
  Le mini-hôte vérifie que Tauri a résolu exactement son AppLocalData attendu,
  exige le marqueur de préparation et des répertoires ordinaires. Aucun
  dossier n'est créé au démarrage par le mini-hôte. Il crée ensuite une seule
  WebView QA dans son sous-répertoire `webview` explicite et distinct du
  sous-répertoire `database`. Le profil rendu réel devra encore être constaté
  sur la machine QA ; la compilation ne prouve pas une exécution WebView.
- Seulement 8 IPC QA enregistrés : choix de dossier fictif, deux IPC de
  sauvegarde/reprise, liste/métadonnées/fil d'Ariane/fermeture, relevé de
  compteurs. Aucun IPC scan, origine d'analyse, transfert, réseau, volume,
  édition, export ou cache. Aucune permission plugin ajoutée.
- Les deux seuls chemins *acceptables* sont `fixtures/selected` et
  `fixtures/wrong` dans le périmètre natif pré-provisionné ; la comparaison
  lexicale exacte est effectuée avant métadonnées/validation. Tout lien,
  jonction, reparse, répertoire déplacé, alias ou chemin extérieur est
  refusé. Le propriétaire FileForge vérifie ensuite ses handles/identités
  ordinaires ; la fixture wrong ne doit jamais pouvoir restaurer une session
  appartenant à selected.
- La fenêtre QA réutilise les vrais `NativeFileForge`, `useFileForge`, validations
  de DTO et dialogues/owner de la branche #563. Aucun composant App global,
  scan ou transfert lancé. Adaptateur QA explicite, pas de chemin ni consentement
  fourni par le renderer. L'hôte ne lance aucune consultation de session ni
  catalogue au démarrage. Les compteurs natifs sont uniquement mémoire et
  récupérables par clic, sans chemin.
- **Limite importante** : un sélecteur natif Windows est un dialogue OS ; sa
  navigation visuelle n'est pas un sandbox du système de fichiers et
  `set_can_create_directories(false)` est une option macOS selon le plugin
  Tauri 2.9. Le garde d'autorité contrôle sa réponse avant tout accès du
  catalogue, pas les actions OS du testeur. Utiliser uniquement une VM jetable
  ou un compte de test isolé et ne jamais naviguer dans un profil réel.

## Ce que le CI fait

Workflow dédié au push de la branche de test exacte, runners hébergés seulement :
compilation frontend produit et QA distincte, tests DOM/contrats, audit
P07-041, audit structurel QA, refus du runtime produit compilé et testé,
tests non interactifs des bornes du mini-hôte, construction ARM64 sans
installateur. Artefact éphémère nommé fixture-only, empreinte SHA-256 et
architecture vérifiées. **Aucun démarrage de l'application graphique, pas de
VM, pas de VHD ni intervention sur PC dans cette préparation**. L'artefact
n'est pas une release. La tour x64 nécessitera une compilation x64 distincte.

## Recette interactive (NOT_RUN, GO distinct requis)

Ne pas exécuter ce guide sur une machine ou un profil personnel. Une décision
distincte doit autoriser la machine jetable et la recette. Ne pas monter,
initialiser ou modifier un volume sans autorisation explicite. La fixture
locale ci-dessous suffit à tester les refus de sélection/identité, pas le
débranchement physique d'un disque.

1. Vérifier le SHA-256 de l'artefact exact et le fichier build-info (commit,
   ARM64, AppId QA). Quitter le produit s'il est installé dans la VM. Dans
   le compte QA jetable, lancer manuellement `Prepare-Fixture.ps1 -Confirm
   QA-FIXTURE-V1`. Le script refuse un profil QA déjà présent, n'efface et
   n'écrase rien et ne crée que des dossiers/fichiers fictifs. Lancer ensuite
   explicitement `fileforge-resume-qa.exe --qa-fixture-v1`; aucun autre
   argument n'est accepté. Confirmer le titre « QA FICTIVE », l'identifiant
   et les dossiers LocalAppData QA / WebView / database distincts.
2. Sur fenêtre neuve, cliquer uniquement « Relever les compteurs natifs QA ».
   Tous les compteurs d'accès doivent être à 0, aucune génération active.
   Vérifier par outil de la VM que database est vide, pas d'IPC reprise ni
   de catalogue et que le WebView écrit uniquement dans son périmètre QA.
3. Choisir la racine fictive selected via dialogue natif. Ouvrir alpha/nested,
   revenir, choisir beta puis les favoris, ouvrir un deuxième onglet avec un
   historique distinct, changer de mode liste/grille, ouvrir le panneau droit
   et choisir gamma. Relever les captures et compteurs. Sauvegarder par le
   bouton explicite et accepter la confirmation. Vérifier que la base
   `database/fileforge-session.sqlite3` apparaît seulement alors. En cas de
   sauvegarde annulée, vérifier absence de nouvelle DB/réécriture.
4. Fermer la racine, fermer intégralement le processus QA (PID terminé).
   Relever SHA-256, taille, LastWriteTimeUtc de la DB et manifest SHA-256 des
   quatre fichiers fictifs. Ne pas afficher de chemins personnels. Rouvrir
   le binaire avec le même flag : PID différent, compteurs 0, génération
   nulle, DB inchangée. Aucun accès automatique n'est acceptable ; SHA
   inchangé seul ne prouve pas l'absence de lecture, d'où les compteurs.
5. Cliquer reprise, annuler le résumé natif. Compteur preview/summary +1, le
   picker et les publications de racine restent inchangés. Relancer et
   accepter le résumé, annuler le sélecteur ; picker +1 et aucune génération.
   Relancer puis sélectionner wrong : refus global, message explicite,
   aucun nouvel onglet ou accès, DB et fixture inchangées.
6. Reprendre et confirmer, sélectionner exactement selected. Alors seulement
   une nouvelle génération doit apparaître ; vérifier les deux onglets,
   modes, curseurs avant/arrière, favoris et panneau droit indépendants.
   Capturer les compteurs et la nouvelle génération. Fermer et répéter.
   Le rejet des anciennes références est déjà vérifié dans le test Rust
   `actual_resume_confirmation_entrypoint_cancellation_and_fresh_root`.
7. Après fermeture complète et uniquement dans la fixture, renommer un
   dossier non courant enregistré ou remplacer un homonyme fictif ; relancer
   et demander reprise. Le refus total doit préserver DB/manifest. Remettre
   la fixture en état depuis la VM sans toucher de vrais fichiers. Un
   dossier local renommé/absent ne vaut pas preuve VHD/USB ; ce dernier
   scénario reste NOT_RUN jusqu'à GO spécifique.
8. Inspecter le schéma SQLite et la charge JSON uniquement avec un outil
   local déjà disponible en **lecture seule**, sans afficher son contenu :
   absence de chemins, noms de fixture et anciennes références ; seules
   empreintes salées (non chiffrement), coordonnées logiques et layout
   bornés sont attendus. Vérifier également l'absence de fichiers sidecar
   persistants inattendus. Toute erreur est documentée avec son étape.
9. Consigner commit, artefact, architecture, PID, résultat par scénario
   PASS/FAIL/NOT_RUN, compteurs, hashes et captures synthétiques. Ne pas
   confondre recette du mini-hôte isolé et activation produit, ni supprimer
   les gates. La décision DEV et #106 restent ouvertes ; #104 est un gate
   backend distinct.

Aucune branche produit ou donnée utilisateur ne doit être modifiée par cette
recette, aucun tag ni installateur ne doit être publié.
