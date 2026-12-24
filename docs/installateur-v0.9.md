# P07-038 — Installateur Windows (candidat V0.9)

## Décision

Construire un installateur NSIS `-setup.exe` par architecture native (x64 et ARM64) sur deux runners Windows. L'installation vise le compte utilisateur (configuration `currentUser`) ; pas de service ni d'élévation imposée par DiskForge. L'application conserve son identifiant `com.diskforge.app`. WebView2 peut être téléchargé par le programme d'installation s'il manque. C'est un artefact de test non signé, pas une release stable.

## Reproduction

Depuis un terminal développeur Visual Studio correspondant à la cible, avec Node 22 compatible et Rust stable MSVC :

```powershell
npm ci
npm run tauri build -- --config src-tauri/tauri-installer.conf.json --bundles nsis --target aarch64-pc-windows-msvc
# Sur machine x64 : utiliser x86_64-pc-windows-msvc à la place.
```

Les installateurs sont attendus sous `src-tauri/target/<target>/release/bundle/nsis/`, et le binaire de build restauré sous `src-tauri/target/<target>/release/diskforge.exe`. Le workflow vérifie la machine PE du **binaire applicatif**, et non celle du bootstrapper NSIS qui peut avoir une architecture différente. Il produit les empreintes SHA-256 et une fiche de provenance (commit et cible). Les fichiers sont des artefacts temporaires, sans publication GitHub Release.

## Workflow

`package-windows.yml` déclenche le packaging sur une branche dédiée `ci/package-*`, sur PR qui modifie les entrées de packaging, ou via déclenchement manuel une fois le workflow livré sur la branche par défaut. Les vérifications ordinaires continuent dans `ci.yml`. Aucun secret de signature, aucune clé ni permission de publication n'est nécessaire. L'absence de bundle ou une machine PE incorrecte est un échec explicite.

## Validation restant à faire

- Vérifier les deux jobs et les empreintes des installateurs générés sur le build intégré de #37.
- Exécuter installation, lancement et fermeture sans droits admin sur machines Windows ou VM propres de chaque architecture. Utiliser uniquement des fixtures, jamais des fichiers personnels.
- Vérifier la persistance du journal et des paramètres après redémarrage, la désinstallation sans suppression des données utilisateur, puis réinstallation et restauration assistée. Ne jamais utiliser un mode de désinstallation qui efface explicitement les données.
- Si l'installation est bloquée, noter le message exact, ne pas contourner SmartScreen ni les politiques de sécurité. Les artefacts de CI sont des candidats non signés, aucune garantie de distribution stable.

**Preuve initiale (24/12/2026, socle V0.4 uniquement) :** les deux jobs du [run 51458868772](https://github.com/LylianMichel/DiskForge/actions/runs/51458868772) ont réussi ; candidats NSIS générés pour [ARM64](https://github.com/LylianMichel/DiskForge/actions/runs/51458868772/artifacts/17716372524) et [x64](https://github.com/LylianMichel/DiskForge/actions/runs/51458868772/artifacts/17714873947), binaires PE vérifiés et SHA-256 produits par la CI. Commit testé : `da318ddf0230a4404f04f9e268a67ec29501ce3e`. Aucun test d'installation, désinstallation ou persistance effectué ; à vérifier notamment #42 sur le build intégré après #37. La version publique V1.0 exige encore #39–44 et l'accord du développeur.

Sources officielles : [Tauri Windows installer](https://v2.tauri.app/distribute/windows-installer/), [Tauri configuration NSIS](https://v2.tauri.app/reference/config/).

### Empreintes du payload NSIS (CLI 2.13.1)

Le premier smoke intégré (run 51471353148) a correctement refusé le SHA-256 du binaire installé : la fiche indiquait l'empreinte du binaire de build restauré après le bundling. Le [code officiel Tauri CLI 2.13.1](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.1/crates/tauri-bundler/src/bundle.rs) confirme que la construction modifie le marqueur de type de paquet pour NSIS, puis remet en place le binaire original.

Pour ce candidat non signé, la preuve sépare désormais l'empreinte brute (`app_sha256`), le SHA-256 attendu du payload NSIS (`nsis_app_sha256`) et celle de l'installateur. Le SHA attendu est dérivé **indépendamment** depuis le binaire de build par l'unique substitution de marqueur documentée, à longueur constante, après contrôle PE et table de certificats vide. Le marqueur absent ou ambigu, une version CLI non revue, une signature inattendue ou un SHA installé différent reste un échec. Aucun SHA attendu n'est obtenu à partir du programme installé. Les tests de dérivation utilisent des en-têtes fictifs sans code exécutable. Cette preuve ne remplace ni signature de distribution ni essai sur une machine propre.
