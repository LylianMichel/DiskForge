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

### Vérification physique complémentaire — 26 décembre, 13 h 36–37 (Europe/Paris)

Recette autorisée sur le portable Windows ARM64 réel. Les versions Git
2.54.0.windows.1, VS Code 1.151.1, Rust/Cargo 1.100.1 stable ARM64 ont
été revérifiées. Node sélectionné par le PATH reste 22.18.0 ; le binaire
Node 22.24.0 compatible et son CLI npm associé 10.9.9 ont été
explicitement sélectionnés et leurs versions réellement exécutées.
**Aucun changement permanent du PATH système** ; utiliser cette sélection
explicite pour la recette, et ne pas supposer que le terminal par défaut
est corrigé. Les outils déjà installés ont été vérifiés opérationnellement,
sans nouvel installateur ni réaudit cryptographique de leur provenance.

PostgreSQL 18.4 : versions de `initdb`, `pg_ctl`, `psql` et `postgres`
vérifiées. Sur un répertoire neuf et synthétique du disque C:, distinct
des données personnelles, `initdb` a initialisé un cluster avec SCRAM.
Le lancement par `pg_ctl` a démarré une instance temporaire non-service,
écoute exclusivement 127.0.0.1 ; le répertoire de données exact et l'adresse
d'écoute ont été contrôlés après démarrage. Aucun service PostgreSQL
existant ni règle de pare-feu n'a été modifié.

| Contrôle SQL | Résultat observé |
|---|---|
| Deux rôles fictifs non administrateurs, lecture de leur propre ligne | 1 + 1 |
| Lecture/écriture croisée | 2 refus |
| Mot de passe erroné | 1 refus |
| Contrôle final d'intégrité des lignes | 2 lignes inchangées |
| Arrêt de l'instance temporaire | QA_STOP_OK ; `pg_ctl status` code 3 (aucun serveur) |
| Nettoyage contrôlé | `postmaster.pid` absent, fichier temporaire de mot de passe supprimé |

Les traces sont synthétiques, sans identité de compte, valeur de secret,
chemin personnel ni sortie de scan. Le modèle a vérifié une instance SQL
locale isolée réelle, et non le service HomeCloud en production, une
connexion LAN/WAN ou la migration HomeCloud complète. L'accès au
gestionnaire de services historique reste non vérifié. La preuve Linux
PostgreSQL 17.12 ci-dessus reste distincte.

### Checklist P29-002 (#315) — preuve de la recette cible

- [x] Consigner versions/OS des outils réellement présents.
- [x] Vérifier le binaire Node 22.24.0 et son npm 10.9.9 par sélection explicite ;
  PATH permanent inchangé et ancien Node par défaut identifié.
- [x] Vérifier l'instance PostgreSQL 18.4 de test, son stockage local dédié
  synthétique et ses deux comptes distincts.
- [x] Vérifier droits, refus, intégrité, arrêt et absence de processus de test.
- [x] GO DEV explicite le 26 décembre à 13 h 37 : fusion de la PR #568 et
  clôture de #315 après vérifications de la PR.

La recette cible est documentée ; fusion et clôture restent distinctes
de cette preuve. Voir aussi [setup HomeCloud](homecloud/setup.md).

## P11-002 (#88) et P14-002 (#137) — complément mutualisé au 27 décembre 2026

Ce relevé complète P07-002 et P29-002, sans remplacer les observations datées
ci-dessus. Même dépôt, mêmes outils et même pipeline : aucun nouvel
installateur, changement permanent de PATH, élévation ou service réseau
n'est requis pour consigner ces preuves. Aucun réaudit de la provenance
cryptographique des exécutables n'a été effectué.

### Outillage commun vérifié

| Outil / cible | Observation et portée |
|---|---|
| OS de développement | Windows 11 ARM64, build 26300 (26/12/2026) |
| Git / éditeur | Git 2.54.0.windows.1 ; VS Code 1.151.1 (26/12/2026) |
| Rust stable / Cargo | 1.100.1 / 1.100.1, cible aarch64-pc-windows-msvc (26/12/2026) |
| Node.js / npm | 22.24.0 / 10.9.9 réellement invoqués par sélection explicite lors de la recette #315. Le PATH du terminal par défaut sélectionnait encore Node 22.18.0 (version inférieure au minimum du lockfile), avec npm 10.9.3 associé. Ne pas considérer le terminal par défaut corrigé. |
| MSVC / Tauri | Compilation Tauri ARM64 réussie en CI sur #86 ; MSVC ARM64 opérationnel lors de la recette native physique du 27/12/2026. |
| WebView2 / SDK / Build Tools | Versions historiques du relevé 23/12 : WebView2 Runtime 159.0.4402.78, SDK Windows 10.0.26100.0 et Visual Studio Build Tools 2026. Pas de nouvelle vérification de leur version dans ce complément. |
| SQLite | Bibliothèque locale `rusqlite` 0.44.0, feature `bundled`, `libsqlite3-sys` 0.41.0 verrouillés ; pas d'installation globale requise. |
| TLS (SyncForge) | `rustls` 0.23.49, `tokio-rustls` 0.26.6 et `rustls-pki-types` 1.16.0 verrouillés ; dépendances optionnelles au périmètre réseau, pas d'activation automatique. |

Sources : [#315 et PR #568](https://github.com/LylianMichel/DiskForge/issues/315),
[CI #568 (Linux et Windows ARM64)](https://github.com/LylianMichel/DiskForge/actions/runs/51949064141),
[CI compilation native/Tauri #86](https://github.com/LylianMichel/DiskForge/actions/runs/52018830451),
[manifeste natif](https://github.com/LylianMichel/DiskForge/blob/cf40fedc46f7c7c318a10fc1cb1ff11a9363f6d6/crates/diskforge-native/Cargo.toml),
[verrou natif](https://github.com/LylianMichel/DiskForge/blob/cf40fedc46f7c7c318a10fc1cb1ff11a9363f6d6/crates/diskforge-native/Cargo.lock),
[manifeste TLS](https://github.com/LylianMichel/DiskForge/blob/cf40fedc46f7c7c318a10fc1cb1ff11a9363f6d6/crates/diskforge-homecloud/Cargo.toml)
et [verrou desktop](https://github.com/LylianMichel/DiskForge/blob/cf40fedc46f7c7c318a10fc1cb1ff11a9363f6d6/src-tauri/Cargo.lock).
Le verrou décrit les dépendances du projet, et non des logiciels installés
globalement sur le poste.

### P11-002 — adaptation FileForge

- [x] Réutiliser l'inventaire et les prérequis communs, sans recréer de dépôt.
- [x] Vérifier SQLite et les scénarios backend sur dossiers et bases fictifs.
  Recette physique du 27/12, Windows ARM64 non élevé, clone
  `b16f8899002b573561cc7bbcc5666517fbf76c9e` :
  navigation 5/5, recherche 3/3, migrations 13/13.
- [x] Complément de recette du 27/12 sur
  `c6df33e994fdbd247c5542723f8d7a1d8398836b` :
  reprise de session, onglets/historique et refus de racine invalide,
  4/4 sur Windows ARM64 et 4/4 sur Windows x64 ; migrations SQLite 15/15
  sur chacune des architectures. Aucun fichier personnel ni accès réseau.
- [ ] Porte transversale DFU-011 (#86) encore ouverte : critères de livraison
  V1.1 non intégralement démontrés, dont parcours et installation propre.
  Validation DEV finale du module et clôture #88 non effectuées.

Sources des recettes : [#86](https://github.com/LylianMichel/DiskForge/issues/86)
et [#106](https://github.com/LylianMichel/DiskForge/issues/106).
Ces tests établissent l'adaptation backend de l'outillage aux fixtures,
pas une validation graphique ou une autorisation d'opération réelle.

### P14-002 — adaptation SyncForge

- [x] Réutiliser l'inventaire commun, SQLite et la bibliothèque TLS verrouillée.
- [x] Recette P14-020 (#158) sur deux processus indépendants Linux en
  boucle locale TCP 127.0.0.1 : TLS 1.3 mutuel, contrôle d'identité,
  empreinte, nonce, expiration et interruption/rejeu. Cinq scénarios
  réellement réussis à chacun des trois passages, CI Linux/Windows ARM64
  2/2. PR #570 fusionnée le 26/12.
- [x] Recette du 27/12 sur `c6df33e994fdbd247c5542723f8d7a1d8398836b`
  : 18/18 sur Windows ARM64 et 18/18 sur Windows x64 (36 validations)
  pour les reçus durables, contrat de reprise, intégrité et refus.
  Seulement des fichiers/dossiers fictifs et processus de test locaux,
  sans trafic réseau ni activation du produit.
- [ ] Validation de deux dossiers de recette entre deux appareils sur
  un même LAN privé : **NOT_RUN**. Deux machines ont exécuté des tests
  indépendants sur des réseaux distincts ; ce n'est pas une preuve LAN.
- [ ] Porte transversale DFU-016 (#135) encore ouverte ; validation DEV
  finale du module et clôture #137 non effectuées.

Sources : [#158](https://github.com/LylianMichel/DiskForge/issues/158),
[CI #570](https://github.com/LylianMichel/DiskForge/actions/runs/51950415323),
[#162](https://github.com/LylianMichel/DiskForge/issues/162),
[#135](https://github.com/LylianMichel/DiskForge/issues/135).
Aucun service réseau lancé pour ce complément, aucun port ouvert,
aucune preuve de transfert LAN, aucun élargissement de droits.

Les objectifs de préparation restent séparés de la validation des jalons.
**#88 et #137 restent ouverts** malgré l'outillage largement vérifié.
Ne pas fermer ces tickets ni publier une release sur la seule base de ce relevé.
