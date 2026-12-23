# P07-002 — Installation et vérification des outils

## Machine de développement

- Windows 11 ARM64 (build 26300).
- Objectif : développer DiskForge avec Rust stable, Tauri 2, React/TypeScript et SQLite.
- Prérequis officiels : https://v2.tauri.app/start/prerequisites/

## Inventaire vérifié le 23 décembre 2026

| Outil | Version / état |
|---|---|
| Git | 2.54.0.windows.1 |
| Visual Studio Code | 1.151.1 ARM64 |
| Rust | 1.100.1, stable |
| Cargo | 1.100.1 |
| Rustup | 1.29.4 |
| Cible Rust | aarch64-pc-windows-msvc |
| Node.js | 22.18.0 (x64 sous émulation) |
| npm | 10.9.3 |
| WebView2 Runtime | 159.0.4402.78 |
| Visual Studio Build Tools 2026 | 18.13.12514.329, installation complète détectée |
| MSVC | 14.52.37025 présent ; compilateur ARM64 non détecté |
| SDK Windows | 10.0.26100.0 |
| SQLite | Bibliothèque locale à intégrer ultérieurement ; aucune installation globale requise |

Rustup a ajouté le dossier Cargo au PATH utilisateur. Redémarrer le terminal si les commandes ne sont pas reconnues.

## Installation des prérequis

1. Installer Git et VS Code si absents, depuis leurs sites officiels.
2. Installer Rustup ARM64 (https://rust-lang.org/tools/install/), sélectionner stable et la cible aarch64-pc-windows-msvc.
3. Dans Visual Studio Installer, sélectionner Développement Desktop en C++, MSVC ARM64/ARM64EC et le SDK Windows 11.
4. Redémarrer le terminal.
5. Pour le frontend, utiliser Node.js LTS et npm ; la version actuelle de Node fonctionne, l'architecture native ARM64 est préférable si un module natif l'exige.

## Vérifications

```powershell
git --version
code --version
rustc -Vv
cargo --version
rustup show
node -v
npm -v
```

Les versions ci-dessus ont réellement été vérifiées. Le mini-exercice et le squelette Tauri seront vérifiés dans les tickets suivants, uniquement avec des fichiers fictifs.

## Reste à valider

- [x] Git, éditeur, Rust stable/Cargo, Node/npm et WebView2 présents.
- [x] Build Tools 2026 et SDK Windows installés.
- [ ] Ajouter et vérifier le composant MSVC ARM64/ARM64EC.
- [ ] Compiler puis lancer le squelette Tauri sur Windows ARM64.
- [ ] Valider les outils et le scénario de test avant de clôturer P07-002.

Aucune clé, donnée personnelle ni résultat de scan réel n'est versionné. Aucune suppression de fichiers utilisateur n'est requise pour le setup.
