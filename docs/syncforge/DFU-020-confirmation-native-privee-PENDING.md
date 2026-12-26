# DFU-020 / #163 — frontière locale de confirmation candidate

État **NO-GO** pour activation du transport, publication depuis TLS, et clôture de #163.
Cette préparation ajoute un module Rust privé non appelé par le produit. Aucun
IPC, entrée du WebView, service, changement de règle réseau, stockage réel,
installation, ni changement aux gardes `HOST_RUNTIME_ALLOWED` / #581.
Deux fonctionnalités de la dépendance Windows déjà verrouillée sont nécessaires
aux bindings SDK : `Win32_UI_Shell_Common` et
`Win32_UI_WindowsAndMessaging`. Aucun paquet/version/lockfile nouveau.

## Propriétaire local et capacité

1. Sur le thread UI Windows du futur host, `begin_owner` doit recevoir le HWND
   provenant de Tauri et la **véritable** génération du document/owner
   (pas d'argument invoke). Le même PID et TID, la visibilité et le premier
   plan doivent être observés, sans forcer le focus. Ce module n'est pas
   encore raccordé au lifecycle de Tauri et **ne prouve pas** cette origine.
2. Contexte privé de tentative : nonce, empreintes des deux appareils
   distinctes, portée, source/version, digest de plan (géométrie par blocs),
   digest entier indépendant, digest du nom local, taille, quota et epoch de
   révocation. Limite 127 blocs de 64 KiB, aucune autorité issue du réseau,
   du journal, d'un booléen ni d'une simple chaîne de chemin. Une tentative
   locale expire au plus tard après 120 secondes.
3. Réserver `Choosing` **avant** le modal empêche une deuxième sélection
   sur cette tentative. Le sélecteur Windows `SHBrowseForFolderW` est privé,
   en STA (échec hors STA), sans bouton de création ni valeur fournie par
   le WebView. Seul un dossier existant issu du sélecteur est considéré.
   Le shell peut afficher ses espaces de noms ; aucun UNC/alias/périphérique
   ni chemin hors NTFS local ne peut être retenu.
4. Refuser les chemins ambigus, les contrôles Unicode, ADS, noms DOS/short
   alias, liens/reparse dans chaque composant et dossiers système selon
   l'adaptateur existant. Ouvrir le dossier par handle non suivi, conserver
   ce handle et le couple volume/index, recontrôler l'identité et l'espace,
   exiger un dossier vide et un nom cible non existant. Aucun fichier créé.
5. Afficher le chemin complet borné (refuser plutôt que tronquer), source,
   version, SHA-256, taille/quota, empreintes et absence de remplacement
   dans `MessageBoxW` natif, défaut NON. Réobserver HWND, thread, process,
   premier plan, phase, contexte et racine après retour du modal. Seul
   IDYES et les contrôles réunis peuvent créer `NativeConfirmedRoot`,
   non clonable, non sérialisable, **privé**, conservant le handle.
   Annulation, échec, perte du contexte ou drop révoquent cette tentative.
   Aucune méthode de publication ou d'écriture sur cette capacité.

## Barrière de publication locale, non distribuée

```
Preparing -> Choosing -> Selected -> Confirmed -> Staging -> Finalizing
       |          |          |           |            |           |
       +----------+----------+-----------+------------+-----------+-> Revoked
                                                               |
                      vérification indépendante + journal durable
                                                               |
                               verrou (sans I/O) -> Publishing
                                                         |
                                           Committed ou Uncertain
```

La même mutex privée sérialise la révocation/annulation locale et l'entrée
`Publishing`, sans modal, réseau, hachage ou I/O sous verrou. Révocation
acceptée avant la barrière exclut toute entrée ultérieure. Après la barrière,
`TooLate` ne promet ni arrêt du noyau ni rollback. Le permis de publication
non clonable abandonné marque `Uncertain`. La réussite exige le retour
réel du non-remplacement natif **et** le journal durable.

La barrière n'est pas raccordée à la publication de production existante.
Un test uniquement de composition emploie le journal et la publication
existants sur un dossier synthétique : refus avant la barrière (part
vérifié, aucun nom final), refus d'annulation après la barrière avec
publication confirmée, et collision tardive conservant le part et le
fichier indépendant. Le Linux de fixture utilise son lien exclusif,
pas un nouveau publisher Linux.

## Recettes à exécuter

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml owner_confirmation
```

Les tests privés sans UI contrôlent exactitude de tous les champs, refus
avant/après phases, choix réentrant, mutex empoisonnée, expiration, abandon,
et 64 courses réelles sur deux threads. Windows : HWND nul rejeté sans
modal, racine NTFS vide/no-follow observée (ce n'est pas un consentement),
nom différent/fichier existant, racine substituée ou verrouillée, alias
textuels et vraie jonction créée uniquement dans la fixture. La composition
journalisée réutilise le worker réel. La réussite du SHA exact sera
consignée après CI ; pas de claim anticipé de preuve Windows.

## Restent obligatoires avant intégration/réseau

- Raccorder le vrai owner lifecycle Tauri (origin/document/HWND/generation)
  au même verrou, y compris navigation, remplacement de fenêtre, fermeture,
  suspension, révocation locale et invalidation pendant la pompe du modal.
  HWND + PID/TID seuls ne suffisent pas à exclure la réutilisation d'un HWND.
  Recette interactive sur session Windows dédiée : annulation du sélecteur,
  refus et acceptation du modal, perte du focus, stale owner, fermeture et
  deuxième tentative. Aucun test GUI interactif ici.
- Revoir le lien privé entre `VerifiedReceive` #581 et le moteur natif :
  #581 révoque sa grant RAII à la fin ; il est interdit de la prolonger
  silencieusement. Il faut une nouvelle autorisation vivante et indépendante
  adaptée au même couple appareils/portée/plan/owner et à l'epoch au moment
  du commit. Le digest source doit venir d'une preuve distincte. Un journal
  ou une preuve de transport ne donne jamais une autorité de publication.
- Stabiliser la chaîne des ancêtres jusqu'au commit et prouver le handle
  destination/part exact (reparse, renommage concurrent, ADS, droits et
  volume). La réouverture et comparaison d'identité seules sont une
  observation, **pas** une preuve de toutes les races jusqu'à la publication.
  Vérifier la capacité, re-hasher, fsync, journal et absence du nom juste
  avant la barrière, publier atomiquement sans remplacement. Toute incertitude
  est conservée pour revue humaine, aucun effacement automatique.
- Prouver la révocation distribuée et le transfert réel sur deux appareils
  autorisés (#177) ainsi que la reprise persistante/epoch #162. Ne pas
  confondre une barrière locale privée et un contrôle de révocation réseau.
- #163 reste ouvert ; aucune modification des gardes, activation ni tag.
