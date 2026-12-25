# P07-035 — Matrice supports, droits et chemins longs

## Périmètre

Le scanner doit rester en lecture seule et ne traiter qu'un dossier choisi.
Le transfert V0.4 copie un fichier ordinaire dans un sous-dossier NTFS local
avec contrôle d'intégrité et conservation de l'original. Les résultats
ci-dessous ne présument ni modèle SMART, ni nature SSD/HDD/USB à partir de la
seule lettre du lecteur. Aucun fichier système, document personnel, carte SD
ou disque entier ne doit servir de fixture ; ne pas débrancher un support.

## Tests automatisés

Deux tests complémentaires sont dans
`crates/diskforge-scanner/tests/platform_qa.rs` :

- chemin Unicode synthétique de plus de 260 unités UTF-16, deux tailles
  connues vérifiées à travers deux fichiers et six sous-dossiers (12 octets),
  inventaire complet et contenus originaux intacts ;
- dossier sélectionné disparu/inexistant : état d'échec, inventaire vide,
  total inconnu, fichier voisin intact.

Le test de permissions POSIX déjà présent
`permission_denied_preserves_readable_siblings` (dans `tests/scan.rs`)
utilise un répertoire mode 000 ; il signale explicitement si les privilèges
rendent le refus non reproductible. Le cas Windows `windows_list_permission_denied_preserves_readable_siblings` utilise une ACL de listage refusée sur un dossier de fixture neuf. Il exige un véritable `PermissionDenied`, un scan partiel, un fichier voisin intact, aucun total complet et un scan complet après restauration et contrôle de la DACL originale. La fixture ne reçoit aucun chemin externe. Le contrôle automatique Windows établit sur le seul dossier neuf blocked une DACL protégée à grant explicite FullControl pour le SID du compte de test, crée le fichier enfant sous ce grant, puis vérifie cette unique ACE et ses indicateurs d'héritage avant capture. Le déni ListDirectory ajouté ensuite est explicitement non héritable et son ACE relue avant le scan. La préparation, le déni et la restauration utilisent la même API .NET Framework DACL-only via Windows PowerShell, sans élévation ni écriture du propriétaire, du groupe ou de la SACL. La précédente restauration icacls /restore échouait avec le code 1300 chez un compte standard et le snapshot d'une DACL copiée des ACE héritées était normalisé lors d'une restauration .NET. Les snapshots indépendants icacls /save (voir [Microsoft icacls](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/icacls)) sont comparés octet pour octet avant/après un préflight de restauration et après le déni réel ; aucun échec n’est ignoré. Le nouveau parcours reste à rejouer sur Windows standard. Aucun identifiant de compte ni ACL n'est affiché. Ce test ne constitue pas un essai USB/SSD/HDD physique. Les tests existants contrôlent également
les liens symboliques, jonctions Windows, limites d'entrées, durée, annulation,
et fichiers système **artificiels**. Une CI Windows ne prouve pas qu'un vrai
SSD, HDD ou support USB particulier fonctionne.

```powershell
cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml --test platform_qa -- --nocapture
cargo test --locked --manifest-path crates/diskforge-scanner/Cargo.toml --test scan -- --nocapture
```

## Préparer une fixture par support réel

Depuis la racine du dépôt, ouvrir PowerShell 7 **sans élévation**, avec le
support réellement connecté, monté et autorisé. Choisir un dossier local
existant sur ce support (pas le dossier d'une application installée). Le
script crée un sous-dossier neuf à nom aléatoire ; aucun fichier existant
n'est remplacé, supprimé ou analysé :

```powershell
$qa = .\tests\integration\s6-media-fixture.ps1 -Parent 'D:\DossierDeTest'
$qa
```

Remplacer le chemin proposé par un dossier de test de son choix sur chaque
support. Ne pas inventer une lettre ni brancher/débrancher un disque en
cours d'utilisation. Attendre la fin de chaque opération. La fixture contient
un arbre `scan` de 3 fichiers, 7 répertoires, 17 octets logiques (hors racine),
et un dossier `destination` vide ; l'empreinte du contenu de chaque fichier
est connue, et un fichier présente un chemin long. La préparation peut
échouer si le système de fichiers interdit le chemin long : noter ce refus
tel quel et ne pas le transformer en succès. Le marqueur est hors de l'arbre
scanné.

1. Lancer l'application **native** ; vue Disques, confirmer que le volume est
   détecté et que les capacités sont cohérentes avec Windows, sans métrique
   inventée.
2. Sélectionner exactement `$qa.Scan`, noter statut et agrégats. Attendre
   3 fichiers et 17 octets logiques si le scan est complet. Tout élément non
   lu doit produire une indication d'incomplétude ; pas de total complet.
3. En NTFS local, sélectionner `$qa.Source` (3 octets) dans l'assistant de
   transfert et `$qa.Destination`. Confirmer la copie, vérifier le journal ;
   refaire la même sélection et constater le refus de collision sans écrasement.
4. Si le volume n'est pas NTFS local, vérifier **le refus explicite** du
   transfert (la sélection peut échouer). Le scanner peut être testé
   indépendamment ; ne pas contourner les règles de transfert.
5. Contrôler les sources et la copie éventuelle, sans modifier la fixture :

```powershell
.\tests\integration\s6-media-fixture.ps1 -Fixture $qa.Fixture
```

Attendu : `Sources = 3 empreintes conformes`, 17 octets ; en NTFS après une
copie réussie, `CopieAbin = present-identique`. En dehors de ce cas, copie
absente. Pour C:→D: (ou autre destination NTFS), créer deux fixtures, copier
la source de la première vers le dossier destination vide de la seconde,
puis vérifier **les deux fixtures**. Noter que la vérification d'une copie
absente n'est pas une preuve de réussite du transfert.

### ACL Windows : test manuel distinct

À faire uniquement sur la fixture NTFS préparée, pas sur exFAT, un dossier
personnel ou une application. Ajouter un sous-dossier artificiel et lui
refuser temporairement **uniquement** le listage pour le compte courant.
Restaurer exactement l'ACL originale dans un bloc finally. Si le refus est
inopérant ou la restauration échoue, interrompre et documenter ; ne pas
modifier les droits du volume. Ce test n'exige pas d'administrateur.

```powershell
$blocked = Join-Path $qa.Scan ('blocked-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $blocked -ErrorAction Stop | Out-Null
[IO.File]::WriteAllBytes((Join-Path $blocked 'not-listed.bin'), [byte[]](9))
$originalAcl = Get-Acl -LiteralPath $blocked
$modifiedAcl = Get-Acl -LiteralPath $blocked
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User
$rule = [Security.AccessControl.FileSystemAccessRule]::new(
    $sid, [Security.AccessControl.FileSystemRights]::ListDirectory,
    [Security.AccessControl.InheritanceFlags]::None,
    [Security.AccessControl.PropagationFlags]::None,
    [Security.AccessControl.AccessControlType]::Deny)
$modifiedAcl.AddAccessRule($rule)
try {
    Set-Acl -LiteralPath $blocked -AclObject $modifiedAcl
    $denied = $false
    try { Get-ChildItem -LiteralPath $blocked -ErrorAction Stop | Out-Null }
    catch {
        if ($_.Exception -is [System.UnauthorizedAccessException] -or
            $_.CategoryInfo.Category -eq [System.Management.Automation.ErrorCategory]::PermissionDenied) {
            $denied = $true
        } else { throw }
    }
    if (-not $denied) { throw 'Refus ACL non reproductible : ne pas valider le cas.' }
    Read-Host 'Scanner $qa.Scan dans DiskForge, noter les erreurs et appuyer sur Entree'
} finally {
    Set-Acl -LiteralPath $blocked -AclObject $originalAcl
}
```

Attendu durant le refus : scan incomplet, permission refusée, fichiers
ordinaires voisins lisibles, fichier interdit non inventorié ; après
restauration le sous-dossier devient lisible. Vérifier également l'absence de
modification des 3 sources avec la commande de vérification. La fixture
garde le sous-dossier artificiel ajouté ; recréer une nouvelle fixture pour
rejouer le test positif initial (3 fichiers). Aucun script ne nettoie
automatiquement le support.

## Résultats et limites

| Cas | Automatique / réel | Attendu | Observé |
|---|---|---|---|
| Chemin long/Unicode | Tests scanner | 2 fichiers, 12 octets ; contenus inchangés | Réussi (Linux x86_64) |
| Racine absente | Tests scanner | Échec, total inconnu, voisin intact | Réussi (Linux x86_64) |
| Permissions POSIX | Tests scanner Linux | Refus observé ou cas non reproductible déclaré | Réussi ; refus réel reproduit |
| Windows ARM64 hébergé | CI scanner | Tests Windows et nouveaux cas passent | CI de la PR à obtenir |
| SSD réel | App native, fixture | Scan conforme et copie NTFS vérifiée | À faire |
| HDD réel | App native, fixture | Scan conforme et copie NTFS vérifiée | À faire |
| USB réel | App native, fixture | Scan conforme ; copie seulement si NTFS local | À faire |
| ACL Windows réel | Fixture NTFS seulement | Échec partiel lisible, ACL restaurée | À faire |
| Transfert inter-volumes | 2 fixtures NTFS | Hashes conformes, collision refusée | V0.4 déjà testée ; à rejouer dans V0.9 |

Exécution cloud Linux x86_64 le 24/12/2026, Rust/Cargo 1.100.1, base
`ec1bdfe` + tests de cette branche : `cargo fmt --check` réussi,
nouveaux tests `platform_qa` 2/2 (0 échec), suite `scan` 12/12 (0 échec,
test du mode 000 effectivement exécuté, aucun message de privilèges).
Le script de fixture PowerShell 7 et les essais matériels Windows ne sont
pas exécutés dans cet environnement Linux. Ils restent à valider sur la
cible autorisée ; aucun gain ou résultat matériel n'est annoncé.

Pour chaque essai réel, noter date, version/commit de l'artefact, OS et
architecture, type de support **confirmé**, système de fichiers, compte non
élevé, résultat et erreur si applicable. Ne joindre aucun chemin personnel,
liste de fichiers utilisateurs, ou identifiant de support. Le ticket reste
partiellement validé tant que la matrice physique n'a pas été exécutée.
Les tests de panne de destination restent des injections synthétiques
(P07-029), jamais des débranchements physiques.
