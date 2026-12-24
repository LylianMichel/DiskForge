# P29-013 (#326) — session native de confiance, tranche lecture seule

Dépend de #194 / #472, complète #335 catalogue et #351 TLS. Ce lot ne
modifie pas le périmètre des tickets ni les permissions. Le desktop
unique n'embarque encore aucune commande d'ouverture HomeCloud ;
la fenêtre/modal et la projection ne sont pas enregistrées dans Tauri.

## Choix de confiance et saisie

Feature Cargo `native-windows-login` OFF par défaut ; limitée à Win32,
réutilise `loopback-client` (TLS1.3, CA explicite, identité SAN IP,
pas de DNS, URL, proxy, redirection, downgrade ou port public).
Le crate Windows utilise la version windows-sys 0.61.2 déjà verrouillée ;
seul un lien de dépendance optionnel est ajouté au lockfile.

1. Un futur hôte Rust de confiance, sur sa thread UI native, fournit un
   port non nul + CA PEM bornée et un SHA-256 attendu vérifié via une
   source indépendante. `SelectedLoopback` refuse l'empreinte différente,
   n'accepte qu'une adresse construite 127.0.0.1:port, aucune chaîne URL.
   Ni ce choix ni les identifiants ne sont des DTO IPC.
2. Le module valide le HWND de la même thread et du même processus,
   parse les CA avec le client existant (aucune connexion), affiche
   un avertissement natif modal présentant port et SHA-256 de la **CA PEM
   complète**, demande comparaison indépendante (Non par défaut) ;
   annulation/refus → aucun contrôle de mot de passe ni réseau.
   Revalidation de la fenêtre, puis capacité Rust typée one-shot :
   `ConfirmedTarget::verify` exige une vraie réponse health sur TLS
   authentifié avant de produire `VerifiedTarget`. Une preuve absente,
   périmée (30 s), ou refus TLS annule le flux **avant** toute saisie
   credential. Le second dialogue revalide même HWND, thread et processus ;
   l'hôte doit invalider la capacité si la fenêtre est détruite/recréée.
3. Boîte Win32 dédiée, sans Credential Manager / CredUI provider /
   SSPI / autofill / stockage. Le choix de CredUI générique a été écarté :
   les fournisseurs OS ne donnent pas une garantie suffisante de non
   remplissage pour un compte applicatif dédié. Deux EDIT standards
   **vides**, ES_PASSWORD masqué, texte borné, aucun accès disque ou
   presse-papier programmatique. Le programme ne préremplit aucune
   valeur et ne lit pas les comptes Windows.
4. Retour dans une valeur Rust one-shot non sérialisable, compte
   `AccountId` et mot de passe en Zeroizing, validation UTF-16 puis
   UTF-8/longueur, booléen de confirmation jamais fourni par le renderer.
   Pas de mot de passe / token dans IPC, argv, URL, log ou fichier de
   configuration. Le client vérifie TLS authentifié avant toute requête
   avec le secret, après une nouvelle validation TLS. Le ticket de
   mot de passe n'est utilisable que pendant 30 s après saisie ; l'hôte
   doit lancer immédiatement l'authentification ou abandonner/détruire
   la valeur (le ticket n'est pas un stockage ni un minuteur d'effacement).
   Les buffers Rust sont explicitement effacés ou zeroized en drop (y
   compris erreurs/cancellation/unwind), les contrôles
   Windows sont vidés + undo reset avant destruction. Pas de garantie
   d'effacement si le processus abort, de toute copie interne OS/TLS,
   ni protection contre un
   malware du même utilisateur/SID, administrateur, processus compromis,
   injection native ou observation de l'écran. Ce n'est pas un bureau
   sécurisé système et ne prétend pas l'être.

Source API officielle :
- [DialogBoxIndirectParamW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-dialogboxindirectparamw)
- [DLGTEMPLATE](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-dlgtemplate)
- [GetDlgItemTextW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getdlgitemtextw)
- [EM_SETLIMITTEXT](https://learn.microsoft.com/en-us/windows/win32/controls/em-setlimittext)

## État volatil de l'explorateur

`DesktopSession` possède `HomeCloudExplorer` et sa session déjà
authentifiée ; pas de second client ni de cache autorisant. Le Rust
projette exclusivement `SessionView` : authenticated (session présente,
pas preuve d'une connexion vivante), readOnly (observation fraîche),
offline, reauthenticationRequired (refus serveur/expiration/révocation
possible, sans affirmer une cause non distinguable), trustRefused,
requestRefused, disconnected ou unconfirmedLogout. Les lignes sont
effacées **avant** chaque attente ou fermeture, aucune reconnexion
automatique sur erreur. Logout perd le bearer local même si la
révocation distante n'est pas confirmée.

`HomeCloudSessionPreview` est une présentation réutilisable non
montée dans l'app. Elle ne contient pas de champ credential, de route
d'authentification, de mock natif ni d'invoke. Seuls les contrôles de
consultation/logout peuvent être branchés ultérieurement par un hôte
validé, et les anciens résultats ne sont pas rendus dans les états
refus/hors ligne. Aucun téléchargement, écriture, NAS/LAN, sauvegarde
ou restauration activé. Pas de modification d'accès Tauri.

## Contrôles et limites

- Nouveau test réel TLS local de la projection : deux comptes fictifs,
  racines observées, snapshots consommés, refus stale sans données,
  logout confirmé, arrêt serveur/état hors ligne aucune reconnexion.
- Trois tests Win32 **non interactifs** : refus cible/CA/HWND invalides,
  décodage borné, structure alignée et deux champs vides dont un masqué,
  expiration, réentrance et drop/unwind de la réservation.
  Ils ne simulent ni ne lancent une fenêtre GUI avec des secrets.
- Étape Windows ARM64 CI dédiée et additive (`cargo check --release`
  et test filtre `windows_login::tests`) ; étape client HTTPS, Linux
  PostgreSQL/TLS, locks/permissions et provenance conservés.

Le parcours complet n'est pas prouvé : pas encore de sélecteur natif
CA + empreinte indépendante, ni enregistrement de commandes/état par
fenêtre. Aucun vrai dialogue Win32 n'a été exécuté dans le cloud. Avant
activation : test interactif Windows ARM64/x64 sur compte jetable et
serveur dédié loopback, contrôle visuel et accessibilité, refus des
annulations, empreinte erronée, fenêtre incorrecte, expiration/logout,
reconnexion uniquement explicite, suppression des projections à la
fermeture, restriction IPC par fenêtre. Pas de GO, pas de diffusion et
aucune connexion NAS/public sans autorisation et validations #351.

### Preuves locales effectivement exécutées

Base cumulative testée : #472 corrigée `f1fef2a7d32213ea50889834994a247adc1f4c10`.
Linux cloud, uniquement fixtures locales, commande :

```sh
CFLAGS=-O0 cargo test --release --locked --offline \
  --manifest-path crates/diskforge-homecloud/Cargo.toml \
  --features loopback-client,loopback-server
```

**62 tests réussis** (55 unitaires, 5 TLS dont la nouvelle projection,
2 CLI ; helper crash ignoré mais réellement exécuté par son test parent).
Rust release, dépendances C non optimisées pour le cloud ; CI standard
reste nécessaire. Le module Win32 est exclu de ce build Linux.
`npm ci --offline`, TypeScript/Vite (2 304 modules), 3/3 tests frontend
HomeCloud (catalogue, aperçu et nouvelle projection) réussis. Aucun
lockfile npm changé.

Un harnais de **vérification de signatures seulement**, non publié,
a compilé le fichier Windows exact et ses tests avec les véritables
bindings windows-sys 0.61.2, la bibliothèque domaine et la cible
aarch64-pc-windows-msvc ; les trois types d'authentification Rust
adjacents étaient représentés par leurs seules signatures, sans réseau.
Ce contrôle n'est ni la compilation intégrale du client TLS/SQLite sur
Windows ni une exécution de tests Windows. Les interfaces Win32 et le
type de callback compilent, mais seule la CI Windows complète valide
l'ensemble intégré. Le dialogue réel et le parcours utilisateur restent
PENDING.

### Revue complémentaire de la frontière Win32

- Template uniquement construit à partir de constantes et chaînes statiques
  (aucune longueur externe non bornée), stockage u32 aligné, durée de vie
  jusqu'au retour synchrone de DialogBoxIndirectParamW. Aucun pointeur de
  contexte via lParam. Vérification HWND/processus/thread avant trust et
  avant login natif, contrôle hors renderer.
- Lecture des EDIT dans deux tableaux UTF-16 Zeroizing fixes ; longueur
  positive strictement bornée, copie de longueur exacte, présence du NUL
  final et rejet du NUL interne. Décodage Unicode directement dans une
  allocation Zeroizing, en cas d'erreur également. La CA sélectionnée est
  Zeroizing (une mauvaise sélection pourrait contenir une clé).
- Réservation de la boîte via RAII thread-local ; refus de réentrance, aucune
  déréférence du message natif, `try_with`/`try_borrow_mut` en callback et
  catch_unwind pour ne pas propager un unwind Rust au travers du FFI.
  Nettoyage local après fermeture/erreur/unwind, contrôle Windows vidé et
  undo reset best effort. Limite panic=abort et copies OS inchangée.
- Health réel TLS obligatoire **avant** ouverture du dialogue credential,
  puis login authentifié via client existant. Capacité éphémère liée à la
  fenêtre/thread, aucune URL, token, booléen renderer ni clé IPC. Gating
  d'une session par fenêtre, cancellation/fermeture pendant les étapes
  asynchrones et validation interaction Windows réelle restent obligatoires.
  Pas d'assertion de sécurité contre les processus du même utilisateur.

La réexécution des trois tests non interactifs et le typecheck intégré
Windows sont exigés par une étape CI qui conserve l'ancienne étape client
et vérifie aussi la présence des trois tests (aucun succès zéro test).
Les 62 tests Linux + 3 UI initiaux restent applicables au contrôleur/
projection non modifiés ; le renforcement concerne uniquement le module
Win32, non compilé/exécuté dans ces tests Linux.

Après récupération du cloud, l'arbre source initial est reproduit
bit pour bit (`2db9b1e39e21369a302177e205bd6828b6c57c07`) et conservé
en objet GitHub. Le typecheck de signatures ARM64 a été réexécuté sur
le module Win32 **renforcé et les trois tests**, résultat réussi, avec
les mêmes limites du harnais. Le socle cumulé final #477 conserve ses
fixtures Windows NTFS/ADS/reopen et le manifeste inclut sa dépendance
de test windows-sys ainsi que la nouvelle dépendance runtime optionnelle
désactivée par défaut ; le lockfile de ce socle est identique.
