# Private reviewed opt-in hosted ARM64 QA preflight only. No WebView2 call,
# controller, UDF, app, COM, account, network, registry write or path discovery.
# No registry value or environment value is emitted. Unknown is nonzero.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-StrictMode -Version Latest

$report = [ordered]@{
  schema = 'DF-WebView2-preflight-v1'
  status = 'UNKNOWN'
  runner_context = $false
  runner_arch = $false
  image_metadata = $false
  image_sha256 = $null
  inspected_overrides_absent = $false
  inspected_policy_roots_absent = $false
  machine_runtime_registration = $false
  no_user_runtime_registration = $false
  machine_runtime_file_arm64 = $false
  machine_runtime_file_sha256 = $null
  recheck = $false
  future_host_authorized = $false
  platform_network_isolation = 'NOT_ATTESTED'
  failure = 'UNEXPECTED'
}
function Digest([byte[]]$bytes) {
  return [Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
}
function NoDocumentedOverrides {
  # Only names corresponding to published WebView2 overrides and debugger controls.
  # Do NOT enumerate the environment or inspect values.
  $names = @(
    'WEBVIEW2_BROWSER_EXECUTABLE_FOLDER','WEBVIEW2_USER_DATA_FOLDER',
    'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','WEBVIEW2_CHANNEL_SEARCH_KIND',
    'WEBVIEW2_RELEASE_CHANNELS','WEBVIEW2_RELEASE_CHANNEL_PREFERENCE',
    'WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER','WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER',
    'COREWEBVIEW2_MAX_INSTANCES'
  )
  foreach ($name in $names) {
    if ($null -ne [Environment]::GetEnvironmentVariable($name, 'Process')) { return $false }
  }
  return $true
}
function NoPolicyRoots {
  # Conservative presence-only check, no key enumeration and no value reads.
  # Even an unrelated existing key => refuse, not alter/remove.
  $roots = @('SOFTWARE\Policies\Microsoft\Edge','SOFTWARE\Policies\Microsoft\EdgeUpdate')
  foreach ($hive in @([Microsoft.Win32.RegistryHive]::LocalMachine,[Microsoft.Win32.RegistryHive]::CurrentUser)) {
    foreach ($view in @([Microsoft.Win32.RegistryView]::Registry64,[Microsoft.Win32.RegistryView]::Registry32)) {
      $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey($hive, $view)
      try {
        foreach ($root in $roots) {
          $key = $base.OpenSubKey($root, $false)
          if ($null -ne $key) { $key.Dispose(); return $false }
        }
      } finally { $base.Dispose() }
    }
  }
  return $true
}
function ReadMachineRuntimeVersion {
  # Microsoft-documented Evergreen registration; exact GUID, pv only, no expansion.
  $client = 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
  $versions = @()
  foreach ($view in @([Microsoft.Win32.RegistryView]::Registry64,[Microsoft.Win32.RegistryView]::Registry32)) {
    $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]::LocalMachine, $view)
    try {
      $key = $base.OpenSubKey($client, $false)
      if ($null -ne $key) {
        try {
          if ($key.GetValueKind('pv') -ne [Microsoft.Win32.RegistryValueKind]::String) { throw 'INVALID_RUNTIME_VERSION' }
          $version = $key.GetValue('pv', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
          if ($version -isnot [string] -or $version -notmatch '^[0-9]{1,6}\.[0-9]{1,6}\.[0-9]{1,6}\.[0-9]{1,6}$' -or [version]$version -le [version]'0.0.0.0') { throw 'INVALID_RUNTIME_VERSION' }
          $versions += $version
        } finally { $key.Dispose() }
      }
    } finally { $base.Dispose() }
  }
  if ($versions.Count -eq 0) { throw 'MISSING_RUNTIME_VERSION' }
  foreach ($version in $versions) {
    if ($version -cne $versions[0]) { throw 'AMBIGUOUS_RUNTIME_VERSION' }
  }
  return $versions[0]
}
function NoUserRuntime {
  $client = 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
  foreach ($view in @([Microsoft.Win32.RegistryView]::Registry64,[Microsoft.Win32.RegistryView]::Registry32)) {
    $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]::CurrentUser, $view)
    try {
      $key = $base.OpenSubKey($client, $false)
      if ($null -ne $key) { $key.Dispose(); return $false }
    } finally { $base.Dispose() }
  }
  return $true
}
function ReadMachineRuntimeFile([string]$version) {
  # Fixed standard machine installation layout only. No alternate/vendor/user path.
  # Version is strict numeric from the exact machine registration.
  if ($version -notmatch '^[0-9]{1,6}\.[0-9]{1,6}\.[0-9]{1,6}\.[0-9]{1,6}$') { throw 'INVALID_RUNTIME_VERSION' }
  $fixed = 'C:\Program Files (x86)'
  if ([Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFilesX86) -ine $fixed) { throw 'NONSTANDARD_MACHINE_PATH' }
  $path = $fixed + '\Microsoft\EdgeWebView\Application\' + $version + '\msedgewebview2.exe'
  # Read only attributes of fixed ancestors; no recursion/listing.
  $ancestors = @('C:\', $fixed, ($fixed + '\Microsoft'),
    ($fixed + '\Microsoft\EdgeWebView'), ($fixed + '\Microsoft\EdgeWebView\Application'),
    ($fixed + '\Microsoft\EdgeWebView\Application\' + $version))
  foreach ($entry in $ancestors) {
    $attr = [IO.File]::GetAttributes($entry)
    if (($attr -band [IO.FileAttributes]::ReparsePoint) -or -not ($attr -band [IO.FileAttributes]::Directory)) { throw 'AMBIGUOUS_MACHINE_PATH' }
  }
  $attr = [IO.File]::GetAttributes($path)
  if (($attr -band [IO.FileAttributes]::ReparsePoint) -or ($attr -band [IO.FileAttributes]::Directory)) { throw 'AMBIGUOUS_MACHINE_PATH' }
  $stream = [IO.File]::Open($path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
  try {
    if ($stream.Length -lt 128 -or $stream.Length -gt 67108864) { throw 'RUNTIME_FILE_SIZE' }
    $reader = [IO.BinaryReader]::new($stream, [Text.Encoding]::UTF8, $true)
    try {
      if ($reader.ReadUInt16() -ne 0x5A4D) { throw 'RUNTIME_FILE_PE' }
      $stream.Position = 0x3c
      $offset = $reader.ReadUInt32()
      if ($offset -lt 0x40 -or $offset -gt ($stream.Length - 26) -or $offset -gt 1048576) { throw 'RUNTIME_FILE_PE' }
      $stream.Position = $offset
      if ($reader.ReadUInt32() -ne 0x00004550 -or $reader.ReadUInt16() -ne 0xAA64) { throw 'NON_NATIVE_RUNTIME_PE' }
      $stream.Position = $offset + 24
      if ($reader.ReadUInt16() -ne 0x020B) { throw 'RUNTIME_FILE_PE' }
    } finally { $reader.Dispose() }
    $stream.Position = 0
    return [Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($stream)).ToLowerInvariant()
  } finally { $stream.Dispose() }
}

# Constant diagnostic codes only. No exception messages, stack, raw paths or env.
try {
  $report.failure = 'RUNNER_CONTEXT'
  if ($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or
      $env:RUNNER_OS -cne 'Windows' -or $env:GITHUB_REPOSITORY -cne 'LylianMichel/DiskForge' -or
      $env:GITHUB_EVENT_NAME -cne 'pull_request' -or $env:GITHUB_HEAD_REF -cne 'test/dfu-020-webview2-preflight-163' -or
      $env:GITHUB_BASE_REF -cne 'dev' -or $env:DF_QA_PREFLIGHT -cne 'REVIEWED_PREFLIGHT_ONLY') { throw 'RUNNER_CONTEXT' }
  $report.runner_context = $true
  $report.failure = 'RUNNER_ARCH'
  if ($env:RUNNER_ARCH -cne 'ARM64' -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -cne 'Arm64' -or
      [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString() -cne 'Arm64') { throw 'RUNNER_ARCH' }
  $report.runner_arch = $true
  $report.failure = 'IMAGE_METADATA'
  if ($env:ImageOS -notmatch '^[A-Za-z0-9_.-]{1,64}$' -or $env:ImageVersion -notmatch '^[A-Za-z0-9_.-]{1,96}$') { throw 'IMAGE_METADATA' }
  $image = $env:ImageOS + ':' + $env:ImageVersion
  $report.image_sha256 = Digest ([Text.Encoding]::UTF8.GetBytes($image))
  $report.image_metadata = $true

  $report.failure = 'DOCUMENTED_OVERRIDE_PRESENT_OR_UNKNOWN'
  if (-not (NoDocumentedOverrides)) { throw 'REFUSE_OVERRIDE' }
  $report.inspected_overrides_absent = $true
  $report.failure = 'POLICY_ROOT_PRESENT_OR_UNKNOWN'
  if (-not (NoPolicyRoots)) { throw 'REFUSE_POLICY' }
  $report.inspected_policy_roots_absent = $true

  $report.failure = 'USER_RUNTIME_PRESENT_OR_UNKNOWN'
  if (-not (NoUserRuntime)) { throw 'REFUSE_USER_RUNTIME' }
  $report.no_user_runtime_registration = $true
  $report.failure = 'MACHINE_RUNTIME_REGISTRATION'
  $version = ReadMachineRuntimeVersion
  $report.machine_runtime_registration = $true
  $report.failure = 'MACHINE_RUNTIME_FILE'
  $digest = ReadMachineRuntimeFile $version
  $report.machine_runtime_file_sha256 = $digest
  $report.machine_runtime_file_arm64 = $true

  $report.failure = 'SNAPSHOT_CHANGED_OR_UNKNOWN'
  if (-not (NoDocumentedOverrides) -or -not (NoPolicyRoots) -or -not (NoUserRuntime) -or
      (ReadMachineRuntimeVersion) -cne $version -or (ReadMachineRuntimeFile $version) -cne $digest) { throw 'REFUSE_CHANGED' }
  $report.recheck = $true
  $report.failure = $null
  # Candidate snapshot ONLY. No UDF created, no COM or host permission.
  $report.status = 'PREFLIGHT_SNAPSHOT_ONLY'
} catch {
  # Deliberately suppress all original exception details.
  $report.status = 'UNKNOWN'
}
[Console]::WriteLine(($report | ConvertTo-Json -Compress))
if ($report.status -cne 'PREFLIGHT_SNAPSHOT_ONLY') { exit 1 }
exit 0
