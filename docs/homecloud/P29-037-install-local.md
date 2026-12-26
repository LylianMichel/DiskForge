# P29-037 (#350) — installation locale Linux explicite

**Périmètre candidat : paquet + installation portable en préfixe privé,
Linux non-root.** Ce n'est pas Docker, un installateur système, une release,
ni une autorisation de mettre HomeCloud en service. Le binaire contient
la feature HTTPS loopback déjà existante ; aucune commande de cette recette
n'appelle serve, ne configure TLS/réseau/pare-feu, n'ajoute de service
système, de PATH, de compte ou de stockage utilisateur. Les gates suivants
restent distincts.

## Préparer une machine de laboratoire

Prérequis : Linux, Python 3.11+, Git, Rust/Cargo déjà installés et compatibles
avec le lockfile, cache Cargo complet et **de confiance**, espace disponible
pour compiler hors ligne. Système de fichiers local qui fournit les
permissions POSIX, fsync et renameat2(RENAME_NOREPLACE). Le compte doit être
non administrateur : refuser root, ne pas utiliser sudo.

Choisir un clone propre et le commit approuvé par le développeur.
Consigner son SHA Git complet, le SHA-256 du Cargo.lock HomeCloud à ce
commit, ainsi que les sorties exactes de rustc --version et cargo --version
dans le dossier de référence destiné à la recette. N'accepter aucun code
provenant d'une archive inconnue. Le compilateur, les dépendances
verrouillées, le cache local, la configuration Cargo globale et le
système hôte constituent une frontière de confiance.

La commande build archive uniquement les fichiers du commit exact : pas
d'élément ignoré ou non suivi, pas de lien ou de fichier spécial. Une
compilation release dans une cible temporaire neuve est lancée avec
--locked --offline --no-default-features --features loopback-server ;
aucune installation de chaîne de compilation ou dépendance n'est prévue.
Les outils et scripts de compilation sont ceux du code/cache de
confiance, et le mode offline de Cargo n'est pas un pare-feu de système.
Le paquet n'est pas automatiquement téléchargé ni distribué.

## Recette reproductible (uniquement sur cible autorisée)

Depuis le dépôt, créer des **nouveaux** préfixes vides 0700 sous un
répertoire privé explicite de la machine de test. L'outil ne crée pas de
prefixe externe, ne touche pas aux dossiers personnels et refuse les
chemins relatifs, alias, ancêtres symboliques, préfixes non privés et
destinations déjà existantes. Éviter les volumes partagés/réseau. Les
variables entre chevrons ci-dessous sont des valeurs à renseigner, pas
des secrets. Ne pas utiliser un chemin de stockage réel.

    python3 scripts/homecloud-install-local.py build \
      --source <clone-propre> --output <répertoire-paquet-0700> \
      --commit <sha-git-complet-approuvé> --lock-sha256 <sha-lock-approuvé> \
      --rustc "<version-exacte-approuvée>" --cargo "<version-exacte-approuvée>"

Sortie : quatre empreintes/identités et un résultat PASS, ou un diagnostic
statique FAIL (code non nul). Le répertoire homecloud-package publié
contient uniquement homecloud-service (0700) et manifest.json (0600).
Le manifeste canonique identifie commit, arbre, verrou, profil, features,
architecture, versions d'outillage, taille et hash du binaire. Le hash
du manifeste est affiché séparément. La publication utilise une zone
temporaire créée par cette invocation, un renommage atomique **sans**
remplacement et une vérification d'intégrité sur les octets écrits.

Obtenir et conserver les SHA-256 du binaire **et du manifeste** par un
canal de confiance distinct du paquet à installer. Les saisir avec le
commit et verrou approuvés. Ne pas considérer une empreinte calculée à
partir d'un paquet non fiable comme une authentification de son origine.
Aucune clé de signature ou décision de distribution n'est implicite.

    python3 scripts/homecloud-install-local.py install \
      --package <répertoire-paquet-0700>/homecloud-package \
      --prefix <préfixe-neuf-0700> --confirm-private-install \
      --commit <sha-git-approuvé> --lock-sha256 <sha-lock-approuvé> \
      --binary-sha256 <sha-binaire-approuvé> --manifest-sha256 <sha-manifeste-approuvé>

L'installation publie seulement homecloud-portable/bin/homecloud-service
et homecloud-portable/share/manifest.json. Les entrées supplémentaires,
les liens symboliques/physiques, les modes erronés, les tailles hors
bornes et les divergences d'empreintes sont refusés. Les contrôles et les
opérations s'appuient sur les descripteurs de répertoires et fichiers
ouverts sans suivi de liens, puis contrôlent les octets relus. Ne pas
supposer une résistance à un autre processus hostile du même compte
disposant déjà des droits d'écriture sur l'installation privée.

    python3 scripts/homecloud-install-local.py verify \
      --prefix <préfixe-neuf-0700> \
      --commit <sha-git-approuvé> --lock-sha256 <sha-lock-approuvé> \
      --binary-sha256 <sha-binaire-approuvé> --manifest-sha256 <sha-manifeste-approuvé>

verify ne répare pas et ne modifie aucun fichier. Les dossiers bin et
share ainsi que les fichiers et leurs empreintes sont revérifiés.
L'installation d'un **même artefact** est reproductible ; aucune garantie
bit-à-bit entre deux builds indépendants sur des chaînes ou OS différents.
La cible doit être une machine de test compatible avec le binaire Linux
(obligations de bibliothèque/ABI de la chaîne de compilation).

## Vérification automatisée

La recette intégrée exerce la **même CLI**, pas un installateur réservé
aux fixtures :

    python3 -B scripts/homecloud-local-install-smoke.py

Elle compile le vrai binaire HomeCloud en mode réseau non démarré, bâtit
le paquet dans un répertoire temporaire privé, contrôle indépendamment
les empreintes, installe dans deux préfixes différents et lance
uniquement init/check sur un dossier synthétique séparé et vide.
Elle vérifie aussi le refus de build à mauvais commit, la répétition
sans écrasement, le paquet/manifeste altérés, le mauvais pin, les liens
du paquet et de ses ancêtres, les permissions non privées, l'installation
dans le paquet lui-même, et la détection d'une altération après installation.
La fixture, les deux instances et le binaire restent locaux et isolés.
Aucun serveur actif, compte, clé, secret ni donnée réelle.
Les preuves de réussite seront les marqueurs PASS de la CI et le SHA
de son checkout exact ; ne pas déduire une réussite du seul lancement.

Le workflow Linux existant rejoue la recette sur runner GitHub-hébergé
uniquement pour la PR interne feat/homecloud-local-install-350 vers dev,
avec cache déjà peuplé et worktree propre du SHA exact. La recette peut
être rejouée manuellement pour tout autre candidat approuvé ; pas de
build lourd supplémentaire pour chaque PR ordinaire.

## Échec et réversibilité

Un code non nul ou FAIL bloque l'utilisation. Avant publication, nettoyer
uniquement les noms effectivement créés par l'invocation dans sa zone
privée ; aucun effacement récursif arbitraire, aucun écrasement, aucun
repli. Si publication atomique non supportée, refuser. En cas d'échec
après publication (fsync, lecture/validation ultérieure), ne pas supposer
que rien a été écrit : conserver le préfixe en quarantaine et le vérifier.
Aucune garantie de durabilité après panne électrique ou crash de l'OS.
Pour revenir à l'état antérieur, conserver l'ancien emplacement intact,
ne jamais réinstaller par remplacement et ne gérer que le préfixe
neuf créé pour cette recette. Pas de désinstallation automatique, car
une suppression aveugle pourrait affecter des données ajoutées ensuite.

Limites : pas d'image Docker, service installé au démarrage, lancement
serve, TLS LAN/WAN, droits réseau, paquets de distribution, signature
ou release ; pas de test d'une machine utilisateur réelle ou d'un
Windows neuf, et pas de mise à niveau in-place. Ces opérations exigent
leurs tickets et autorisations propres. L'ancienne
[P29-037 fixture](P29-037-package-linux-fixture.md) reste une preuve
distincte, non suffisante seule. La CLI actuelle permet une véritable
installation locale du candidat sur cible de laboratoire, avec le test
CI et la décision du développeur à obtenir avant clôture de #350.
