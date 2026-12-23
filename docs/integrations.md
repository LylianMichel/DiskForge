# P07-008 — Intégrations et environnement de test DiskForge

Recherche documentaire du 23 décembre 2026. Décisions proposées, pas d'intégration réelle activée. Référence : `docs/07-diskforge.md`, ticket #8, dépendance P07-007. Les interfaces ci-dessous sont des contrats de test proposés, pas des API déjà présentes dans le code.

## Registre d'intégrations

| Intégration | Contrat interne proposé / schéma | Permissions et limites | Licence / coût |
|---|---|---|---|
| Rust standard / système de fichiers | `Volume(id,root,free)`, `Entry(path,size,mtime,kind)`; adaptateur de lecture qui retourne entrées et erreurs, copie séparée derrière plan confirmé | Compte courant, lecture seule au départ. Ne suit ni liens ni points de réanalyse. Ne suppose pas qu'une entrée reste stable. | Rust officiel MIT ou Apache-2.0 ; aucun abonnement [système de fichiers][1], [licences Rust][2] |
| Windows Win32 | Capacité libre disponible à l'utilisateur via GetDiskFreeSpaceExW ; identifiant de volume + identifiant de fichier pour liens physiques ; statut d'accès | Pas d'élévation, pas de changement ACL ni prise de possession. Quotas, volume déconnecté, chemins Unicode, réanalyse (jonction, montage, cloud). La taille logique n'est pas forcément l'espace réellement récupérable. | API de Windows, pas d'appel payant ; système Windows et redistribution SDK soumis à leurs propres conditions [liens][3], [points de réanalyse][4], [espace libre][5] |
| Tauri v2 / interface React | Commandes typées (lecture, plan, confirmation, résultat), erreurs structurées et progression ; aucun chemin fourni par UI ne vaut autorisation | Capacités minimales attachées à la fenêtre locale ; pas de shell générique, de commandes arbitraires ou d'origine distante autorisée. Scope vérifié dans Rust pour chaque commande custom, chemins vérifiés de nouveau avant mutation. Les capacités s'additionnent si plusieurs s'appliquent. | MIT ou Apache-2.0 ; WebView2 et MSVC requis sur Windows, conditions distinctes à valider [capacités][6], [scope][7], [licence][8] |
| SQLite local | `Scan`, `Entry`, `Duplicate`, `MovePlan`, `TransferJournal`; transactions sur journal et état, requêtes paramétrées | BD dans stockage privé local de l'application, jamais dans le dossier scanné, accès du compte courant. Un seul écrivain simultané ; BUSY/FULL/IOERR à gérer. Transactions SQLite ne rendent pas les copies de fichiers atomiques. | SQLite cœur dans domaine public, aucun serveur ni abonnement ; vérifier séparément licence du wrapper et dépendances, extensions propriétaires exclues [licence][9], [transactions][10] |
| Steam | Suggestion de gestion client : identifier candidat par emplacement fourni et validé, statut `manual_only` | Steam > Paramètres > Stockage, bibliothèque sur l'autre disque et déplacement proposé par le client. Pas de modification de manifestes, pas de déplacement brut ni lancement de jeu. Aucun contrat d'API publique de déplacement confirmé. | Client propriétaire ; possession/licence du jeu indépendante ; méthode décrite par Valve, aucune intégration distante tarifée retenue [documentation Steam][11] |
| Xbox / Microsoft Store | Candidat de bibliothèque ; `manual_only` si jeu éligible, sinon `unsupported` | Seulement via les options de gestion du client Xbox si elles sont effectivement proposées. Aucune manipulation WindowsApps, Gaming Services, ACL ou registre. Fonctionnalité peut dépendre du titre/client/volume ; source Xbox officielle ancienne, état actuel/comportement ARM64 non confirmé. | Client propriétaire, droits du jeu/abonnement éventuels indépendants. Aucun achat ou appel API retenu [source Xbox][12] |

Aucun secret, compte externe, télémétrie, service payant ni identifiant personnel requis pour les fixtures. Les schémas externes de Steam/Xbox ne sont pas contractualisés : ne pas traiter leurs formats internes comme stables. Aucun SDK launcher ajouté. Dépendances exactes, compatibilité ARM64, notices transitives et éventuels frais de signature/redistribution à valider avant publication.

## Politique de refus et transfert

- Scanner uniquement racines autorisées explicitement. Exclure zones système et chemins protégés, même si accessibles : Windows, Program Files, ProgramData, WindowsApps, fichiers système, profils d’autres utilisateurs ; exclure jonctions/symlinks/points de réanalyse par défaut. Ne pas hydrater les placeholders cloud. Pas de réseau ni d'escalade automatique. En cas d'accès refusé, noter le chemin et poursuivre ailleurs.
- Déduplication : regrouper par taille puis hash complet des contenus stables ; une concordance n'est jamais un ordre de suppression. Les liens physiques sont la même donnée, pas deux copies récupérables. Ne pas indexer en double. Signaler les données non mesurées.
- Transfert : créer uniquement un plan prévisualisé et confirmé par l'utilisateur ; revérifier racines, identités, place réellement disponible, collision, changement source et destination au moment d'agir. Copier sans remplacement vers destination temporaire, mesurer et comparer le hash, synchroniser puis journaliser. Une interruption, un hash divergent, une erreur disque ou une destination non conforme gardent la source intacte. Aucune suppression automatique ici, même après vérification ; libération ou retrait de source est une décision distincte. Prévoir reprise/réconciliation après crash, sans traiter la simple présence d'un fichier final comme preuve.
- Noms Unicode, différences de casse, chemins longs, ACL, fichiers alternatifs, chiffrement et autres métadonnées : couverture Windows réelle à établir. Refuser toute catégorie que la copie ne sait pas préserver plutôt que promettre une reproduction complète.

## Environnement séparé et progression des tests

1. **Niveau 0, disponible maintenant :** fixtures JSON synthétiques dans `tests/fixtures/integrations`. Contrat sans lecture/écriture des volumes représentés. Exécuter depuis la racine `python3 tests/fixtures/integrations/check_fixtures.py` (ou `py -3 ...` si Python est installé sous Windows). Résultats : validation structurelle et invariants du contrat ; ne teste pas le moteur Rust.
2. **Niveau 1, futur :** adaptateurs factices, injection d'erreurs déterministes, tests unitaires Rust (`cargo test`) et tests UI. Les codes simulés ne sont pas une preuve de fonctionnement sur NTFS.
3. **Niveau 2, futur DEV autorisé :** Windows 11 ARM64 isolé ; MSVC ARM64, SDK Windows et WebView2. Vérifier `rustup show`, `rustc -Vv`, `cargo -V`, `node -v`, `npm -v`. Depuis le projet, suivre les scripts définis par package.json, dont le script Tauri dev si présent. Aucun test destructif sur C: / D: de l'hôte. Windows Sandbox ARM64 est documenté pour Windows 11 22H2+ selon édition et prérequis, mais sa disponibilité locale n'est pas vérifiée. Alternative : VM jetable ARM64 supportée, snapshot ; deux volumes synthétiques, compte non admin ; réseau/presse-papiers désactivés et aucun dossier hôte exposé en écriture. Pour les tests de jonction, collision, fichier bloqué, disque plein, interruption, utiliser uniquement les volumes jetables. Une VM ne valide pas les contrôleurs réels ou les jeux réels.
4. **Niveau 3, différé :** essai Steam/Xbox réel seulement après validation DEV, titre de test autorisé, compte et licences valides, sauvegarde vérifiée, espace suffisant et accord explicite. Tant que l'API/éligibilité n'est pas confirmée, seule l'assistance manuelle du client officiel est proposée.

### Points DEV à valider avant activation

- [ ] C++ Build Tools, SDK ARM64, WebView2, versions effectivement installées et build Windows réel.
- [ ] Disponibilité et édition Windows Sandbox / VM, capacité de stockage et autorisation de création de volumes jetables.
- [ ] Politique de permissions et refus, schémas IPC/SQLite, absence de données personnelles et journaux minimisés.
- [ ] Licences des versions exactes des dépendances Rust, JS, Windows et de la distribution. Vérifier coûts éventuels, signature et conditions des launchers ; aucun service payant n'est nécessaire pour le mock.
- [ ] Tous les tests négatifs sur la cible Windows, puis preuve de capacité launcher par titre avant toute activation réelle.

## Documentation officielle consultée

[1]: https://doc.rust-lang.org/stable/std/fs/
[2]: https://rust-lang.org/policies/licenses/
[3]: https://learn.microsoft.com/en-us/windows/win32/fileio/hard-links-and-junctions
[4]: https://learn.microsoft.com/en-us/windows/win32/fileio/reparse-points
[5]: https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdiskfreespaceexw
[6]: https://v2.tauri.app/security/capabilities/
[7]: https://v2.tauri.app/security/scope/
[8]: https://github.com/tauri-apps/tauri/blob/dev/LICENSE.spdx
[9]: https://www.sqlite.org/copyright.html
[10]: https://www.sqlite.org/lang_transaction.html
[11]: https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327
[12]: https://news.xbox.com/en-us/2021/11/18/advanced-installation-and-management-features-available-for-insiders-through-the-xbox-app-for-windows/

- Prérequis Tauri : https://v2.tauri.app/start/prerequisites/
- Windows Sandbox : https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/windows-sandbox-install
- Configuration Sandbox : https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/windows-sandbox-configure-using-wsb-file
- Particularités taille NTFS : https://learn.microsoft.com/en-us/troubleshoot/windows-server/backup-and-storage/disk-space-problems-on-ntfs-volumes

Les documents Xbox sont historiques ; ils démontrent l'existence passée des options, pas leur disponibilité en décembre 2026 pour un jeu précis. Aucun launcher ni compte n'a été testé. Aucun coût de produit facultatif n'est chiffré sans devis.
