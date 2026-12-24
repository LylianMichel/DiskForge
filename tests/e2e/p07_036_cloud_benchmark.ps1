# Benchmark only synthetic trees in the temporary space of the ephemeral GitHub runner.
[CmdletBinding()]
param([Parameter(Mandatory)][ValidateSet('x64','arm64')][string]$Architecture)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or $env:GITHUB_ACTIONS -cne 'true' -or
    $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or $env:RUNNER_OS -cne 'Windows' -or
    $env:GITHUB_REPOSITORY -cne 'LylianMichel/DiskForge' -or
    $env:GITHUB_EVENT_NAME -cne 'pull_request' -or
    $env:GITHUB_REF -cnotmatch '^refs/pull/[0-9]+/merge$' -or
    $env:GITHUB_HEAD_REF -cne 'test/sprints-5-7-cloud' -or $env:GITHUB_BASE_REF -cne 'dev' -or
    $env:RUNNER_ARCH.ToLowerInvariant() -ne $Architecture) {
    throw 'Benchmark réservé au runner Windows GitHub hébergé et à la branche de test cloud.'
}
$event = Get-Content -LiteralPath $env:GITHUB_EVENT_PATH -Raw | ConvertFrom-Json
if ($event.pull_request.head.ref -cne 'test/sprints-5-7-cloud' -or
    $event.pull_request.base.ref -cne 'dev' -or
    $event.pull_request.head.repo.full_name -cne $env:GITHUB_REPOSITORY -or
    $event.pull_request.base.repo.full_name -cne $env:GITHUB_REPOSITORY) {
    throw 'REFUS : PR du dépôt et branche cloud dédiée vers dev requises.'
}
$head = (git rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $env:GITHUB_SHA) { throw 'Commit différent du run.' }
$proofDir = Join-Path $env:RUNNER_TEMP 'diskforge-benchmark-proof'
[void](New-Item -ItemType Directory -Path $proofDir -ErrorAction Stop)
$env:CARGO_TARGET_DIR = Join-Path $env:RUNNER_TEMP 'diskforge-benchmark-target'
cargo build --release --locked --manifest-path crates/diskforge-scanner/Cargo.toml --example s6_scan_benchmark
if ($LASTEXITCODE -ne 0) { throw 'Compilation du benchmark échouée.' }
$bench = (Resolve-Path -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release/examples/s6_scan_benchmark.exe')).Path
function New-Prepared([int]$Count) {
    $out = @(& $bench prepare $Count)
    if ($LASTEXITCODE -ne 0 -or $out.Count -ne 1) { throw 'Préparation fixture synthétique échouée.' }
    return [string]$out[0]
}
function Capture-Measurement([string]$Fixture, [int]$Count, [int]$Repeat, [bool]$Partial) {
    $out = if ($Partial) { @(& $bench scan $Fixture --limit 100) } else { @(& $bench scan $Fixture) }
    if ($LASTEXITCODE -ne 0 -or @($out).Count -ne 1) { throw 'Scanner ou contrat benchmark échoué.' }
    $measurement = ($out -join '') | ConvertFrom-Json
    if ($measurement.platform -ne 'windows' -or $measurement.fixture_files -ne $Count -or
        ($Architecture -eq 'arm64' -and $measurement.arch -ne 'aarch64') -or
        ($Architecture -eq 'x64' -and $measurement.arch -ne 'x86_64') -or
        $measurement.scan_ms -lt 0 -or $measurement.aggregate_ms -lt 0) {
        throw 'Mesure incohérente avec le runner.'
    }
    if ($Partial) {
        if ($measurement.complete -or $measurement.entries -gt 100 -or
            $null -ne $measurement.total_logical_bytes -or $measurement.issues -lt 1) {
            throw 'Rapport limité présenté comme complet.'
        }
    } else {
        if (-not $measurement.complete -or $measurement.files -ne $Count -or
            $measurement.total_logical_bytes -ne ($Count * 256) -or $measurement.issues -ne 0) {
            throw 'Contrat inventaire synthétique échoué.'
        }
    }
    [ordered]@{
        commit = $head; run_id = $env:GITHUB_RUN_ID; runner = 'github-hosted-ephemeral';
        arch = $Architecture; image_os = $env:ImageOS; image_version = $env:ImageVersion;
        windows_build = [Environment]::OSVersion.Version.Build;
        cpu_logical_count = [Environment]::ProcessorCount;
        storage_hardware_type = 'unknown'; cache_state = 'not-controlled';
        sample = $Repeat; partial = $Partial; measurement = $measurement
    } | ConvertTo-Json -Compress -Depth 6 | Add-Content -LiteralPath (Join-Path $proofDir 'benchmark.jsonl') -Encoding utf8
    Write-Output ("Fixture $Count, répétition $Repeat : scan {0} ms, agrégats {1} ms, pic résident {2}" -f
        $measurement.scan_ms, $measurement.aggregate_ms, $measurement.peak_resident_bytes)
}
$small = New-Prepared 1000
$large = New-Prepared 25000
foreach ($repeat in 1..3) { Capture-Measurement $small 1000 $repeat $false }
foreach ($repeat in 1..3) { Capture-Measurement $large 25000 $repeat $false }
Capture-Measurement $large 25000 1 $true
@(
    "### Mesures du scanner Windows $Architecture — runner GitHub hébergé"
    "- Six mesures complètes et un cas limité conformes ; voir benchmark.jsonl."
    "- Type de support matériel et état de cache inconnus, aucune conclusion SSD/HDD/USB."
    "- Durée/RAM du seul scanner + agrégats sur fixtures, pas de Tauri ni de vitesse de transfert."
) | Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY -Encoding utf8
