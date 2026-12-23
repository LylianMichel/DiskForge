# P07-030 — Inventaire local des bibliothèques (lecture seule)

**Portée.** Sur Windows uniquement, inventaire explicitement sélectionné via `choose_game_library(client)`. Le moteur n’accepte aucun chemin venant du renderer. Sélection Steam : le dossier `steamapps` de chaque bibliothèque. Epic : le dossier `Manifests` (sur Windows, `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests` est un emplacement usuel). Battle.net, Xbox, Riot et autres clients restent **non pris en charge**, pas de faux inventaire. Pas de recherche récursive dans les fichiers de jeu ni de lecture des clés de registre, des comptes, du réseau ou des processus.

- Steam : lire les champs scalaires `appid`, `name`, `installdir`, `SizeOnDisk` d’un `appmanifest_<id>.acf`, valider l’AppID, refuser les noms de dossiers ambigus et les liens (y compris les fichiers physiques à liens multiples). Vérifier uniquement si le dossier ordinaire `common/<installdir>` existe dans le dossier sélectionné. Ne pas lire son contenu. Les blocs VDF imbriqués ne sont pas interprétés.
- Epic : lire `AppName`, `DisplayName`, `InstallLocation`, `InstallSize` d’un `.item` JSON. Chemin déclaré uniquement, jamais suivi ni ouvert. Présence de l’installation non vérifiée ; taille du manifeste éventuellement inconnue. Les schémas de manifestes sont des conventions observables, pas des API publiques stables : les variantes inconnues échouent sans inventer des entrées.
- Chaque manifeste est limité à 256 Kio ; un inventaire à 32 Mio, 4 096 entrées de répertoire et 1 024 jeux ; résultats partiels et incidents signalés. Les répertoires sont ouverts par handles sans suivi de liens. Les racines protégées du scanner générique restent interdites ; les seules exceptions de cet adaptateur sont les répertoires de métadonnées Steam usuels explicitement choisis dans `Program Files (x86)`/`Program Files` et le dossier Epic `ProgramData/Epic/EpicGamesLauncher/Data/Manifests`. Aucun autre sous-dossier système n’est exploré. Les limites de volume et de nombre ne constituent pas un délai maximal garanti (une lecture Windows peut rester bloquante). Données uniquement en mémoire de session (16 dossiers maximum), pas de persistance ni d’export automatique.
- L’UI est fidèle à Stitch (cartes, tableau filtrable, panneau de détail). Les valeurs de démonstration sont fictives et ne sont jamais affichées en mode natif. Taille déclarée ≠ occupation réelle ; présence d’un dossier ≠ jeu jouable, complet ou migrable. Aucune action de migration n’existe dans P07-030. Aucun jeu géré, même si son dossier est présent, n’est indiqué déplaçable. Les actions de migration appartiennent à P07-031/P07-032.

## Essais reproductibles

Rust (fixtures synthétiques, aucun compte ni titre réel) : `cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml` ; positif Steam/Epic, erreurs de parse, Discordance AppID, tailles inconnues, liens et dossier manquant, limites. Frontend : `npm ci`, `npm run build`, `npm run test:frontend`.

**Validation manuelle Windows ARM64 à réaliser avant clôture du ticket :** télécharger l’exécutable CI correspondant, ouvrir Bibliothèques de jeux. Dans un nouveau dossier de test local (pas un dossier de jeux existant), créer `steamapps/common/Jeu`, puis `steamapps/appmanifest_42.acf` :

```text
"AppState" { "appid" "42" "name" "Jeu de test" "installdir" "Jeu" "SizeOnDisk" "6500" }
```

Sélectionner `steamapps` (Steam), vérifier le titre et taille **déclarée**, présence observée et migration désactivée. Dans un autre dossier de test `Manifests`, écrire `fixture.item` :

```json
{"AppName":"fixture","DisplayName":"Epic fictif","InstallLocation":"Z:\\Fake\\Game","InstallSize":12}
```

Sélectionner `Manifests` (Epic), vérifier présence non confirmée. Ajouter un `.item` malformé dans la fixture ; réactualiser par nouvelle sélection et vérifier que l’incident est visible. Annuler la sélection et vérifier qu’aucune lecture supplémentaire n’apparaît. Ne jamais utiliser un jeu installé pour tester une migration. Aucune donnée personnelle dans la preuve. L’intégrité du client, le lancement réel et le contenu du stockage restent hors périmètre.

## Sources de contexte (23/12/2026)

- [Support Steam, déplacer les bibliothèques via le client](https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327) et [SteamApps/Common](https://help.steampowered.com/en/faqs/view/639B-6FC9-EBDF-5A03).
- [Documentation Epic, emplacement des fichiers .item](https://dev.epicgames.com/documentation/en-us/unreal-engine/academic-installation-of-unreal-engine).
