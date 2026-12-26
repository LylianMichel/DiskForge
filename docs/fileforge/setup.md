# P11-002 (#88) — Vérifier l'environnement FileForge

**Préparation, validation DEV en attente.** Réutilise strictement [setup DiskForge](../setup.md) et [P07-002](https://github.com/LylianMichel/DiskForge/issues/2). Pas d'installation de nouvel environnement, projet npm, workspace Tauri ni SQLite global. L'objectif #87 et la porte #86 doivent être vérifiés avant intégration.

## Outils communs

| Outil | Source officielle / usage |
|---|---|
| Git | [git-scm.com](https://git-scm.com/) |
| VS Code (ou éditeur déjà retenu) | [code.visualstudio.com](https://code.visualstudio.com/) |
| Rust stable / Cargo | [rustup officiel](https://rust-lang.org/tools/install/) |
| Node LTS + npm | [nodejs.org](https://nodejs.org/en/download/) ; respecter versions moteur du lockfile et lane CI, ne pas réutiliser un Node trop ancien |
| Tauri 2 / MSVC / Windows SDK / WebView2 | [prérequis Tauri](https://v2.tauri.app/start/prerequisites/) ; cible ARM64 / x64 selon machine |
| SQLite | Bibliothèque rusqlite intégrée avec feature bundled, pas de service ni installation système |

## Relevé cloud réel (Linux x86_64, non substitut au poste Windows)

| Outil | Version constatée |
|---|---|
| Git | 2.56.1 |
| rustc stable | 1.100.1, x86_64-unknown-linux-gnu |
| Cargo | 1.100.1 |
| Node | v24.24.0 |
| npm | 11.21.3 |
| VS Code | non détecté sur ce cloud |
| SQLite / MSVC / WebView2 natifs | ne pas extrapoler à partir de Linux ; rust crate bundled déjà présente dans le dépôt |

La CI Windows S5–S7 du candidat #212 au SHA 0a12c731 a validé x64 et ARM64. L'outillage commun a été revérifié le 25 décembre sur le candidat #532, avec les versions et résultats détaillés dans [setup commun](../setup.md#vérification-de-loutillage-en-ci--25-décembre-2026). Les tests FileForge et SQLite sont inclus dans la CI ; ce relevé ne remplace pas l'attestation du poste DEV.

## Terminal PowerShell existant

Depuis la racine du dépôt DiskForge déjà cloné (aucun nouveau git init). Vérifier sans écrire de fichiers :

```powershell
git status --short --branch
git --version
code --version
rustc -Vv
cargo --version
rustup show
node -v
npm -v
node -p "process.arch"
[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
where.exe node
where.exe rustc
where.exe cl.exe
where.exe rc.exe
```

Sur Windows ARM64, Rust attendu `aarch64-pc-windows-msvc`, Visual Studio Build Tools avec MSVC ARM64/ARM64EC et SDK ; sur x64, cible `x86_64-pc-windows-msvc`. Un terminal standard peut ne pas avoir cl.exe/rc.exe dans PATH : ouvrir Developer PowerShell configuré selon l'architecture, sans installer à l'aveugle. Voir la page Tauri officielle. Vérifier le chemin du Node réellement lancé ; un Node adéquat installé ailleurs ne corrige pas un ancien Node dans PATH.

Après validation du checkout et autorisation habituelle de compilation, réutiliser les commandes communes :

```powershell
npm ci
npm run build
npm run test:frontend
cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml
npm run tauri dev
```

Le dernier démarre l'app native existante ; `npm run dev` affiche uniquement la démo web. Ne pas ouvrir de dossier réel dans cette préparation : uniquement fixtures créées pour le test et accès explicitement choisi.

## Diagnostic

- Rust/Cargo introuvable : vérifier installation rustup officielle, PATH et nouveau terminal.
- EBADENGINE : vérifier `where.exe node` et version exigée par les dépendances verrouillées ; ne pas masquer l'avertissement.
- Linker/rc.exe absent : vérifier développeur PowerShell, MSVC et SDK de l'architecture native. Ne pas modifier/supprimer d'autres toolchains sans accord.
- SQLite : intégré au compilateur Rust ; ne pas démarrer un serveur SQL.
- Dépendances réseau indisponibles : conserver lockfiles, expliquer blocage ; ne pas remplacer de registre à l'aveugle.
- Espace disque insuffisant : relever les sorties `target` et cache sans suppression automatique.

## Validation du poste (à remplir par DEV)

| OS / architecture | Git / éditeur | Rust / Cargo | Node / npm | MSVC / SDK / WebView2 | Build / lancement |
|---|---|---|---|---|---|
| EN ATTENTE | EN ATTENTE | EN ATTENTE | EN ATTENTE | EN ATTENTE | EN ATTENTE |

DEV choisit les installations strictement nécessaires et confirme les versions réelles. Le relevé public ci-dessus est celui des runners, et non un inventaire privé du poste. La validation du poste est consignée séparément avant clôture.
