# P29-018 (#331) : capacité du journal HomeCloud — étude PENDING

Commit de référence exact : 2a859db5ec79c1989c04ff5876fc8cd7d66018af.
Cette étude n'active ni HomeCloud, ni journal app-owned, ni IPC. Le code
produit et les garde-fous courants restent inchangés.

## Conclusion

Ne pas convertir `fixture_create_new` en constructeur de production ni
élargir `Journal::open`. Un handle ouvert, des attributs vérifiés et une
nouvelle ouverture SQLite par chemin ne constituent pas une preuve de
capacité. Il faut relier les ouvertures et les effets du VFS SQLite à une
racine app-owned native attestée (ou concevoir un autre journal durable
capability-oriented, soumis à une revue séparée).

Source du blocage : `crates/diskforge-native/src/transfer/journal.rs`.
`remote_fixture_path` inspecte les ancêtres et l'absence de sidecars ;
`remote_fixture_file` crée exclusivement le fichier et vérifie les
attributs/tentatives d'alias ; `fixture_create_new` garde le handle puis
réouvre le nom avec READ_WRITE et NOFOLLOW via SQLite. Cette seconde
ouverture est une opération distincte. `Journal::open` générique
peut créer des répertoires et `Journal::new` initialiser/migrer un
schéma ; ces méthodes ne doivent pas fournir une nouvelle capacité
HomeCloud. `fixture_read_rows` est également limité aux fixtures.

## Preuves expérimentales (Linux, diagnostic indépendant)

Lancer explicitement depuis la racine du dépôt :

```sh
python3 tests/fixtures/homecloud/check_remote_journal_path_boundary.py
```

Le script utilise seulement Python standard, les primitives Linux
(`open` relatif à un descripteur, `fstat`, `stat` nofollow) et SQLite C
déjà présent, appelé avec les mêmes drapeaux READWRITE/NOFOLLOW de
l'ouverture du candidat. Toutes les données sont fictives dans
`TemporaryDirectory` privé, supprimé par le test. Aucune lecture de
données utilisateur ou accès système, aucun réseau. Il ne teste pas le
binaire SQLite bundlé par rusqlite ni le VFS Windows.

| Scénario déterministe | Résultat observé / ce qu'il établit |
|---|---|
| Fichier ordinaire remplacé après observation | Instantané refuse ; réouverture SQLite NOFOLLOW délibérément testée écrit le substitut, handle initial reste vide. NOFOLLOW ne lie pas SQLite au handle préalablement ouvert. |
| Répertoire ordinaire remplacé après observation | Même résultat alors que le remplaçant est un répertoire privé ordinaire. Vérifier les attributs des ancêtres ne prévient pas une substitution entre appels. |
| Ouverture relative au descripteur du répertoire détenu | Une sonde synthétique reste dans le répertoire détenu, même après changement du chemin. Primitive utile à un VFS ; en production, une dérive de l'identité choisie doit être refusée, et non provoquer une écriture dans une ancienne racine. |
| Hardlink ajouté après observation | Instantané refuse le compteur de liens ; le vrai SQLite NOFOLLOW accepte l'ouverture du fichier ordinaire lié. Ce drapeau n'est pas un contrôle de liens physiques. |
| Symlink final | SQLite NOFOLLOW refuse effectivement, la cible synthétique et le handle initial restent intacts. Aucun affaiblissement de ce contrôle. |
| Sidecars -journal/-wal/-shm introduits après observation | Instantané refuse chaque fichier ordinaire, symlink et hardlink ; aucune ouverture SQLite volontaire de ces sidecars. Ce n'est pas un contrôle de course entre l'observation et le VFS. |
| Transaction SQLite réelle en mode DELETE | Journal rollback séparé du fichier principal, créé pendant la transaction, puis supprimé au rollback ; la ligne persistée est conservée, la ligne non commitée disparaît. |

Les substitutions sont séquentielles, forcées entre deux appels sur les
fixtures ; aucun exploit de temporisation ou résultat sur un compte autre
que celui de la fixture n'est revendiqué. La démonstration exclut
explicitement la promotion du constructeur actuel. Le diagnostic ne
prouve pas l'absence d'une future course sur Windows ou Linux.

Sources techniques officielles consultées le 25/12/2026 :
- [SQLite open_v2](https://www.sqlite.org/c3ref/open.html) et
  [drapeaux](https://www.sqlite.org/c3ref/c_open_autoproxy.html) :
  ouverture nommée et choix du VFS ; NOFOLLOW ne constitue pas un
  appariement avec un handle précédemment ouvert.
- [Interface VFS](https://www.sqlite.org/c3ref/vfs.html) :
  les opérations open, access, delete et normalisation du nom sont
  déléguées au VFS. Le VFS doit également traiter les différentes classes
  de fichiers demandées par SQLite.
- [Contrôles fichier SQLite](https://www.sqlite.org/c3ref/c_fcntl_begin_atomic_write.html) :
  les pointeurs fichier/journal et le contrôle de handle Win32 peuvent
  servir de diagnostic **après** ouverture, pas de preuve préalable de
  la résolution ni de tous les sidecars.
- [Rollback/journal SQLite](https://www.sqlite.org/lockingv3.html) :
  les transactions rollback utilisent un fichier compagnon ; cela
  implique une capacité durable sur le répertoire et ses alias.
- [CreateFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew)
  et [GetFileInformationByHandleEx](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getfileinformationbyhandleex) :
  modes de partage et interrogation du fichier ouvert individuel.
  Un handle détenu interdit certaines substitutions, pas à lui seul
  toute ouverture nommée de SQLite ni les opérations de sidecars.

## Architecture recommandée avant recette de production

1. **Capacité privée native**, construite par l'hôte à partir de sa racine
   de données dédiée, jamais d'un chemin renderer/remote. Ouvrir une racine
   ordinaire avec une chaîne d'identités et de handles sans suivre
   symlink/reparse, identité volume/fichier et ACL attestées, refuser
   liens, alias, répertoires substitués et supports non pris en charge.
   Un simple chemin issu de Tauri (ou un mode 0700 / ACL utilisateur)
   ne distingue pas un autre processus sous le même UID/SID. Le modèle
   de menace doit expliciter ce risque sans promettre une isolation absolue
   contre un processus qui a déjà les droits du compte.
2. **VFS SQLite borné, non enregistré par défaut** : chaque ouverture de
   base/journal, accès, création et suppression doit être dérivée du handle
   de racine attesté, jamais du chemin absolu réassemblé. Sur Windows,
   examiner les primitives existantes de chemin relatif à handle et le
   partage sans suppression ; vérifier les identités avant tout effet.
   Aucun fallback vers le VFS par défaut. N'accepter que les noms internes
   exacts du compte/instance; ni ADS, ni répertoire utilisateur, ni
   extension dynamique, ni ATTACH. WAL/SHM et super-journal refusés, fichiers
   temporaires en mémoire si validés. Une ouverture de sidecar existant
   doit refuser tout objet non attendu par l'état contrôlé du journal,
   même si le nom/attributs paraissent ordinaires. L'identité de la base
   et les opérations sur les sidecars doivent rester démontrables du
   début à la fin, sans dépendre d'un instantané susceptible de course.
3. **Contrat VFS complet** : xOpen/xDelete/xAccess/xFullPathname et les
   méthodes sqlite3_io_methods (lectures, écritures, verrous, taille,
   troncature, synchronisation) doivent respecter les garanties SQLite
   de rollback et durabilité. Une vérification post-open seule est trop
   tardive (l'ouverture/récupération du journal peut avoir eu des effets).
   Pas de promotion d'un prototype qui contourne les verrous/xSync.
   Réutiliser le schéma SQLite et les transitions déjà implantées, mais
   ne pas autoriser les migrations historiques ni le journal partagé.
4. **Garde d'hôte et transactions métier** : une capacité de journal
   ne donne aucune autorité sur le fichier distant/local. Acquisition
   explicite par le futur hôte, preuve de révision indépendante, confirmation
   native, révalidation du scope et cible, intention durable avant partiel,
   SHA vérifié avant publication no-replace, état incertain si le commit
   ou le journal final échoue. Ne jamais fabriquer le reçu ni retirer
   automatiquement un fichier potentiellement publié.
5. Si un VFS complet est disproportionné, proposer un journal append-only
   ou instantanés immuables par handle dans un **ticket de conception
   séparé**. Cela change le protocole de durabilité et la récupération ;
   la simple sérialisation d'une DB en mémoire ne valide pas les exigences
   existantes de persistance et crash. Aucune substitution implicite.

## Recettes non exécutées sur ce diagnostic

- VFS bundled exact (rusqlite verrouillé), tests instrumentation chaque
  xOpen/xDelete/xAccess et identité réellement utilisée pour DB et sidecars ;
  aucune voie fallback ; injections entre observations et ouverture/effet.
- NTFS Windows ARM64 et x64 : reparse/junction/alias, attributs masqués,
  ADS, hardlink tardif, verrou/share et identité de fichier/racine réelles,
  substitution de parent, sidecar préexistant ou remplacé entre appels ;
  comportement réel des ACL, utilisateur différent et même SID. Le
  diagnostic Linux ne donne aucune preuve de ce comportement Windows.
- Crash/rollback réel et durable sur le VFS proposé : avant intention,
  après intention/avant création du partiel, avant vérification, avant
  publication, après effet et avant transition terminale ; coupure du
  processus, disque plein, short write/xSync refusé, récupération avec
  refus de sidecar non attesté. Vérifier octets des sentinelles, état
  journal et absence d'effet inattendu. Aucune réouverture mutable d'un
  DB étranger, aucune suppression/overwrite/retry automatiques.
- Intégration future en recette hôte explicitement autorisée : aucune
  authority dérivée des tests ni de la seule preuve catalogue ; aucune
  activation, requête distante/publication de production ici.

**État #331 : PENDING**, malgré la preuve de révision et les tests de
restauration existants. Cette étude réduit l'incertitude sur le mécanisme
à implémenter, pas le périmètre des gates ni les critères de clôture.
