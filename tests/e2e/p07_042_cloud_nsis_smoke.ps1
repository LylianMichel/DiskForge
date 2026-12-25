# GitHub-hosted ephemeral runner only, same workflow-run artifact only.
# No user-supplied path, no elevation, no recursive cleanup.
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidateSet('x64','arm64')]
    [string] $Architecture
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or $env:GITHUB_ACTIONS -cne 'true' -or
    $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or
    $env:RUNNER_OS -cne 'Windows' -or
    $env:GITHUB_REPOSITORY -cne 'LylianMichel/DiskForge' -or
    $env:GITHUB_EVENT_NAME -cne 'pull_request' -or
    $env:GITHUB_REF -cnotmatch '^refs/pull/[0-9]+/merge$' -or
    $env:GITHUB_HEAD_REF -cnotin @('test/sprints-5-7-cloud','test/p07-042-clean-install-rc') -or $env:GITHUB_BASE_REF -cne 'dev') {
    throw 'REFUS : ce test est réservé au runner Windows GitHub hébergé de la branche cloud dédiée.'
}
$event = Get-Content -LiteralPath $env:GITHUB_EVENT_PATH -Raw | ConvertFrom-Json
if ($event.pull_request.head.ref -cnotin @('test/sprints-5-7-cloud','test/p07-042-clean-install-rc') -or
    $event.pull_request.base.ref -cne 'dev' -or
    $event.pull_request.head.repo.full_name -cne $env:GITHUB_REPOSITORY -or
    $event.pull_request.base.repo.full_name -cne $env:GITHUB_REPOSITORY) {
    throw 'REFUS : PR du dépôt et branche cloud dédiée vers dev requises.'
}
if ($env:RUNNER_ARCH.ToLowerInvariant() -ne $Architecture) {
    throw 'Architecture du runner différente de la cible demandée.'
}

function Assert-PlainDirectory([string] $Path) {
    $full = [IO.Path]::GetFullPath($Path)
    if ($full -notmatch '^[A-Za-z]:\\') { throw 'Chemin local Windows requis.' }
    $dir = [IO.DirectoryInfo]::new($full)
    while ($null -ne $dir) {
        if (-not $dir.Exists -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Dossier absent ou point de réanalyse : refus.'
        }
        $dir = $dir.Parent
    }
    return $full
}
function Assert-PlainFile([string] $Path) {
    $f = [IO.FileInfo]::new($Path)
    if (-not $f.Exists -or $f.Length -le 0 -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Fichier ordinaire non vide requis.'
    }
    [void](Assert-PlainDirectory $f.DirectoryName)
    return $f
}
function Get-Sha([string] $Path) {
    [void](Assert-PlainFile $Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}
function Assert-Pe([string] $Path, [uint16] $Expected) {
    [void](Assert-PlainFile $Path)
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($Path))
    try {
        if ($reader.BaseStream.Length -lt 70 -or $reader.ReadUInt16() -ne 0x5A4D) {
            throw 'En-tête MZ invalide.'
        }
        $reader.BaseStream.Position = 0x3c
        $offset = $reader.ReadUInt32()
        if ($offset -lt 64 -or $offset -gt ($reader.BaseStream.Length - 6)) { throw 'Offset PE invalide.' }
        $reader.BaseStream.Position = $offset
        if ($reader.ReadUInt32() -ne 0x00004550 -or $reader.ReadUInt16() -ne $Expected) {
            throw 'Signature PE ou architecture du binaire installé incorrecte.'
        }
    } finally { $reader.Dispose() }
}
function Get-DiskForgeEntries([string] $Root) {
    if (-not (Test-Path -LiteralPath $Root)) { return }
    foreach ($key in (Get-ChildItem -LiteralPath $Root -ErrorAction Stop)) {
        $p = Get-ItemProperty -LiteralPath $key.PSPath -ErrorAction Stop
        if ($null -ne $p.PSObject.Properties['DisplayName'] -and $p.DisplayName -ceq 'DiskForge') {
            $p
        }
    }
}
$userUninstallRoot = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$machineUninstallRoots = @(
    'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall',
    'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'
)
function Assert-NoMachineInstall {
    foreach ($reg in $machineUninstallRoots) {
        if (@(Get-DiskForgeEntries $reg).Count -ne 0) { throw 'Entrée DiskForge système détectée : refus.' }
    }
}
function Invoke-Nsis([string] $Path) {
    # /S only, no RunAs, no custom install/remove location, no data-erasure options.
    [void](Assert-PlainFile $Path)
    $proc = Start-Process -FilePath $Path -ArgumentList '/S' -Wait -PassThru -WindowStyle Hidden
    try {
        if ($proc.ExitCode -ne 0) { throw "NSIS a retourné le code $($proc.ExitCode)." }
    } finally { $proc.Dispose() }
}
function Assert-AppInstalled([string] $Exe, [string] $SetupDir, [string] $Hash, [uint16] $Pe) {
    [void](Assert-PlainDirectory $SetupDir)
    Assert-Pe $Exe $Pe
    if ((Get-Sha $Exe) -cne $Hash.ToUpperInvariant()) { throw 'Le binaire installé diffère de la preuve de build.' }
    $entries = @(Get-DiskForgeEntries $userUninstallRoot)
    if ($entries.Count -ne 1 -or $null -eq $entries[0].PSObject.Properties['InstallLocation'] -or
        $entries[0].InstallLocation.Trim('"').TrimEnd('\') -ne $SetupDir.TrimEnd('\')) {
        throw 'Enregistrement désinstallation courant absent ou emplacement inattendu.'
    }
    Assert-NoMachineInstall
    # Never execute an arbitrary UninstallString from registry.
    [void](Assert-PlainFile (Join-Path $SetupDir 'uninstall.exe'))
}
function Assert-Uninstalled([string] $Exe) {
    # The uninstaller can leave its own stub until Windows reaps it; test
    # application executable and the exact DiskForge registry entry, not folder emptiness.
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    while ((Test-Path -LiteralPath $Exe) -or @(Get-DiskForgeEntries $userUninstallRoot).Count -ne 0) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'Désinstallation non vérifiée.' }
        Start-Sleep -Milliseconds 250
    }
    Assert-NoMachineInstall
}
function New-Fixture([string] $Path, [byte[]] $Bytes) {
    [void](Assert-PlainDirectory ([IO.Path]::GetDirectoryName($Path)))
    $f = [IO.File]::Open($Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try { $f.Write($Bytes, 0, $Bytes.Length) } finally { $f.Dispose() }
    return (Get-Sha $Path)
}
function Assert-Fixture([string] $Path, [string] $Hash) {
    if ((Get-Sha $Path) -cne $Hash) { throw 'Fixture de persistance absente ou altérée.' }
}

$target = if ($Architecture -eq 'arm64') { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
[uint16]$expectedPe = if ($Architecture -eq 'arm64') { 0xAA64 } else { 0x8664 }
$runnerTemp = Assert-PlainDirectory $env:RUNNER_TEMP
$proofDir = Join-Path $runnerTemp 'diskforge-smoke-proof'
[void](New-Item -ItemType Directory -Path $proofDir -ErrorAction Stop)
$proof = [ordered]@{
    status = 'not-validated'
    commit = $env:GITHUB_SHA
    run_id = $env:GITHUB_RUN_ID
    evidence_scope = 'github-hosted-ephemeral-runner-only'
    architecture = $Architecture
    runner_arch = $env:RUNNER_ARCH
    image_os = $env:ImageOS
    image_version = $env:ImageVersion
    windows_build = [Environment]::OSVersion.Version.Build
    interactive = [Environment]::UserInteractive
    runner_token_admin = ([Security.Principal.WindowsPrincipal]::new(
        [Security.Principal.WindowsIdentity]::GetCurrent()
    )).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    provenance_same_run = $false
    installer_sha256 = $null
    build_app_sha256 = $null
    expected_nsis_app_sha256 = $null
    tauri_cli = $null
    bundle_transform = $null
    installed_app_sha256 = $null
    install_current_user = 'not-run'
    installed_app_pe = 'not-run'
    gui_smoke = 'not-run'
    app_closed = 'not-run'
    uninstall = 'not-run'
    app_local_fixture_after_uninstall = 'not-run'
    outside_fixture_after_uninstall = 'not-run'
    reinstall = 'not-run'
    app_local_fixture_after_reinstall = 'not-run'
    final_uninstall = 'not-run'
    app_local_fixture_after_final_uninstall = 'not-run'
    outside_fixture_after_final_uninstall = 'not-run'
    limitation = 'Runner de CI prééquipé, pas une preuve VM propre ou compte utilisateur standard. Sentinel app-local synthétique, pas une preuve restauration réelle.'
}
$stage = 'provenance'
$guiFailure = $false
try {
    $baseConfig = Get-Content -LiteralPath 'src-tauri/tauri.conf.json' -Raw | ConvertFrom-Json
    $bundleConfig = Get-Content -LiteralPath 'src-tauri/tauri-installer.conf.json' -Raw | ConvertFrom-Json
    if ($baseConfig.productName -cne 'DiskForge' -or $baseConfig.identifier -cne 'com.diskforge.app' -or
        $bundleConfig.bundle.windows.nsis.installMode -cne 'currentUser') {
        throw 'Contrat de configuration currentUser différent : refus.'
    }
    $head = (git rev-parse HEAD).Trim()
    if ($LASTEXITCODE -ne 0 -or $head -cne $env:GITHUB_SHA -or $head -notmatch '^[0-9a-f]{40}$') {
        throw 'Commit de checkout différent du run.'
    }
    $artifact = Assert-PlainDirectory (Join-Path $runnerTemp 'diskforge-candidate')
    $metaPath = Join-Path $artifact 'build-info.json'
    $sumPath = Join-Path $artifact 'SHA256SUMS.txt'
    [void](Assert-PlainFile $metaPath)
    [void](Assert-PlainFile $sumPath)
    if ((Get-Item -LiteralPath $metaPath).Length -gt 8192 -or (Get-Item -LiteralPath $sumPath).Length -gt 1024) {
        throw 'Métadonnées de build trop grandes.'
    }
    $meta = Get-Content -LiteralPath $metaPath -Raw | ConvertFrom-Json
    if ($meta.commit -cne $head -or $meta.target -cne $target -or $meta.status -cne 'candidate-unsigned' -or
        $meta.installer -cnotmatch '^[A-Za-z0-9._-]+-setup\.exe$' -or
        $meta.installer_sha256 -notmatch '^[0-9A-Fa-f]{64}$' -or $meta.app_sha256 -notmatch '^[0-9A-Fa-f]{64}$' -or
        $meta.nsis_app_sha256 -notmatch '^[0-9A-Fa-f]{64}$' -or $meta.nsis_app_sha256 -eq $meta.app_sha256 -or
        $meta.tauri_cli -cne '2.13.1' -or $meta.bundle_transform -cne 'tauri-2.13.1-UNK-to-NSS-once' -or
        $meta.app_certificate_table_absent -ne $true -or $meta.app_size -le 0 -or
        $meta.bundle_marker_offset -lt 0 -or ($meta.bundle_marker_offset + 27) -gt $meta.app_size) {
        throw 'Provenance, cible, nom ou empreintes de build invalides.'
    }
    $files = @(Get-ChildItem -LiteralPath $artifact -Force)
    $knownNames = @('build-info.json','SHA256SUMS.txt',[string]$meta.installer)
    if ($files.Count -ne 3 -or @(Compare-Object -ReferenceObject $knownNames -DifferenceObject @($files.Name) -CaseSensitive).Count -ne 0) {
        throw 'Contenu artefact inattendu.'
    }
    $installer = Join-Path $artifact $meta.installer
    $setupHash = Get-Sha $installer
    if ($setupHash -cne $meta.installer_sha256.ToUpperInvariant()) { throw 'SHA-256 installateur non concordant.' }
    $sums = (Get-Content -LiteralPath $sumPath -Raw).Trim()
    if ($sums -cne "$setupHash  $($meta.installer)") { throw 'Fiche SHA256SUMS incohérente.' }
    $proof.provenance_same_run = $true
    $proof.installer_sha256 = $setupHash
    $proof.build_app_sha256 = $meta.app_sha256
    $proof.expected_nsis_app_sha256 = $meta.nsis_app_sha256
    $proof.tauri_cli = $meta.tauri_cli
    $proof.bundle_transform = $meta.bundle_transform

    $stage = 'preflight'
    $local = Assert-PlainDirectory $env:LOCALAPPDATA
    $appDir = Join-Path $local 'DiskForge'
    $dataDir = Join-Path $local 'com.diskforge.app'
    $exe = Join-Path $appDir 'diskforge.exe'
    $uninstaller = Join-Path $appDir 'uninstall.exe'
    if ((Test-Path -LiteralPath $appDir) -or (Test-Path -LiteralPath $dataDir) -or
        @(Get-DiskForgeEntries $userUninstallRoot).Count -ne 0 -or
        @(Get-Process -Name 'diskforge' -ErrorAction SilentlyContinue).Count -ne 0) {
        throw 'Installation, données ou processus DiskForge préexistants : refus.'
    }
    Assert-NoMachineInstall

    $stage = 'installation'
    Invoke-Nsis $installer
    $proof.installed_app_sha256 = Get-Sha $exe
    Assert-AppInstalled $exe $appDir $meta.nsis_app_sha256 $expectedPe
    $proof.install_current_user = 'verified'
    $proof.installed_app_pe = 'verified'

    $stage = 'fixtures'
    if (-not (Test-Path -LiteralPath $dataDir)) {
        [void](New-Item -ItemType Directory -Path $dataDir -ErrorAction Stop)
    }
    [void](Assert-PlainDirectory $dataDir)
    $fixture = Join-Path $dataDir 'p07-042-synthetic-persistence.txt'
    $outsideFixture = Join-Path $runnerTemp 'diskforge-p07-042-outside-fixture.txt'
    $fixtureHash = New-Fixture $fixture ([Text.Encoding]::UTF8.GetBytes('DISKFORGE-P07-042-SYNTHETIC-DATA'))
    $outsideHash = New-Fixture $outsideFixture ([Text.Encoding]::UTF8.GetBytes('DISKFORGE-P07-042-OUTSIDE-DATA'))

    $stage = 'launch'
    $sessionId = [Diagnostics.Process]::GetCurrentProcess().SessionId
    if (-not [Environment]::UserInteractive -or $sessionId -eq 0) {
        $proof.gui_smoke = 'not-run-non-interactive-session'
        Write-Warning 'GUI non exécutée : session Windows non interactive.'
    } else {
        $proof.gui_smoke = 'attempted'
        # Only the exact installed/verified file; leave the window visible in the ephemeral VM.
        $app = Start-Process -FilePath $exe -WorkingDirectory $appDir -PassThru
        try {
            $deadline = [DateTime]::UtcNow.AddSeconds(25)
            while (-not $app.HasExited -and [DateTime]::UtcNow -lt $deadline) {
                $app.Refresh()
                if ($app.MainWindowHandle -ne [IntPtr]::Zero) { break }
                Start-Sleep -Milliseconds 250
            }
            if ($app.HasExited) {
                $proof.gui_smoke = "failed-early-exit-$($app.ExitCode)"
                $guiFailure = $true
            } else {
                $app.Refresh()
                if ($app.MainWindowHandle -eq [IntPtr]::Zero) {
                    $proof.gui_smoke = 'not-verified-no-main-window'
                    Write-Warning 'Processus démarré, mais aucune fenêtre principale vérifiée.'
                } else {
                    $proof.gui_smoke = 'main-window-handle-observed'
                    if ($app.CloseMainWindow() -and $app.WaitForExit(15000) -and $app.ExitCode -eq 0) {
                        $proof.app_closed = 'graceful'
                    } else {
                        $proof.app_closed = 'not-verified-graceful-close'
                        $guiFailure = $true
                    }
                }
            }
        } finally {
            # If no GUI is available, don't leave our launched process running into uninstall.
            # Kill this exact Process object only; never other processes by name or a tree.
            if (-not $app.HasExited) {
                $app.Kill()
                if (-not $app.WaitForExit(10000)) { throw 'Le processus de test ne se ferme pas.' }
                $proof.app_closed = 'test-process-stopped-not-graceful'
            }
            $app.Dispose()
        }
    }

    $stage = 'uninstallation'
    Assert-Fixture $fixture $fixtureHash
    Assert-Fixture $outsideFixture $outsideHash
    [void](Assert-PlainDirectory $appDir)
    Invoke-Nsis $uninstaller
    Assert-Uninstalled $exe
    $proof.uninstall = 'verified-exe-and-registry-removed'
    Assert-Fixture $fixture $fixtureHash
    $proof.app_local_fixture_after_uninstall = 'same-sha256'
    Assert-Fixture $outsideFixture $outsideHash
    $proof.outside_fixture_after_uninstall = 'same-sha256'

    $stage = 'reinstallation'
    Invoke-Nsis $installer
    $proof.installed_app_sha256 = Get-Sha $exe
    Assert-AppInstalled $exe $appDir $meta.nsis_app_sha256 $expectedPe
    $proof.reinstall = 'verified'
    Assert-Fixture $fixture $fixtureHash
    $proof.app_local_fixture_after_reinstall = 'same-sha256'
    Assert-Fixture $outsideFixture $outsideHash

    $stage = 'final-uninstallation'
    Invoke-Nsis $uninstaller
    Assert-Uninstalled $exe
    $proof.final_uninstall = 'verified-exe-and-registry-removed'
    Assert-Fixture $fixture $fixtureHash
    $proof.app_local_fixture_after_final_uninstall = 'same-sha256'
    Assert-Fixture $outsideFixture $outsideHash
    $proof.outside_fixture_after_final_uninstall = 'same-sha256'

    if ($guiFailure) {
        $proof.status = 'installation-verified-gui-failed'
        throw 'Installation et persistance vérifiées, mais smoke GUI réel en échec.'
    } elseif ($proof.gui_smoke -eq 'main-window-handle-observed' -and $proof.app_closed -eq 'graceful') {
        $proof.status = 'installation-and-window-lifecycle-verified'
    } else {
        $proof.status = 'installation-verified-gui-not-validated'
        Write-Warning 'Résultat partiel : installation/persistance vérifiées, interface non validée.'
    }
} catch {
    $proof.failure_stage = $stage
    $proof.failure = $_.Exception.Message
    if (-not $guiFailure -or $proof.status -ne 'installation-verified-gui-failed') {
        $proof.status = 'failed-or-incomplete'
    }
    throw
} finally {
    Write-Host ('NSIS_SMOKE_PROOF ' + ($proof | ConvertTo-Json -Compress -Depth 5))
    $proof | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $proofDir 'nsis-smoke.json') -Encoding utf8
    if ($env:GITHUB_STEP_SUMMARY) {
        @(
            "### Installation NSIS $Architecture — $($proof.status)"
            "- Commit : $($proof.commit)"
            "- Installation currentUser : $($proof.install_current_user)"
            "- Binaire PE : $($proof.installed_app_pe)"
            "- GUI : $($proof.gui_smoke) / arrêt : $($proof.app_closed)"
            "- Désinstallation : $($proof.uninstall)"
            "- Fixture locale : $($proof.app_local_fixture_after_uninstall) / réinstall. : $($proof.app_local_fixture_after_reinstall)"
            "- Limite : $($proof.limitation)"
        ) | Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY -Encoding utf8
    }
}
