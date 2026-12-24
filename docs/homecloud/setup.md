# Préparation commune HomeCloud — P29-002 (#315)

Réutiliser le dépôt, Rust/Cargo, React/TypeScript, Tauri et installer DiskForge
existants (#2, #88, #137). Pas d'installation de deuxième desktop. L'édition
et les tests du socle ne démarrent aucun serveur ni base de données.

## Relevé réel du cloud sur copie isolée (24/12/2026)

| Outil | Version / statut |
|---|---|
| OS | Linux x86_64 |
| Git | 2.56.1 |
| rustc | 1.100.1, x86_64-unknown-linux-gnu |
| Cargo | 1.100.1 |
| rustfmt | 1.11.0-stable |
| Node.js | 24.24.0 |
| npm | 11.21.3 |
| PostgreSQL / client psql | non trouvés dans PATH ; non installés |
| VS Code (code) | non trouvé dans PATH ; éditeur non requis pour CLI |

Commandes réellement utilisées : `uname -sm`, `git --version`,
`rustc -Vv`, `cargo -V`, `rustfmt --version`, `node --version`,
`npm --version`, `command -v psql`, `command -v postgres`,
`command -v code`. Cache Rust existant, tests et build offline uniquement.

## DEV PENDING

Sur Windows cible, vérifier ces versions et l'architecture native
(ARM64/x64), Visual Studio C++ Build Tools, SDK et WebView2 selon
[installation Tauri 2](https://v2.tauri.app/start/prerequisites/).
Installer uniquement les outils retenus depuis [Git](https://git-scm.com/downloads),
[Rust](https://rustup.rs/), [Node.js](https://nodejs.org/en/download),
[VS Code](https://code.visualstudio.com/download) et, après le choix
d'architecture, [PostgreSQL](https://www.postgresql.org/download/) /
[psql](https://www.postgresql.org/docs/current/app-psql.html).
Le socle n'a pas besoin de PostgreSQL, mais le serveur réel devra choisir
et valider son stockage et sa DB, les migrations et les droits. Ne jamais
inventer une version de PostgreSQL ni marquer ce prérequis installé.

Prévoir ensuite une VM/sandbox de test dédiée à données fictives, un
répertoire neuf, deux comptes test distincts, accès LAN explicitement
approuvé, aucun port public ni compte réel. Ne pas exécuter de script
d'installation ici ; vérifier outils et permissions avec DEV, confirmer choix
de stack et consigner résultats avant gate P29-009.
