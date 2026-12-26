# DFU-037 (#365) — détection à la demande des bibliothèques de jeux

**Préparation candidate, validation Windows réelle restant à faire.** Dans la vue Bibliothèques de jeux, « Détecter mes bibliothèques » déclenche l'IPC `discover_game_libraries()`, sans chemin ni autre argument. Aucun appel au démarrage, au changement de page ou en tâche de fond récurrente. La sélection manuelle Steam/Epic P07 reste disponible et partage le même verrou natif. Aucun mouvement de jeu, lancement, protocole externe, écriture/effacement, modification de DRM, réseau, compte joueur ni persistance.

## Sources autorisées

- Steam : lire exclusivement les chemins d'installation du registre local `HKCU\Software\Valve\Steam` (`SteamPath`) et `HKLM\Software\Valve\Steam` (`InstallPath`, vues 32 et 64 bits), plus les dossiers Windows ProgramFiles/ProgramFilesX86 retournés par l'API Known Folder avec le sous-dossier `Steam\steamapps`. Le registre est un indice local non contractuel du client, pas un certificat d'installation.
- Lire `libraryfolders.vdf` uniquement dans les dossiers Steam initiaux ouverts avec les garde-fous P07 ; formats scalaires historiques et objets actuels à clés numériques acceptés. Seul le champ `path` devient un indice. Pas de récursion dans les bibliothèques dérivées, ni de lecture d'autres fichiers de configuration/comptes. Ce format interne n'est pas une API Valve stable.
- Epic : `FOLDERID_ProgramData\Epic\EpicGamesLauncher\Data\Manifests` uniquement. Les chemins déclarés par les fichiers `.item` restent des données affichées, jamais ouverts. Aucune découverte de contenu à partir d'un chemin Epic déclaré.
- Aucun adaptateur Xbox/Battle.net/Riot ni autre client inventé. Pas de recherche globale sur les volumes/profils, ni d'exécution de commandes système. Les clés d'installation et fichiers locaux constituent des indices, pas des preuves d'intégrité ou de permissions de déplacement.

## Confinement et limites

Chaque indice est validé comme chemin local absolu, sans alias réseau/périphérique, nom ambigu, traversal, réserves DOS, réanalyse, jonction ou fichier/dossier protégé. La découverte automatique refuse notamment les composants profils Users, WindowsApps, WpSystem et zones système ; utiliser la sélection explicite existante si l'installation n'est pas détectée. P07 revérifie le volume local réel (refus SUBST/réseau) et ouvre chaque dossier sans suivre les liens ; les exceptions Program Files et ProgramData restent celles du lecteur P07. Accès compte courant, aucune élévation ou changement d'ACL.

Maximum 16 dossiers candidats examinés, file d'indices 64, index VDF au plus 256 Kio et 64 entrées par objet de bibliothèque (blocs imbriqués bornés par P07), jeux 1 024, entrées 4 096 et 32 Mio par dossier P07. Les lectures Windows peuvent rester bloquantes : pas de délai garanti. Fichiers de comptes jamais ouverts ; les manifestes peuvent contenir des métadonnées non pertinentes, seules les données de bibliothèque utiles à l'inventaire sont conservées dans le résultat. Résultats en mémoire de session : pas d'export ni télémétrie.

États distincts : non détecté (dans le périmètre, pas une preuve d'absence), aucun jeu observé, partiel, indisponible, détecté. Provenance par ligne, emplacement de manifeste non vérifié ou dossier observé, taille déclarée ou inconnue. Les identités répétées restent à confirmer et le total ambigu est masqué. Une nouvelle détection remplace ses précédents résultats automatiques ; les sélections manuelles sont conservées sauf observations de même dossier remplacées. Aucun droit de déplacement ni absence de DRM n'est déduit.

## Sources officielles consultées (24/12/2026)

- [Valve — déplacement et stockage Steam](https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327) et [Steam Support — steamapps usuel](https://help.steampowered.com/en/faqs/view/3C73-90F9-F600-0266). Le registre et l'index sont des conventions observables, non documentés comme API publique stable.
- [Epic — installation académique UE, dossier des manifests](https://dev.epicgames.com/documentation/unreal-engine/academic-installation-of-unreal-engine).
- [Microsoft — RegGetValueW](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-reggetvaluew), [SHGetKnownFolderPath](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath) et [KNOWNFOLDERID](https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid).

## Vérification

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --lib games::
node --test tests/frontend/game-discovery.test.mjs
npm run build
python3 tests/e2e/p07_041_static_checks.py
```

19 tests Linux synthétiques : modèle VDF moderne et legacy, format hostile,
chemins refusés, inventaire P07 en lecture seule et statuts. Le moteur de
découverte testé avec handles fictifs détecte deux bibliothèques Steam et un
inventaire Epic sans récursion, refuse un fichier index à lien physique,
plafonne les dossiers examinés, masque les champs de compte du manifeste,
et conserve les fichiers témoins inchangés ; tests DOM déclenchement sur
clic, absence, état partiel, erreur, ancien résultat retiré, sélection manuelle de
secours et migration désactivée. Contrôle de types ARM64 effectué avec les
bindings SQLite et sans liaison/exécution Windows. Aucun client réel installé ni
registre réel Windows lu pendant ces essais cloud. À valider DEV Windows x64 et
ARM64 : compte standard, Steam dossier usuel et bibliothèque sur autre disque,
Epic, absence de client, permission refusée, réanalyse/manifestes malformés dans
fixtures jetables ; vérifier que la découverte est strictement en lecture seule.

### Complément de validation native DFU-037 (candidat)

La fixture `games::discovery::tests::hosted_ntfs_discovery_fixture` est réservée au runner Windows ARM64 hébergé et à la PR de diagnostic. Elle injecte uniquement des indices de bibliothèques créés dans un sous-dossier neuf du checkout jetable ; elle appelle le véritable ouvreur de dossier P07 et le moteur de découverte, et n'appelle pas les API registre/KnownFolder avec de vraies installations. Elle vérifie deux bibliothèques Steam et un manifeste Epic, leurs tailles déclarées et inconnues, la provenance et le dossier observé, les refus d'un chemin hostile et d'un manifeste lié physiquement, l'absence de client et le contenu des fichiers témoins inchangé. Le marqueur `DFU037_NATIVE_NTFS_OK` n'est émis qu'après l'exécution réussie de toutes ces assertions. Aucun client réel, changement de registre, activation IPC, recherche globale, migration ou lancement ; la preuve x64, la validation GUI/DEV réelle et #361 restent nécessaires. Le test ordinaire est ignoré ; l'étape CI dédiée exige son exécution effective.
