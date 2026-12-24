# Synthetic QA fixture only. Does not scan disks, change ACLs, or delete files.
# Run in a normal (not elevated) Windows PowerShell 7 process.
[CmdletBinding(DefaultParameterSetName = 'Prepare')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Prepare')]
    [string] $Parent,
    [Parameter(Mandatory, ParameterSetName = 'Verify')]
    [string] $Fixture
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Assert-PlainDirectory([string] $Path) {
    $full = [System.IO.Path]::GetFullPath($Path)
    if ($full -notmatch '^[A-Za-z]:\\') {
        throw 'Choisir un dossier local sous une lettre de lecteur.'
    }
    $drive = [IO.DriveInfo]::new($full.Substring(0, 3))
    if (-not $drive.IsReady -or
        $drive.DriveType -notin @([IO.DriveType]::Fixed, [IO.DriveType]::Removable)) {
        throw 'Support local fixe ou amovible prêt requis.'
    }
    $item = [System.IO.DirectoryInfo]::new($full)
    while ($null -ne $item) {
        if (-not $item.Exists) { throw 'Dossier absent.' }
        if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
            throw 'Dossier avec point de réanalyse : refus.'
        }
        $item = $item.Parent
    }
    return $full
}

function Assert-PlainFile([string] $Path, [long] $Length) {
    $file = [System.IO.FileInfo]::new($Path)
    if (-not $file.Exists -or $file.Length -ne $Length -or
        ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'Fichier synthétique absent, modifié ou lien : échec.'
    }
    [void](Assert-PlainDirectory $file.DirectoryName)
}

function Bytes-Hash([byte[]] $Bytes) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash($Bytes)).Replace('-', '') }
    finally { $sha.Dispose() }
}

# Known small contents; fixture marker is outside the selected scan tree.
$nested = (0..5 | ForEach-Object { 'level-{0:D2}-{1}' -f $_, ('x' * 60) }) -join '\'
$layout = @(
    @{ Relative = 'a.bin'; Content = [byte[]](1, 2, 3) }
    @{ Relative = 'documents\b.txt'; Content = [byte[]](1, 2, 3, 4, 5) }
    @{ Relative = "$nested\long.bin"; Content = [byte[]](1, 2, 3, 4, 5, 6, 7, 8, 9) }
)
$markerBytes = [Text.Encoding]::ASCII.GetBytes('diskforge-s6-media-fixture-v1')

if ($PSCmdlet.ParameterSetName -eq 'Prepare') {
    $parentPath = Assert-PlainDirectory $Parent
    $root = Join-Path $parentPath ('DiskForge-s6-' + [guid]::NewGuid().ToString('N'))
    if ([IO.Directory]::Exists($root) -or [IO.File]::Exists($root)) { throw 'Collision.' }
    [void][IO.Directory]::CreateDirectory($root)
    [void][IO.Directory]::CreateDirectory((Join-Path $root 'destination'))
    $scan = Join-Path $root 'scan'
    foreach ($entry in $layout) {
        $path = Join-Path $scan $entry.Relative
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path))
        # CreateNew refuses an existing path; write only inside the new fixture.
        $stream = [IO.File]::Open($path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
        try { $stream.Write($entry.Content, 0, $entry.Content.Length) }
        finally { $stream.Dispose() }
    }
    $marker = Join-Path $root 'fixture.marker'
    $stream = [IO.File]::Open($marker, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
    try { $stream.Write($markerBytes, 0, $markerBytes.Length) }
    finally { $stream.Dispose() }
    [pscustomobject]@{
        Fixture = $root; Scan = $scan; Source = (Join-Path $scan 'a.bin')
        Destination = (Join-Path $root 'destination')
        ExpectedFiles = 3; ExpectedDirectories = 7; ExpectedLogicalBytes = 17
        LongPathLength = (Join-Path $scan "$nested\long.bin").Length
    }
    return
}

$root = Assert-PlainDirectory $Fixture
if ([IO.Path]::GetFileName($root.TrimEnd('\')) -notmatch '^DiskForge-s6-[0-9a-f]{32}$') {
    throw 'Seule une fixture DiskForge-s6 créée par ce script est permise.'
}
$marker = Join-Path $root 'fixture.marker'
Assert-PlainFile $marker $markerBytes.Length
if ((Bytes-Hash ([IO.File]::ReadAllBytes($marker))) -ne (Bytes-Hash $markerBytes)) {
    throw 'Marqueur de fixture invalide.'
}
foreach ($entry in $layout) {
    $path = Join-Path (Join-Path $root 'scan') $entry.Relative
    Assert-PlainFile $path $entry.Content.Length
    $actual = Bytes-Hash ([IO.File]::ReadAllBytes($path))
    if ($actual -ne (Bytes-Hash $entry.Content)) { throw 'Empreinte source différente.' }
}
$copy = Join-Path (Join-Path $root 'destination') 'a.bin'
if ([IO.File]::Exists($copy)) {
    Assert-PlainFile $copy 3
    if ((Bytes-Hash ([IO.File]::ReadAllBytes($copy))) -ne (Bytes-Hash $layout[0].Content)) {
        throw 'Empreinte destination différente.'
    }
    $copyStatus = 'present-identique'
} else { $copyStatus = 'absent' }
[pscustomobject]@{
    Sources = '3 empreintes conformes'; SourceLogicalBytes = 17
    CopieAbin = $copyStatus
    # No individual file paths or actual-volume contents are printed by Verify.
}
