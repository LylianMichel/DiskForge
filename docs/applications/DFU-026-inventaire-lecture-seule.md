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
