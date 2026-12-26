# Run only after a separate GO in a disposable Windows VM or isolated test account.
# Never invoke on the personal profile. A separate exact hosted-runner guard permits the QA recipe.
param([Parameter(Mandatory=$true)][ValidateSet("QA-FIXTURE-V1")][string]$Confirm,[switch]$HostedFixture)
$ErrorActionPreference = 'Stop'
if ($Confirm -cne 'QA-FIXTURE-V1') { throw 'Fixture not approved' }
if ($HostedFixture) {
    if ($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or
        $env:RUNNER_OS -cne 'Windows' -or $env:GITHUB_REPOSITORY -cne 'LylianMichel/DiskForge' -or
        $env:GITHUB_REF -cne 'refs/heads/test/P11-019-fileforge-resume-qa' -or
        $env:GITHUB_EVENT_NAME -cne 'push' -or $env:DFU_FILEFORGE_QA_GUI -cne 'hosted-qa-v1') {
        throw 'Hosted fixture refused'
    }
} elseif ($env:GITHUB_ACTIONS -eq 'true') { throw 'Explicit hosted fixture guard required' }
$base = [Environment]::GetFolderPath([Environment+SpecialFolder]::LocalApplicationData)
if (-not [System.IO.Path]::IsPathRooted($base)) { throw 'LocalAppData indisponible' }

# Native scope requires a regular non-reparse chain, as does this provisioner.
$ancestor = [System.IO.DirectoryInfo]::new($base)
while ($null -ne $ancestor) {
    $metadata = Get-Item -LiteralPath $ancestor.FullName -Force -ErrorAction Stop
    if (-not $metadata.PSIsContainer -or ($metadata.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Préparation refusée : ancêtre réanalysé'
    }
    $ancestor = $ancestor.Parent
}
$profile = Join-Path $base 'com.diskforge.qa.fileforge.resume'
if (Test-Path -LiteralPath $profile -PathType Any) { throw 'Le profil QA existe déjà. Aucun écrasement.' }
# No -Force, no removal, no existing-file writes.
New-Item -ItemType Directory -Path $profile -ErrorAction Stop | Out-Null
foreach ($relative in @(
    'qa-profile-v1', 'database', 'webview', 'fixtures',
    'fixtures\selected', 'fixtures\wrong',
    'fixtures\selected\alpha', 'fixtures\selected\alpha\nested',
    'fixtures\selected\beta', 'fixtures\selected\gamma',
    'fixtures\wrong\alpha', 'fixtures\wrong\alpha\nested'
)) {
    New-Item -ItemType Directory -Path (Join-Path $profile $relative) -ErrorAction Stop | Out-Null
}
foreach ($relative in @(
    'fixtures\selected\alpha\nested\qa-sentinel-alpha.txt',
    'fixtures\selected\beta\qa-sentinel-beta.txt',
    'fixtures\selected\gamma\qa-sentinel-gamma.txt',
    'fixtures\wrong\alpha\nested\qa-sentinel-wrong.txt'
)) {
    $file = [IO.File]::Open((Join-Path $profile $relative), [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try {
        $bytes = [Text.Encoding]::UTF8.GetBytes('FileForge QA - fixture synthétique, ne pas utiliser de données réelles.')
        $file.Write($bytes, 0, $bytes.Length)
    } finally { $file.Dispose() }
}
Write-Output 'Fixture QA isolée préparée. Aucun binaire lancé, aucun disque monté.'
