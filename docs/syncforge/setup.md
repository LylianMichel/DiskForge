# P14-002 (#137) — Vérifier l'environnement SyncForge

**Préparation uniquement, validation DEV PENDING.** Réutilise les setups [DiskForge](../setup.md) et [FileForge](../fileforge/setup.md) (S9 #88, commit 8e5cfd592dcf2e395d89823a1f98e948a8a3b1e6), sans recréer dépôt, outil, pipeline ni installateur. Le gate FileForge #135, l'objectif #136 et le gate frontières #145 restent en attente.

## Outils communs

| Outil | Source officielle / usage |
|---|---|
| Git | [git-scm.com](https://git-scm.com/) |
| Éditeur existant (VS Code si retenu) | [code.visualstudio.com](https://code.visualstudio.com/) |
| Rust stable / Cargo | [rustup officiel](https://rust-lang.org/tools/install/) |
| Node LTS / npm | [nodejs.org](https://nodejs.org/en/download/), versions compatibles lockfile et CI |
| Tauri 2, MSVC, SDK, WebView2 | [prérequis Tauri](https://v2.tauri.app/start/prerequisites/), architecture native Windows ARM64 ou x64 |
| SQLite | Bibliothèque rusqlite bundled existante, pas de serveur ni SQLite global |
| TLS reconnu | **Choix/version/licence à valider #143/#158** ; examiner documentation officielle d'une bibliothèque reconnue et son modèle de sécurité. Ni téléchargement, paquet additionnel, certificats, clés, ni implémentation TLS maison ici. |

Relevé réalisé dans le cloud Linux x86_64 pour cette préparation : Git 2.56.1, Rust 1.100.1, Cargo 1.100.1, rustup 1.29.4, Node 24.24.0, npm 11.21.3 ; VS Code non détecté. Ce relevé n'est pas celui des futures deux machines LAN. MSVC, SDK, WebView2 et runtime ARM64/x64 doivent être vérifiés sur les cibles autorisées. La CI #212 concerne la baseline S5–S7 et ne prouve pas SyncForge.

## Vérification du poste (uniquement par DEV autorisé, pas maintenant)

Depuis le dépôt DiskForge existant, commandes de lecture :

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

En cas d'erreur de PATH : ouvrir un terminal développeur adapté à l'architecture et vérifier le binaire réellement choisi ; ne pas désinstaller une toolchain ni supprimer des données. Node et Cargo doivent respecter les dépendances verrouillées. Si les prérequis manquent, installer uniquement ceux approuvés depuis les sources officielles, après accord DEV. Ne pas lancer `npm run tauri dev` ni installer quoi que ce soit pour la présente préparation.

## Préparer le scénario de test sans réseau

- Deux dossiers A/B **conceptuels**, 3 identifiants et versions artificiels définis par #136. Le mini-exercice #139 est autonome en mémoire, aucun dossier physique ni appareil requis maintenant.
- Deux machines/VM de test A/B seront sélectionnées ultérieurement par DEV, distinctes et isolées, avec compte standard et dossiers fictifs sous contrôle. Documenter architecture, versions, consentement par paire, espace et politique. Aucun nom/IP de machine réelle à enregistrer.
- Phase réelle uniquement après contrat #145 validé puis proto #157, autorisations/TLS #163 et recette autorisée correspondante. Aucun scan réseau, ping, port ouvert, partage SMB, appairage, NAT, daemon, certificat/key ou modification du pare-feu dans S15.
- Prévoir une bibliothèque TLS reconnue (candidats à examiner dans #143), revue licence/version, appairage bilatéral et erreurs/révocation. TLS n'autorise pas un dossier ; politique send/receive indépendante. Ne pas désactiver la validation certificat.
- Utiliser uniquement paramètres fictifs et comptes de test, pas de données utilisateur ou secret commité. Les chemins éventuels de fixtures locales seront isolés et ignorés par Git.

## Tableau à remplir plus tard par DEV

| Cible | OS/arch | Git, éditeur | Rust/Cargo | Node/npm | SDK/MSVC/WebView2 | TLS retenu + version/validation | Autorisation |
|---|---|---|---|---|---|---|---|
| Appareil fictif A | PENDING | PENDING | PENDING | PENDING | PENDING | PENDING | PENDING |
| Appareil fictif B | PENDING | PENDING | PENDING | PENDING | PENDING | PENDING | PENDING |

**Aucun outil/machine LAN installé, démarré ou audité ici.** Aucune connexion réseau, aucune donnée réelle. Gate #135/#145 non ouvert.
