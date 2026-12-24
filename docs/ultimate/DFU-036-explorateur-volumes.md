# DFU-036 (#361) — FileForge : lecteurs natifs et analyse bornée

Première tranche UX native, Sprint 10, après DFU-013 (#107). DA Stitch actuelle
conservée. Aucun déplacement, renommage, suppression, ouverture de fichier ou
migration introduit par ce catalogue.

## Parcours et portée

- Disques ou Explorateur : inventaire de lecteurs locaux, sans parcourir leur
  contenu au démarrage. C:, D: et USB NTFS locaux confirmés sont sélectionnables ;
  les autres systèmes de fichiers sont désactivés dans ce parcours.
- Un clic transmet un jeton éphémère backend, jamais un chemin du renderer.
  Le dialogue natif confirme l'accès aux métadonnées. Après accord, le
  catalogue du lecteur apparaît (tri par nom et pagination) et le scanner
  commun démarre une analyse bornée, avec le même ScanId et le même index :
  tableau triable, gros fichiers et cartographie utilisent ce rapport.
- Le rapport est **toujours partiel**, même si le périmètre admissible a été
  parcouru entièrement. Choisir à nouveau ou actualiser lorsque le disque
  change. Une analyse concurrente bloque la sélection ; son annulation conserve
  le statut partiel existant.
- Le catalogue est séparé de NativeFileForgeState : ses références ne peuvent
  pas être utilisées pour des mutations. Les copies demandent toujours le
  sélecteur natif séparé. Le hash de doublons exige le choix explicite d'un
  sous-dossier ; le cache complet et le hash d'un volume sont refusés. Aucun
  contenu lu automatiquement. Tri d'affichage, pas de déplacement réel.
- Le picker natif ordinaire et open_selected_root refusent toujours une racine
  entière. La nouvelle voie utilise un handle de volume détenu et revérifié,
  le même Worker et les limites existantes : 100 000 entrées, profondeur 64,
  120 s coopératives. Catalogue : 4 096 observations ; une liste trop grande
  est indisponible plutôt que faussement exhaustive.

## Sécurité du périmètre

Seule une lettre FIXED/REMOVABLE locale est admissible, sans UNC/SUBST. GUID
de montage, GUID du chemin final par handle, NTFS, identifiants de volume et
de fichier racine vérifiés et comparés à la sélection. Aucun GUID/numéro de
volume exporté au renderer. Revérification avant/après scan et pendant la
navigation, refus si volume changé ou absent. Aucun fallback de chemin ou
élévation de droits.

Exclusions : noms protégés, noms ambigus/alias, liens, reparse, cachés/système/
hors ligne/chiffrés/à rappel, noms de secrets connus, métadonnées d'accès
refusé. Aucun contenu ouvert pour détecter les secrets arbitraires ou tester
la lisibilité du contenu. Accès à Users uniquement si le chemin Users/profil
du compte exécutant l'application est établi via OpenProcessToken (TOKEN_QUERY)
et GetUserProfileDirectoryW ; identité du handle Users et profil sans suivi
des liens. Seuls dossiers conventionnels Bureau/Desktop, Documents,
Téléchargements/Downloads, Images/Pictures, Musique/Music, Vidéos/Videos,
Saved Games et sous-dossiers ordinaires inclus. Autres profils, AppData,
secrets connus et liens exclus. Si le profil n'est pas confirmé (y compris
chemin redirigé), choisir un dossier précis via le picker ordinaire.
Ne pas lancer sous un autre compte ou élever les droits pour contourner
les refus. Les métadonnées affichées restent des observations locales,
pas une preuve d'identité actuelle d'un fichier ni une autorité de copie.

Sources officielles Microsoft vérifiées le 24/12/2026 :
[GetVolumeNameForVolumeMountPointW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getvolumenameforvolumemountpointw),
[GetFinalPathNameByHandleW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getfinalpathnamebyhandlew),
[GetVolumeInformationByHandleW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getvolumeinformationbyhandlew),
[BY_HANDLE_FILE_INFORMATION](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/ns-fileapi-by_handle_file_information),
[GetUserProfileDirectoryW](https://learn.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-getuserprofiledirectoryw),
[OpenProcessToken](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-openprocesstoken).

## Recette et limites

Scanner Linux : 25 tests réussis, dont parcours réel fixture, refus d'autre
profil/secret/lien et profil remplacé, limites et annulation. Native Linux :
104 tests unitaires réussis, dont catalogue de volume séparé et jeton forgé.
Type-check native + tests ARM64 MSVC depuis Linux réussi ; aucune exécution
native Windows ni liaison d'installateur. Garde-fous statiques P07-041 réussis,
aucune nouvelle permission Tauri filesystem/shell ni données utilisateur.
Compilation TypeScript/Vite réussie (2 280 modules), 12 tests DOM ciblés et
régressions réussis sur adaptateur injecté, pas un vrai dialogue Windows.

DEV : après CI Windows x64/ARM64, compte standard et fichiers fictifs.
Confirmer C:, vérifier Bureau/Documents du compte courant, jamais un autre
profil ; D: et USB NTFS ; autre format désactivé ; annulation avant confirmation
et en cours d'analyse. Comparer les métadonnées de fixtures, refus de liens,
jonctions, alias SUBST, ACL refusés et noms système/secrets. Vérifier le refus
de lettre remplacée après arrêt de toute opération ; ne pas débrancher pendant
une analyse. Le catalogue ne peut pas renommer/copier, le rapport de volume ne
peut pas hacher/enregistrer un cache complet, le picker ordinaire refuse
toujours la racine. Aucune validation physique Windows déclarée ici.
