# P29-013 / DFU-031 — Dispatcher Tauri Windows candidat (PENDING)

Cette tranche complète les contrats candidats #494 et la lecture CA
handle-based #495. Elle ne représente pas encore une fonctionnalité
utilisable par le public.

## Deux barrières

- Feature hôte Cargo `homecloud-native` optionnel Windows uniquement :
  `default = []`. Cinq commandes déclarées/enregistrées seulement avec
  `cfg(all(windows, feature = "homecloud-native"))`. Aucune dépendance
  HomeCloud dans le graphe desktop ordinaire ; graphe candidat client
  TLS, sans feature serveur. CSP, capabilities vides, code frontend et
  build release ordinaire inchangés.
- Même binaire feature-on : `HOST_RUNTIME_ALLOWED = false` dans le
  dispatcher. La tentative de connexion échoue avant tout dialogue ou
  requête TLS. Le code de la chaîne native doit être compilé/testé sans
  basculer cette barrière. Un essai GUI distinct, explicitement autorisé
  sur environnement et données fixtures, sera nécessaire pour la revoir.
  Pas de serveur démarré, compte créé, CA installée, fichier utilisateur
  lu ou appel réseau HomeCloud exécuté pendant cette livraison.

## Flux natif et propriété de fenêtre

`src-tauri/src/services/homecloud_host.rs` utilise le gestionnaire
Tauri et le `DesktopHost` candidat. Le handler accepte uniquement
une WebviewWindow principale injectée par Tauri, et vérifie l'origine
locale exacte (protocole interne Tauri Windows ou localhost:1420
uniquement en développement compilé debug). Aucun URL, HWND, compte,
mot de passe, certificat ni chemin n'est un argument d'IPC.

Sur événement de début/fin de chargement, navigation/reload ou fermeture,
le gestionnaire invalide la génération native, efface le catalogue et
retire le droit de présenter la session. Une nouvelle page n'est prête
qu'après chargement terminé d'origine locale et invalidation réussie.
Aucun redémarrage de connexion automatique. L'invalidation conserve
les barrières des callbacks modaux encore en cours.

Les callbacks de dialogue utilisent `WebviewWindow::run_on_main_thread`
et récupèrent le HWND auprès de Tauri exclusivement dans la closure ;
PID/thread propriétaire, origine/état de fenêtre et fence sont vérifiés
avant/après le modal. Le résultat Rust et la reservation fence passent
par un oneshot, jamais le HWND. Un callback dont l'appelant a disparu
conserve la fence jusqu'à sa sortie ; aucune autre fenêtre modale ne
peut se superposer par cette voie. Aucune attente réseau sur ce thread.

L'enchaînement prévu (barrière runtime encore fermée) :

1. Obtenir le port loopback et l'empreinte SHA-256 indépendante via le
   dialogue propriétaire natif. Aucun hash autodérivé du même PEM.
2. Sélection native propriétaire d'un fichier CA public via
   `GetOpenFileNameW` : un seul fichier, aucun ajout volontaire aux
   récents, pas de déréférencement de raccourcis auprès du sélecteur.
   Les drapeaux du dialogue ne sont pas une preuve de sécurité de chemin.
3. Worker Rust : lecteur CA no-follow/NTFS, borné, buffer zéroïsé
   (module dédié #495), aucun chemin renvoyé ni diagnostic brut. Transfert
   de l'allocation dans `NativeTrustInput::select_public_ca`; empreinte
   dépareillée, format autre que certificat, lecteur non sûr ou erreur
   refusent l'opération sans fallback.
4. Retour thread propriétaire pour confirmation native explicite,
   puis vérification TLS loopback existante, prompt natif de compte
   dédié et authentification. Aucun secret WebView ; aucun envoi avant
   consentement et santé TLS vérifiée.

## Surface IPC strictement bornée

`homecloud_session_snapshot()` rend la projection native
(`phase`, `busy`, `status`, `page`, `priorRevocationUnconfirmed`,
`epoch`). L'epoch hexadécimal local de 16 caractères est un jeton
d'observation, non un secret, non un bearer, non une autorisation.
Chaque opération et chaque invalidation le fait avancer ; un appel
mis en file depuis un document ou une opération ancienne ne peut
pas être appliqué à une session nouvellement authentifiée.

- `homecloud_begin_connect(epoch)` — action manuelle future, refusée
  par la barrière runtime de ce candidat ;
- `homecloud_list_roots(epoch)` — consultation native ;
- `homecloud_open_root(epoch, revision, slot)` — la révision 128 bits
  de la page et le slot borné déjà existants, jamais un identifiant
  serveur ou chemin ;
- `homecloud_disconnect(epoch)` — déconnexion native, succès 204
  distinct d'une révocation distante incertaine.

Toutes les erreurs IPC sont des messages statiques ; toutes les
vérifications et la séance restent côté Rust. Après appel async, la
projection rendue atomiquement par la réservation est comparée à
l'epoch courant de la fenêtre ; les retours périmés sont refusés.

## Vérification et gates

P07-041 vérifie les cinq signatures exactes et la condition Windows
feature-on de chacune, liste unique sans doublon et tous les anciens
handlers, dépendance optionnelle, feature OFF et barrière runtime
fermée. Tests purs d'origine et lifecycle, tests d'epoch/ancienne
session et réservation native dans la bibliothèque. Le CI conserve
la compilation Tauri et tous les tests ordinaires, ajoute un check
Tauri feature-on Windows ARM64 et des tests unitaires non interactifs
des frontières de fenêtre ; le release livré reste feature-off.

Le lecteur de CA utilisé est exactement celui de #495 validé en CI
Windows ARM64 réelle sur fixtures NTFS (3/3 tests dont refus hardlink,
ADS et reparse ancêtre/final), non un lecteur parallèle. La chaîne Tauri
le compile avec la barrière runtime fermée ; le résultat d'erreur est
projeté vers un état statique. Aucun essai GUI ou TLS depuis Tauri n'est
déduit de la validation de ce lecteur seul.

Les tests purs ne sont pas une recette WebView/Win32 interactive.
Reste à valider sur un environnement Windows isolé : vrai événement
de chargement Tauri, reentrance/focus/HWND des modaux, sélection CA et
empreinte indépendante, annulation à chaque étape, deux comptes
fixtures isolés, révocation/offline, zeroisation au mieux, absence de
retours périmés. Une ouverture contrôlée de la barrière runtime doit
faire l'objet d'une décision et d'une build de recette distinctes.

Ne pas clôturer #326/#194 sur cette tranche. Aucun service LAN, partage,
upload, download, mise en production ou connexion autonome activé.
