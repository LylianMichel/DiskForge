# Vérifier le scan natif Windows (V0.1)

Cette procédure complète le rapport de sprint 1. Le design Stitch a été validé
par le propriétaire ; l'exécution native interactive doit encore être observée.
Les tests automatiques ne sont pas une preuve d'utilisation sur le PC cible.

## Exécutable de test (ARM64)

La CI Windows construit la version Tauri `--no-bundle`, vérifie l'en-tête
exécutable PE ARM64 (machine 0xAA64), calcule son SHA-256, puis dépose seulement
`diskforge.exe` et `diskforge.sha256` dans l'artefact
`diskforge-windows-arm64-test` (7 jours). Il est destiné à la validation et
n'est ni un installateur ni une release signée. Télécharger depuis le run
GitHub Actions correspondant au commit relu, extraire, comparer :

~~~powershell
Get-FileHash -LiteralPath .\diskforge.exe -Algorithm SHA256
Get-Content -LiteralPath .\diskforge.sha256
~~~

L'empreinte doit correspondre. Windows WebView2 doit être disponible. Ne pas
désactiver les protections de Windows. L'artefact permet de tester même
sans compilateur Visual C++ ARM64 sur le poste. Pour compiler localement,
installer les prérequis Tauri pour ARM64 et utiliser `npm run tauri dev` ;
`npm run dev` seul reste la démonstration web.

## Dossier synthétique

Dans PowerShell, créer un dossier temporaire **nouveau**, contenant trois
fichiers aux tailles connues (aucune donnée personnelle) :

~~~powershell
$fixture = Join-Path $env:TEMP ("DiskForge-test-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $fixture | Out-Null
New-Item -ItemType Directory -Path (Join-Path $fixture "docs") | Out-Null
[IO.File]::WriteAllBytes((Join-Path $fixture "a.txt"), [byte[]](1,2,3))
[IO.File]::WriteAllBytes((Join-Path $fixture "docs/b.txt"), [byte[]](1,2,3,4,5))
[IO.File]::WriteAllBytes((Join-Path $fixture "docs/c.txt"), [byte[]](1,2,3,4,5,6,7))
Write-Host $fixture
~~~

1. Ouvrir DiskForge desktop et la vue Disques : vérifier que les volumes
   correspondent à ceux de Windows, sans métriques SMART inventées.
2. Choisir le dossier temporaire dans la fenêtre native de sélection.
3. Vérifier le résultat : 3 fichiers, 15 octets logiques ; si l'allocation
   réelle est inconnue, elle doit rester non renseignée, pas zéro.
4. Annuler la boîte de sélection : aucun scan ne doit commencer. Tester un
   scan annulé sur un dossier synthétique plus grand si nécessaire.
5. Contrôler que les fichiers n'ont pas changé (contenu et taille). Ne
   pas scanner de dossier système ou disque entier pour la validation.
6. Revoir les états incomplets/refusés ; aucun espace récupérable garanti.
7. Consigner ce qui a réellement été observé, sans versionner les chemins
   ou résultats personnels. Le tag V0.1 est décidé après validation.

Références : [Tauri, build sans bundle](https://v2.tauri.app/distribute/),
[action officielle d'upload](https://github.com/actions/upload-artifact/releases/tag/v6.0.0),
[format PE Microsoft](https://learn.microsoft.com/windows/win32/debug/pe-format).
