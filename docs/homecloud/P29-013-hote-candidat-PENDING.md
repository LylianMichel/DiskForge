# P29-013 / DFU-031 — Hôte natif HomeCloud candidat (PENDING)

## Périmètre de cette tranche

Le feature Cargo `desktop-host-candidate` de la bibliothèque
`diskforge-homecloud` est optionnel, non sélectionné par Tauri et n'active
pas `loopback-server`. L'adaptateur reste hors IPC : aucune commande
Tauri, aucun port écouté, aucune découverte, aucune nouvelle permission
ou ressource WebView, aucun service, aucun lancement au démarrage ou à
l'ouverture d'un onglet, aucune persistance des identifiants. Le build
desktop ordinaire n'importe pas cette bibliothèque. L'interface HomeCloud
existante reste indisponible. Aucun téléchargement, téléversement,
partage ou modification depuis l'hôte.

Trois pièces réutilisent le client HTTPS et la session existants :

- `windows_login::prompt_loopback_trust` : dialogue natif propriétaire
  préfacteur, champs vides pour un port local (1–65535 strict) et
  l'empreinte SHA-256 indépendante du PEM (64 hexadécimaux). La saisie
  n'est ni une URL ni un droit d'accès ; la sélection native du fichier CA
  doit encore être implémentée. Aucune connexion par ce dialogue seul.
  `NativeTrustInput::select_public_ca` compare le PEM à cette empreinte.
  Le dialogue de confirmation existant est maintenu et le propriétaire
  et la fraîcheur sont contrôlés de nouveau après le dialogue de compte.
- `host_session` : état et réservation Rust, génération interne, un
  seul travail avec possession native de session ; aucun verrou tenu
  sur une attente. L'invalidation du propriétaire efface le catalogue et
  inverse les capacités de retour ; une réponse tardive ne peut pas
  restaurer la session. Une réservation native `Fence` doit vivre
  jusqu'à la fin du callback modal, même si son appel async est annulé :
  elle ne peut pas être remplacée prématurément par une autre connexion.
  La révocation distante incertaine reste signalée même après une nouvelle
  session. Une opération réseau déjà en vol peut avoir atteint le serveur ;
  un effacement local seul ne prouve pas une révocation distante.
- `desktop_host` : adaptateur Rust à `DesktopSession`, consultation
  `list_roots` / `open_root` (révision hex 32 caractères, slot 0–127)
  et `disconnect`. Sous Windows seulement, `connect` ordonne sélection
  et confirmation natives, santé TLS, dialogue de compte, authentification.
  Le trait `NativeDialogs` est un contrat pour le futur dispatcher, pas
  une implémentation Tauri. La projection sérialisable est limitée à
  état/phase/busy/révocation précédente incertaine et page d'explorateur
  (révision et slots opaques, libellés, tailles). Secrets, compte, chemin CA,
  certificat, endpoint, HWND et identifiants serveur ne sont jamais
  sérialisés par cet adaptateur.

## Integration Tauri restante, pas de raccourci

1. Créer une dépendance hôte optionnelle Windows `homecloud-native`,
   feature OFF par défaut, activée uniquement dans une recette candidate.
   Résoudre le Cargo.lock Tauri exact sans retirer de contrôles existants.
2. Implémenter `NativeDialogs` sur le thread propriétaire du
   `WebviewWindow` local principal, avec `run_on_main_thread` +
   `hwnd()` récupéré dans chaque callback. Un `oneshot` renvoie un
   résultat seulement après que le callback a libéré son `Fence`.
   Vérifier cette fence et l'identité de la fenêtre avant et après
   chaque modal ; refuser HWND/opération fourni par le renderer.
   Aucune attente réseau sur ce thread, aucun verrou pendant le modal.
   L'appelant doit invalider la génération au rechargement, destruction
   ou navigation non autorisée ; aucune reconnexion automatique.
3. Sélecteur de CA strictement natif, fichier public local choisi
   explicitement, handle borné 64 Kio+1 avec politique lecture seule
   no-follow, refus UNC/chemins spéciaux/reparse/ambiguïté. Ne transmettre
   ni chemin ni contenu à la WebView. Refuser toute preuve non indépendante
   de l'empreinte ; aucune récupération automatique de CA serveur. Le
   consommateur doit manipuler le buffer avec effacement au mieux,
   aucun chemin ou contenu dans les logs.
4. Enregistrer et tester les cinq commandes nommées
   `homecloud_begin_connect()`, `homecloud_session_snapshot()`,
   `homecloud_list_roots()`, `homecloud_open_root(revision, slot)`,
   `homecloud_disconnect()` uniquement après validation exhaustive de
   leur origine locale et propriétaire injectés. Maintenir le guard
   P07-041, la liste exacte des handlers par feature et les capabilities
   vides. Les arguments libres et l'autorité réseau renderer restent
   interdits. Aucun enregistrement de stub qui simule une connexion.
5. Intégrer le composant de consultation existant au véritable état
   hôte, sans métriques fictives ni UI pour credentials. Tests négatifs
   de reentrance/annulation, HWND/thread/origine, reload, erreurs,
   confiance/CA erronée, page ancienne, révocation/offline, secret et
   isolation de deux comptes. Les essais interactifs ne pourront être
   déclarés réussis qu'après recette Windows dédiée et serveur TLS
   fixture explicitement autorisé, sans accès à des données personnelles.
   Les APIs upload/download P29-015/018 restent une tranche séparée.

## Vérification

Les contrôles CI Linux/Windows existants sont conservés. Une vérification
additionnelle compile/teste le feature candidat (tests unitaires à
transport absent, aucun dialogue interactif), et vérifie que le graphe
n'active pas le serveur. Le build Tauri reste feature-off.

Les tests asynchrones hors connexion couvrent le refus de sélection
opaque invalide, absence de session, forme DTO, busy, confiance refusée,
saut de phases refusé, retrait des sessions après annulation, résultat
authentifié tardif, retour d'un callback natif obsolète, révocation
incertaine persistante et logout confirmé. Aucun service ni connexion
réelle lancés par ces tests.

Le dialogue Win32 est développé à partir des composants natifs existants,
mais son exécution interactive n'est PAS prouvée. La CI ARM64 future
doit compiler le feature candidat et exécuter les tests non interactifs
de confiance, template et réservation. Le dispatch HWND Tauri, le
sélecteur de CA, la gestion d'événements fenêtre et l'activation réelle
restent à construire/valider. Ne pas clôturer P29-013/DFU-031, ni annoncer
HomeCloud opérationnel, ni sélectionner ce feature dans le build livré.
