# P11-013 (#100) — Ouverture de fichier via association OS (préparation bloquée)

**Critère de lancement réel NON satisfait.** Dépend de P11-012 (#99), de P11-011 (#98) et de DFU-012 (#96). Références historiques P07-011/012 (#11/12). Ce ticket prépare une politique de refus offline dans le crate métier ; aucune ouverture réelle, aucune commande Tauri/IPC, permission ou accès au disque. La V2.0 n'est pas livrée.

## Pourquoi ne pas appeler directement le shell

Une association Windows peut désigner une commande personnalisée ou un programme tiers ; le nom d'extension ou le type déduit d'un inventaire ne prouvent pas le contenu ni l'autorisation. Un chemin choisi initialement peut être renommé, remplacé ou redirigé avant que le lecteur ne le rouvre. Même si la chaîne de chemin est revalidée au moment de la sélection, la course et le changement d'association restent à traiter. Le shell ne doit jamais recevoir une chaîne du renderer, une commande de registre, des arguments libres ou un URI. Ne pas élargir les capacités Tauri pour contourner ce blocage.

## Politique pure préparée

`crates/diskforge-domain/src/fileforge/open_policy.rs` introduit un **modèle d'observations internes sans autorité**, non sérialisé, pour un futur adaptateur de confiance. Il ne crée ni ne remplace le token de racine #81/#98.

- Requête : référence d'observation scoped root/entry ; une sélection et génération natives indépendamment vérifiées sont nécessaires, pas le cache ni un ID fourni par le renderer.
- Deux observations consécutives doivent être cohérentes et correspondre à la sélection : racine locale NTFS, identité de volume/racine/fichier, génération, appartenance à la racine, fichier ordinaire, attributs admissibles, aucun reparse ni lien multiple ; nom, longueur, marqueur de modification et format doivent rester inchangés.
- Seuls des noms simples à extension unique et une observation de contenu correspondante (TXT UTF-8, PNG, JPEG) sont admis **pour examen ultérieur uniquement**. Exécutables, scripts, raccourcis, URL, flux alternatifs, extensions actives, double extension, noms réservés, contrôles et bidi, formats inconnus ou discordants : refus. Les observations de format sont des fixtures fournies au modèle ; la détection réelle du contenu reste à implémenter de manière bornée par le futur adaptateur.
- Revalidation incohérente : refus ; **même pour une paire d'observations valides le seul résultat possible est BlockedUntilNativeAssociationProof.** Aucun plan ne contient une commande, aucun code n'appelle ShellExecute, processus, URL ou association OS.

## Porte native à résoudre avant d'activer une ouverture

1. Autorisation claire via sélection/dialogue natif ; l'ID n'est jamais une permission. Reprendre et revalider la session/racine #98 sans nouvelle capacité, refuser réseau et supports/attributs non pris en charge.
2. Acquérir des handles non suiveurs de liens, prouver l'identité et la chaîne parentale dans le périmètre sélectionné, vérifier contenu et attributs sous bornes. Revalider après confirmation ; établir comment empêcher ou détecter les courses jusqu'à l'accès effectif par le lecteur.
3. Étudier l'association et le lecteur effectifs en contexte de compte normal sans exécuter de commande de registre, chaîne shell, URL ni élévation. Démontrer que la commande et le fichier ne peuvent pas être substitués entre vérification et ouverture, sinon conserver le refus. Si l'OS ne permet pas de borner ces garanties, différer le ticket plutôt que contourner le contrôle.
4. Essais ultérieurs uniquement sur Windows x64/ARM64 autorisé, répertoires/fichiers de test fictifs, scénarios d'échec explicites et audit des accès ; aucun fichier personnel. Une politique de prévalidation pure n'est pas une preuve d'ouverture ni de protection réelle contre un TOCTOU du système.

## Tests réels du modèle

```sh
cargo test --locked --manifest-path crates/diskforge-domain/Cargo.toml --test fileforge_open_policy
```

4 tests ciblés couvrent le parcours bloqué même valide, refus des formats actifs/liens et noms spoilés, validation de la racine/sélection, réanalyse/identité/courses. Le 24/12/2026, sur la copie cloud Linux des contrats S9 préparés, les 25/25 tests du domaine ont réussi (dont ces 4 et les 21 précédents). Aucune opération réelle. Aucun résultat Windows revendiqué pour ce périmètre ; lancer la suite sur la base intégrée réelle après les dépendances. **Ne pas clôturer #100 et ne pas débloquer de lancement** tant que la porte native et le critère réel restent non prouvés.

Le contrat de racines #98 préparé réobserve les métadonnées no-follow et l'identité du dossier, **mais ne constitue pas encore une preuve d'identité du fichier jusqu'à l'exécution par un lecteur**. Ce modèle de préparation est donc autonome et n'ajoute pas de route à cet adaptateur. Ne pas convertir son résultat bloqué en permission native ni dupliquer son registre de racines.

### Revalidation sur chaîne préparatoire exacte #98/#99

Le 24/12/2026, reprise cloud de #98 (f424cd0b5a395766dba501d3bb0d720cf375f66a), intégration UI #99 (33f3ff315a6243f7add1d20d36bc40382fd7c08a) et prévalidation pure : 25/25 tests du domaine réussis (21 auparavant +4 refus/candidat bloqué), formatage et build tous targets du crate réussis ; #99 a également obtenu 15/15 suites frontend et build vert. Garde statique IPC P07-041 passée. Le flag module OFF, capacités, commandes IPC et associations OS ne sont pas modifiés. Publication de branche préparatoire seule : pas de preuve native d'ouverture, pas de validation/clôture du ticket, pas de PR, aucune autorisation de mutation.


## Recette native bornée du candidat TXT — 26/12/2026

Le candidat de cette branche ajoute une preuve Windows **uniquement dans les
tests unitaires** de `fileforge::edits::association_candidate`. Il ne change
pas les commandes Tauri, le frontend, les permissions, le registre des
associations, ni le modèle de décision bloqué. Aucun programme externe n'est
lancé et aucun fichier utilisateur n'est lu par cette recette.

- Catalogue correspondant exactement à une sélection native de fixture ;
  référence observée et identité du fichier issues du catalogue, aucune
  chaîne chemin transmise par un renderer. Refus des racines volume,
  des références étrangères et des composants ambigus.
- Ancêtres ouverts relativement et sans suivre les liens ; les handles
  détenus limitent les écritures/suppressions concurrentes. Vérification du
  volume NTFS et de la chaîne d'identités connue. Le fichier ordinaire,
  single-link, est ouvert avec lecture seulement et partage lecture seulement ;
  remplacement à taille égale ou identité indisponible = refus.
- Contrôle avant lecture sur la politique stricte de nom TXT. Après un
  **accord de fixture synthétique**, qui ne représente pas encore un dialogue
  de produit, contenu borné à 256 Kio, UTF-8 strict ; contrôles/bidi et contenu
  invalide rejetés (tabulation et séparateurs de lignes ordinaires permis).
  Vérification de l'identité, de la taille et du marqueur de modification
  du handle avant/après lecture. La fonction de test ne retourne ni contenu,
  ni chemin, ni plan d'exécution.
- Même les données conformes donnent seulement
  `BlockedUntilNativeAssociationProof`. Annulation, fichier actif, format
  inconnu, taille excessive, lien multiple, fichier remplacé et racine
  étrangère doivent refuser. Le test positif tente un handle d'écriture
  concurrent (sans écrire), puis exige que les octets source restent intacts.

Exécution Windows à vérifier par la CI de cette branche, sans résultat local
Windows revendiqué :

```sh
cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --lib p11_013_native_
```

Quatre tests ciblés non ignorés sont attendus. La recette ne simule ni
l'exécution d'une application associée ni un vrai dialogue utilisateur.
Les contrôles de contenu sont limités à des données synthétiques, pas un
scanner ni une autorisation de lecture générale.

### Décision d'architecture : lancement reste bloqué

La documentation Microsoft de [AssocQueryStringW](https://learn.microsoft.com/en-us/windows/win32/api/shlwapi/nf-shlwapi-assocquerystringw)
décrit une consultation de l'association dans le registre ; cette requête
ne fige pas la résolution ultérieure et ne garantit ni que le code visé
est fiable ni que l'association n'a pas changé entre contrôle et invocation.
[ASSOCSTR](https://learn.microsoft.com/en-us/windows/win32/api/shlwapi/ne-shlwapi-assocstr)
distingue notamment les exécutables, commandes, delegates et DDE ; toutes les
associations n'ont pas un exécutable directement attribuable.

[ShellExecuteExW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecuteexw)
peut déléguer à des extensions Shell COM. Le
[contrat SHELLEXECUTEINFOW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-shellexecuteinfow)
prévoit que le handle de processus peut manquer, notamment lors d'une
activation DDE. Même en conservant les verrous sur le fichier d'origine
jusqu'au retour de l'API, ces contrats n'établissent pas que le lecteur
effectif a ouvert les octets sélectionnés, ni que sa consommation est terminée.
Une copie temporaire privée, hachée et non remplaçable pourrait supprimer
certaines courses sur le fichier mais ne rend pas un handler arbitraire sûr.
Elle demanderait en outre consentement explicite (copie de contenu),
isolation, durée de vie et nettoyage vérifiables.

**Ne pas utiliser comme repli** un shell sur un chemin, une commande lue du
registre, un URI, un lecteur arbitraire, ou un programme système choisi
directement sans association vérifiée. Le choix de produit à valider est
soit une association bornée à un lecteur de confiance avec preuve d'identité
et de consommation (échec fermé si indisponible), soit une consultation
interne de texte (fonction distincte, qui ne satisfait pas #100). Une preuve
de source seule n'autorise pas le passage de cette porte ni la clôture du
ticket. Aucun changement de registre, aucune exécution d'application,
aucun accès aux PC réels ou réseau n'a été effectué par ce travail.


### Observation de l'association native (test-only, 26/12/2026)

La suite ajoute `association_candidate/handler_observation.rs`. Le seul appel
réel est une interrogation bornée de l'association `.txt`, verbe `open`,
via `AssocQueryStringW`, réservée au runner GitHub Windows hébergé de cette
PR. Le test ne lit ni n'ouvre le fichier exécutable désigné, ne lance
aucune application, ne modifie aucun registre et n'exporte aucun nom,
commande, chemin ou identifiant d'application. Les chaînes de l'OS sont
des observations non fiables tenues en mémoire, jamais une commande.

- `ASSOCF_NOFIXUPS` évite les réparations d'association ; `NOTRUNCATE`
  et plafond 4096 caractères UTF-16 ; `INIT_IGNOREUNKNOWN` et
  `IGNOREBASECLASS` évitent le repli. Aucun `VERIFY`, remappage Rundll,
  protocole ni wildcard.
- Deux observations consécutives doivent être identiques. Les champs
  COM/DDE/AppID indirects ne sont testés que par sondage de présence, sans
  récupérer leur contenu. Un HRESULT générique n'est pas preuve d'absence.
- Refus des chemins UNC/device/ADS, relatifs, alias, double extension,
  interpréteurs évidents, ou verbe qui ne correspond pas exactement à
  l'unique gabarit canonique (comparaison de chaîne, aucune interprétation).
  La forme d'un chemin lecteur ne prouve ni volume local ni identité OS.
- Même un gabarit canonique est **bloqué faute de pin indépendant du lecteur**.
  Aucun pin n'est configuré. Le journal de CI ne rapporte qu'un statut
  de refus et le nombre d'interrogations ; un handler introuvable ou une
  indirection ne constitue pas une preuve positive de résolution.
- Deux tests synthétiques de refus et un test natif d'observation ; si
  hors runner GitHub de cette PR, le test natif indique explicitement
  NOT_RUN et n'interroge rien.

Sources officielles : [ASSOCF](https://learn.microsoft.com/en-us/windows/win32/shell/assocf_str),
[AssocQueryStringW](https://learn.microsoft.com/en-us/windows/win32/api/shlwapi/nf-shlwapi-assocquerystringw)
et [ASSOCSTR](https://learn.microsoft.com/en-us/windows/win32/api/shlwapi/ne-shlwapi-assocstr).

L'approche possible reste un choix produit séparé : lecteur précisément
approuvé, binaire signé et SHA indépendamment épinglés, vérification à
partir d'un handle stable, contrôle des options de lancement réelles et
confinement, snapshot privé explicitement consenti et non substituable,
preuve de consommation et durée de vie/nettoyage. Un nom de programme
ou une signature seule ne définit pas la confiance. Le
[contrat WINTRUST_FILE_INFO](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_file_info)
offre une vérification d'objet fichier, et [WINTRUST_DATA](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_data)
une option cache-only sans récupération réseau ; elles ne sont pas
invoquées pour un lecteur inconnu. Même
[CreateProcessW](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw)
avec un chemin d'application explicite ne prouve pas quel fichier est
consommé par le lecteur. À défaut de choix et preuve, seule consultation
interne TXT est une option séparée, sans satisfaire l'ouverture OS #100.
Le gate reste OFF : aucun lancement ou changement d'association.
