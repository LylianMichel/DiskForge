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
5. Pour le frontend, utiliser Node.js LTS et npm ; consulter les contraintes moteur du lockfile (voir le relevé CI ci-dessous) ; l'architecture native ARM64 est préférable si un module natif l'exige.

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

## Vérification de l'outillage en CI — 25 décembre 2026

Référence publique : [CI Windows ARM64 et Linux du candidat #532](https://github.com/LylianMichel/DiskForge/actions/runs/51852592661), checkout `1b2171485399046ace6192d899d162e9c704490f` (intégré sur dev via #532).

| Outil / cible | Version ou résultat réellement observé en CI |
|---|---|
| OS | Image GitHub Windows 11 / Visual Studio 2026 ARM64 |
| Git | 2.56.1.windows.2 |
| Rust stable / Cargo | 1.101.0, cible aarch64-pc-windows-msvc |
| Node LTS / npm | 22.24.0 / 10.9.9 |
| MSVC / SDK et Tauri | Compilation native ARM64 réussie, sans modifier les prérequis CI |
| SQLite | `rusqlite` avec `bundled`, tests de persistance sur fichiers fictifs réussis ; pas de serveur SQL requis |
| Installation / GUI | [NSIS ARM64 et x64](https://github.com/LylianMichel/DiskForge/actions/runs/51852592651) : lancement, fermeture, désinstallation et réinstallation réussis ; runner prééquipé, pas Windows vierge |

Le lockfile Node exige au minimum 22.22.2 pour jsdom sur la branche 22 (ou 24.15.0 sur la branche 24). Ne pas masquer les avertissements EBADENGINE ; vérifier la version effectivement sélectionnée par le terminal. Ce relevé CI actualise la compatibilité commune, sans remplacer la validation indépendante du poste DEV ni autoriser un scan réel. Aucun inventaire privé du poste n'est publié.

## Reste à valider (relevé historique du 23 décembre, non substitut au contrôle du poste)

- [x] Git, éditeur, Rust stable/Cargo, Node/npm et WebView2 présents.
- [x] Build Tools 2026 et SDK Windows installés.
- [ ] Ajouter et vérifier le composant MSVC ARM64/ARM64EC.
- [ ] Compiler puis lancer le squelette Tauri sur Windows ARM64.
- [ ] Valider les outils et le scénario de test avant de clôturer P07-002.

Aucune clé, donnée personnelle ni résultat de scan réel n'est versionné. Aucune suppression de fichiers utilisateur n'est requise pour le setup.

## P29-002 — HomeCloud : relevé cible du 26 décembre 2026 à 12 h 17 (Europe/Paris)

Relevé de versions en lecture seule sur le poste de développement Windows
ARM64 ; aucune installation ni modification de PATH, aucun serveur démarré.
Les chemins du poste, comptes et secrets ne sont pas consignés.

| Outil | Observation sur la cible |
|---|---|
| OS | Windows ARM64, build 26300 |
| Git | 2.54.0.windows.1 |
| Visual Studio Code | 1.151.1 |
| Rust stable / Cargo | 1.100.1 / 1.100.1 ; toolchain stable-aarch64-pc-windows-msvc |
| Node.js sélectionné par le PATH | 22.18.0 : inférieur au minimum 22.22.2 du lockfile |
| Autres exécutables Node.js présents | 22.24.0 et 24.24.0, versions constatées ; sélection dans un nouveau terminal non validée |
| npm sélectionné | 10.9.3 ; association à l'autre Node.js non vérifiée |
| PostgreSQL / client SQL | `psql`, `postgres`, `pg_ctl` 18.4 : versions constatées |
| Service PostgreSQL local | Inconnu : accès en lecture au gestionnaire de services refusé sans privilèges ; absence de preuve de fonctionnement |

La provenance des exécutables n'a pas été réauditée lors de ce relevé.
Avant de reprendre les tests frontend, vérifier que le terminal sélectionne
une version compatible existante et son npm (`node --version`, `npm --version`).
Ne pas masquer EBADENGINE. Le contrôle n'autorise ni changement du PATH,
ni exécution de serveur, ni élévation de privilèges.

### Preuve séparée sur runner Linux

Le [run 51937746957](https://github.com/LylianMichel/DiskForge/actions/runs/51937746957)
sur le commit dev `76e744e3008dba4eee9f51b0fcbfd504f0a3487f`
est vert (Linux et Windows ARM64). Le [job Linux 160581089881](https://github.com/LylianMichel/DiskForge/actions/runs/51937746957/job/160581089881)
a réellement utilisé l'image PostgreSQL 17.12 éphémère, épinglée à son digest,
et réussi `postgres_metadata::tests::actual_postgres_fixture_migrations_credentials_acl_and_concurrent_quota`.
Cette preuve de migrations, authentification/ACL de comptes fictifs et
quotas concurrents sur runner est distincte de PostgreSQL 18.4 installé sur le poste.
Elle n'atteste ni serveur actif sur le poste, ni accès local, ni serveur de production.

### Checklist restant à valider pour #315

- [x] Consigner les versions/OS réels des outils installés.
- [ ] Confirmer dans le terminal de travail la sélection Node.js/npm compatibles.
- [ ] Confirmer la provenance des outils retenus et, uniquement après accord DEV,
  le fonctionnement d'une instance PostgreSQL de test locale.
- [ ] Choisir et vérifier un stockage neuf dédié, isolé des données personnelles.
- [ ] Vérifier deux comptes fictifs distincts et leurs accès dans cet environnement
  autorisé, sans exposer de serveur à un réseau.
- [ ] Consigner le GO DEV et les preuves de la cible.

Le ticket #315 demeure ouvert ; voir également [setup HomeCloud](homecloud/setup.md).
