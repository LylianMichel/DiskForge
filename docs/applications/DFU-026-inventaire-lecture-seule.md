# DFU-026 / #189 – inventaire des applications (préparation V5.0)

**Statut :** option désactivée, adaptation d'observations en mémoire. Aucun accès
au registre, scan, collecte distante, lancement, installation ni désinstallation
depuis DiskForge. L'entrée du module et l'IPC n'existent pas encore. Le code
`diskforge_domain::application_inventory` et ses tests sont indépendants du système.
Dépendance : #186 – GO intégration Ultimate et choix V5.0 restent à valider.

## Sources admissibles pour un futur collecteur natif

| Source | Périmètre | Métadonnées minimales | Limites |
|---|---|---|---|
| Clés Uninstall Windows | HKLM et HKCU courant, vues natives 64 et x86 32 explicitement demandées, `KEY_READ` | Sous-clé, marqueur MSI, DisplayName, Publisher, DisplayVersion, EstimatedSize DWORD en Kio | Métadonnées déclaratives, clés partagées/redirigées : SDK x64/ARM64 et droits à vérifier |
| PackageManager / app packages | utilisateur courant uniquement, packages installés (ni comptes tiers ni provisionnement global) | full name, display name, version, publisher | Taille inconnue ; aucun accès WindowsApps, emplacement ignoré |

Références officielles Microsoft Learn (consultées le 24/12/2026) :
- [Uninstall Registry Key](https://learn.microsoft.com/windows/win32/msi/uninstall-registry-key)
- [ARPSIZE, unité de l'estimation en kilooctets](https://learn.microsoft.com/windows/win32/msi/arpsize)
- [Vues du registre, y compris ARM64/x86](https://learn.microsoft.com/windows/win32/winprog64/accessing-an-alternate-registry-view)
- [Vues partagées ou redirigées](https://learn.microsoft.com/windows/win32/winprog64/shared-registry-keys)
- [PackageManager](https://learn.microsoft.com/uwp/api/windows.management.deployment.packagemanager)
- [Get-AppxPackage et périmètre utilisateur courant](https://learn.microsoft.com/powershell/module/appx/get-appxpackage)
- [Risques Win32_Product (vérification/réparation MSI)](https://learn.microsoft.com/powershell/scripting/samples/working-with-software-installations)

Pas de `Win32_Product`, `UninstallString`, `QuietUninstallString`, élévation
de privilèges, autre SID, racines arbitraires, exécutable de découverte, clé
d'installation en entrée de renderer. Le collecteur devra borner la collecte
(10 000 observations au total et chaînes limitées), ne pas suivre de lien ni
interroger de dossier, refuser les types de valeur incompatibles et signaler
les vues absentes/refusées ou l'interruption plutôt que fabriquer des données.
La vue ARM32 éventuelle n'est pas revendiquée.

## Contrat et double comptage

Le modèle accepte seulement cinq sources explicites; résultat partiel si une
source manque, est refusée/partielle/non supportée, si une observation est invalide,
ou si l'identité regroupe des valeurs incompatibles. Pas de source implicite.
On regroupe les ProductCode GUID MSI valides **dans le même scope** (avec
marqueur MSI), les observations répétées à identité de clé/vue/scope certaine
et full names de packages exacts (ASCII sans distinction de casse). Les vues
distinctes non-MSI, scopes différents et packages d'architectures différentes
restent distincts. Aucune fusion selon nom, publisher, chemin ou famille.
Conserver nombre d'observations et provenances : les conflits affichent une
méta inconnue, pas un chiffre choisi. Les identités de clés Unicode ne prétendent
pas reproduire la comparaison Windows complète; vérifier sur la cible.

`EstimatedBytes` indique l'estimation déclarée (conversion Kio → octets,
arithmétique exacte). Zéro/missing et packages restent inconnus; aucune donnée
actuelle ne produit `MeasuredLogicalBytes`. Cette catégorie attend une
association exclusive, une racine sélectionnée, scan complet non-caché et preuve
d'identité (réutiliser le scanner P07, pas un nouveau scan hors périmètre).
Ne jamais sommer ces lignes ni les soustraire de l'espace disque : packages,
fichiers MSI et applications peuvent partager des octets. `total_bytes()` reste
indisponible même si les sources sont toutes couvertes.

## Recette DEV restante

1. Confirmer périmètre et GO S21, puis sources/documentation avec compte non-admin
   x64 et ARM64; application factice seule, constater les deux vues et doublons.
2. Capturer seulement une fixture synthétique minimale, comparer liste avec
   Paramètres > Applications installées; vérifier un accès refusé propre et une
   taille manquante. Aucun export de données personnelles.
3. Vérifier une preuve de taille sur une racine de test isolée si souhaitée ;
   ne jamais présenter la taille estimée comme mesurée.
4. Approbation de la confidentialité et de l'interface; aucun ajout de capacité
   Tauri ni changement de feature flag avant ces preuves.

Le ticket #190 prépare seulement le passage contrôlé au gestionnaire Windows.

## Vérifications cloud

- 11/11 tests ciblés Rust Linux réussis sur observations synthétiques (24/12/2026).
- Aucune collecte ni mesure Windows réellement exécutée.

## Tranche native Windows — option toujours OFF

Le statut d'origine ci-dessus décrit la préparation historique. Cette
tranche ajoute le vrai adaptateur Rust `diskforge_native::application_inventory`
derrière la feature Cargo **application-inventory** désactivée par défaut.
Il n'est associé à aucune commande Tauri, aucun démarrage automatique ni
aucun module PCForge/Store. Le futur hôte Rust doit obtenir le consentement
natif explicite ; l'enum InventoryIntent n'est pas une preuve de consentement
renderer et ne peut pas être désérialisé par IPC.

- Sources physiques fixes : HKLM Uninstall Native64 et x86, HKCU Uninstall
  partagé. La [table WOW64 Microsoft](https://learn.microsoft.com/windows/win32/winprog64/shared-registry-keys)
  indique que HKCU\Software est partagé, hors sous-arbres redirigés
  spécifiés. La vue HKCU x86 est donc marquée alias `SharedWithNative`
  sans seconde collecte, ni duplication silencieuse. Les packages
  utilisateur restent explicitement NotRequested ; inventaire partiel,
  pas de revendication d'exhaustivité ARM32/MSIX.
- [RegOpenKeyExW](https://learn.microsoft.com/windows/win32/api/winreg/nf-winreg-regopenkeyexw)
  avec REG_OPTION_OPEN_LINK par **composant** et les mêmes flags WOW64,
  uniquement KEY_QUERY_VALUE et KEY_ENUMERATE_SUB_KEYS. La présence d'un
  SymbolicLinkValue ou toute erreur sur cette vérification refuse la
  clé ; la cible n'est jamais lue. [Sémantique du lien MS-RRP](https://learn.microsoft.com/openspecs/windows_protocols/ms-rrp/d5ce9dcc-1f90-4f5a-b076-cc1d2c9b4195).
  L'énumération [RegEnumKeyExW](https://learn.microsoft.com/windows/win32/api/winreg/nf-winreg-regenumkeyexw)
  ne descend que d'un niveau, sans noms/path renderer ; handles fermés
  en RAII. Pas de WMI Win32_Product, service, shell, commande ni élévation.
- Cinq seules valeurs lues [RegQueryValueExW](https://learn.microsoft.com/windows/win32/api/winreg/nf-winreg-regqueryvalueexw) :
  DisplayName, Publisher, DisplayVersion, WindowsInstaller, EstimatedSize.
  Typage strict REG_SZ UTF-16 terminé et REG_DWORD 4 octets, aucune
  expansion/résolution d'indirection. Taille bornée, pas de troncature,
  NUL interne, Unicode invalide, chaîne vide ou chemin apparent refusés.
  Pas UninstallString, QuietUninstallString, InstallLocation, noms
  de comptes ou SID ; aucun chemin/identifiant de clé brut dans le DTO.
- 10 000 **clés visitées** globalement même rejetées, durée coopérative
  10 s et annulation avant racines/entre clés. Pas de thread forcé ni
  garantie de timeout d'une API OS individuelle ; une annulation renvoie
  aucun résultat courant. Horodatage/nombre d'entrées avant/après pour
  signaler une modification ; ce n'est pas un snapshot atomique global.
  Absence, accès refusé, lien, limite et erreur explicites ; observations
  partielles non autorisantes. Champs optionnels incompatibles deviennent
  inconnus et la qualité de collecte est partielle. Pas de journal/export.
- Réutilisation du normaliseur original : GUID MSI exact même scope,
  conflit conservateur, aucune fusion par nom. Non-MSI de vues ou scopes
  distincts restent distincts et provenance explicite. Taille DWORD
  EstimatedSize uniquement **estimation déclarée** en Kio, 0/invalide/
  absent → inconnue, aucune mesure ni somme. Pas de scan de dossier.

### Fixture native Windows autorisée et isolée

L'adaptateur réel ne possède aucune fonction d'écriture. Les seules
écritures se trouvent dans le module `#[cfg(test)]` et dans un test
ignoré par défaut, lancé explicitement exclusivement sur runner GitHub
hébergé Windows éphémère avec les quatre variables de garde. Ce test
crée une clé volatile à GUID aléatoire **DiskForge-QA-…** sous HKCU Software,
vérifie chemin physique exact et propriétaire token, ne touche jamais
Uninstall réel. Une application, une cible sœur et un vrai lien limité à
cette cible sont ajoutés uniquement dans la fixture. La même API de
lecture et le refus OPEN_LINK sont ainsi testés sans scanner l'hôte.
La commande sentinelle est un texte de fixture, jamais lue ni exécutée.
Nettoyage par handles des seules clés nouvellement créées (pas de
suppression récursive, pas de chemin externe, pas de fallback).
Si la garde, le propriétaire, le lien ou le nettoyage échouent, la CI
échoue : aucun succès silencieux. Le test ne doit jamais être lancé sur
le PC utilisateur, ni dans un runner auto-hébergé. Les tests de domaine
et décodeur mémoire sont indépendants du système.

### Preuves de cette tranche (cloud)

- 12/12 tests du domaine (11 historiques + alias/absence explicites),
  puis 3/3 tests du crate natif (décodeur strict, estimation exacte,
  projection sans ID brut, limites/annulation, partage sans double lecture)
  exécutés réellement Linux avec Cargo locked/offline et CFLAGS=-O0.
  Aucune API de registre sur Linux ; plateforme non Windows indisponible.
- Typecheck **signatures uniquement** des fichiers Windows exacts et de
  la fixture avec bindings windows-sys ARM64 MSVC et domaine réel ; seul
  le type scanner CancellationToken était représenté par un stub de
  signature pour éviter de dépendre d'un SDK C Windows sur le cloud.
  Pas d'exécution ou compilation complète Windows revendiquée.
- La CI Windows dédiée exige la présence exacte du test ignoré puis
  l'exécution réussie d'un test réel. Registre Uninstall de l'utilisateur,
  validation des vues x64/ARM64 et affichage dans une vraie fenêtre
  restent à vérifier après consentement et gates. Pas de GO/activation.

Correctif de fixture ARM64 : le paramètre de sortie BOOL `lpbOwnerDefaulted`
de `GetSecurityDescriptorOwner` est obligatoire lorsqu’un propriétaire existe.
Les premiers runs ont quitté avec `STATUS_ACCESS_VIOLATION` ; fournir une variable
initialisée et des jalons statiques sans SID, nom de clé ni donnée permet de
retester le chemin réel. La vérification de propriété et le nettoyage exact
restent obligatoires. Voir [contrat Win32](https://learn.microsoft.com/windows/win32/api/securitybaseapi/nf-securitybaseapi-getsecuritydescriptorowner).
