# Real UI Automation only; hosted runner, synthetic fixture, pinned QA artifact.
# No CDP/devtools, no injected renderer calls, no SendKeys or coordinates.
$ErrorActionPreference = 'Stop'
if ($env:OS -cne 'Windows_NT' -or $env:GITHUB_ACTIONS -cne 'true' -or
    $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or $env:RUNNER_OS -cne 'Windows' -or
    $env:GITHUB_REPOSITORY -cne 'LylianMichel/DiskForge' -or
    $env:GITHUB_REF -cne 'refs/heads/test/P11-019-fileforge-resume-qa' -or
    $env:GITHUB_EVENT_NAME -cne 'push' -or $env:DFU_FILEFORGE_QA_GUI -cne 'hosted-qa-v1') {
    throw 'REFUSED_HOSTED_QA_SCOPE'
}
$qaId = 'com.diskforge.qa.fileforge.resume'
$expectedCommit = '7ba5372448c78c1d05ae8675a28e767dd1e45130'
$expectedArchiveSha = '021a4e41255138fa2ec06eed8fb5f8ffede1d47d76090b9a8c228bcf0e044584'
$appTitle = 'DiskForge FileForge — QA FICTIVE (pas le produit)'
$pickerTitle = "FileForge — choisissez à nouveau exactement le dossier d’origine"
$saveTitle = "FileForge — confirmation de l’enregistrement de session"
$resumeTitle = 'FileForge — reprendre la session enregistrée'
$proofDir = Join-Path $env:RUNNER_TEMP 'fileforge-qa-gui-proof'
$download = Join-Path $env:RUNNER_TEMP 'fileforge-qa-gui-download'
$binDir = Join-Path $env:RUNNER_TEMP 'fileforge-qa-gui-binary'
$profile = Join-Path ([Environment]::GetFolderPath([Environment+SpecialFolder]::LocalApplicationData)) $qaId
$databaseDir = Join-Path $profile 'database'
$database = Join-Path $databaseDir 'fileforge-session.sqlite3'
$fixturesDir = Join-Path $profile 'fixtures'
$selected = Join-Path $fixturesDir 'selected'
$wrong = Join-Path $fixturesDir 'wrong'
$proc = $null
$window = $null
$stage = 'preflight'
$proof = [ordered]@{
    result = 'NOT_RUN'
    stage = $stage
    input_commit = $expectedCommit
    artifact_id = 17911450463
    archive_sha256 = $expectedArchiveSha
    architecture = 'arm64'
    app_id = $qaId
    runner = 'github-hosted-windows-arm64'
    session_interactive = [Environment]::UserInteractive
    session_id = [Diagnostics.Process]::GetCurrentProcess().SessionId
    ui_automation = $false
    no_real_data = $true
    physical_vhd = 'NOT_RUN'
    history_favorites_detailed = 'NOT_RUN'
    steps = [Collections.Generic.List[object]]::new()
    limitation = 'Runner Windows prééquipé, pas un PC utilisateur ni une VM vierge. UIAutomation réelle seulement.'
}
New-Item -ItemType Directory -Path $proofDir -ErrorAction Stop | Out-Null
function Add-Proof([string]$name, $value) {
    $proof.steps.Add([ordered]@{ name=$name; value=$value }) | Out-Null
}
function Require($condition, [string]$code) {
    if (-not $condition) { throw "FAIL:$code" }
}
function Unavailable([string]$code) { throw "NOT_RUN:$code" }

function Get-Window([Diagnostics.Process]$process,[string]$title,[int]$seconds=20) {
    $end=[DateTime]::UtcNow.AddSeconds($seconds)
    do {
        $process.Refresh()
        if ($process.HasExited) { throw 'FAIL:qa-process-exited' }
        $desktop=[System.Windows.Automation.AutomationElement]::RootElement
        $condition=[System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::ProcessIdProperty,$process.Id)
        $elements=$desktop.FindAll([System.Windows.Automation.TreeScope]::Children,$condition)
        for($i=0;$i -lt $elements.Count;$i++){
            $element=$elements[$i]
            if ($element.Current.Name -ceq $title) { return $element }
        }
        Start-Sleep -Milliseconds 250
    } while ([DateTime]::UtcNow -lt $end)
    Unavailable 'native-window-or-dialog-not-observed'
}
function Get-Named($scope,[string]$label,[string]$type='Button',[int]$seconds=12) {
    $end=[DateTime]::UtcNow.AddSeconds($seconds)
    $condition=[System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty,$label)
    do {
        $matches=@()
        $elements=$scope.FindAll([System.Windows.Automation.TreeScope]::Descendants,$condition)
        for($i=0;$i -lt $elements.Count;$i++){
            $element=$elements[$i]
            if ($element.Current.Name -ceq $label -and
                ($type -eq 'Any' -or $element.Current.ControlType.ProgrammaticName -eq "ControlType.$type") -and
                $element.Current.IsEnabled) { $matches+=,$element }
        }
        if($matches.Count -eq 1){ return $matches[0] }
        if($matches.Count -gt 1){ Unavailable 'ambiguous-UIA-control' }
        Start-Sleep -Milliseconds 250
    } while ([DateTime]::UtcNow -lt $end)
    Unavailable 'expected-UIA-control-unavailable'
}
function Invoke-Control($element) {
    $pattern=$null
    if(-not $element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$pattern)){
        Unavailable 'UIA-invoke-pattern-unavailable'
    }
    $pattern.Invoke()
}
function Invoke-Button($scope,[string]$label) {
    Invoke-Control (Get-Named $scope $label)
}
# Some Win32 common-dialog footer controls are not enumerated in the normal
# UIA tree. Locate only the standard child ID through read-only Win32 APIs,
# then require its actual UIAutomation InvokePattern; never send window
# messages, key events or coordinates.
function Locate-NativeDialogButtonUia($dialog,[string]$id,[string[]]$names) {
    $dialogHwnd=[IntPtr]::new([int]$dialog.Current.NativeWindowHandle)
    if($dialogHwnd -eq [IntPtr]::Zero){return $null}
    [uint32]$owner=0
    $null=[FixtureDialogLookup]::GetWindowThreadProcessId($dialogHwnd,[ref]$owner)
    if($owner -ne $proc.Id){return $null}
    $child=[FixtureDialogLookup]::GetDlgItem($dialogHwnd,[int]$id)
    if($child -eq [IntPtr]::Zero -or -not [FixtureDialogLookup]::IsChild($dialogHwnd,$child) -or
        -not [FixtureDialogLookup]::IsWindowVisible($child) -or -not [FixtureDialogLookup]::IsWindowEnabled($child)){return $null}
    [uint32]$childOwner=0
    $null=[FixtureDialogLookup]::GetWindowThreadProcessId($child,[ref]$childOwner)
    if($childOwner -ne $owner){return $null}
    $class=[Text.StringBuilder]::new(80)
    $caption=[Text.StringBuilder]::new(100)
    $null=[FixtureDialogLookup]::GetClassName($child,$class,$class.Capacity)
    $null=[FixtureDialogLookup]::GetWindowText($child,$caption,$caption.Capacity)
    $label=$caption.ToString().Replace('&','')
    if($class.ToString() -ine 'Button' -or $names -notcontains $label){return $null}
    try {
        $element=[System.Windows.Automation.AutomationElement]::FromHandle($child)
        if($null -eq $element -or $element.Current.ProcessId -ne $owner -or
            $element.Current.ControlType -ne [System.Windows.Automation.ControlType]::Button -or
            $names -notcontains $element.Current.Name.Replace('&','') -or -not $element.Current.IsEnabled){return $null}
        $pattern=$null
        if(-not $element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$pattern)){return $null}
        Add-Proof 'dialog-button-located-by-HWND-and-UIAutomation' ([ordered]@{standard_id=$id;caption=$label})
        return $element
    } catch {return $null}
}
function Dialog-Button($dialog,[string]$id,[string[]]$names) {
    $end=[DateTime]::UtcNow.AddSeconds(6)
    $inventory=@()
    do{
        $matches=@()
        $inventory=@()
        foreach($type in @([System.Windows.Automation.ControlType]::Button,[System.Windows.Automation.ControlType]::SplitButton)){
            $condition=[System.Windows.Automation.PropertyCondition]::new(
                [System.Windows.Automation.AutomationElement]::ControlTypeProperty,$type)
            $elements=$dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants,$condition)
            for($i=0;$i -lt [Math]::Min(30,$elements.Count);$i++){
                $e=$elements[$i]
                $label=$e.Current.Name
                if($label.Length -le 100 -and $label -notmatch '^[A-Za-z]:\\|^\\\\'){
                    $inventory+=,[ordered]@{name=$label;id=$e.Current.AutomationId;type=$e.Current.ControlType.ProgrammaticName;enabled=$e.Current.IsEnabled}
                }
                if($names -contains $label -and $e.Current.IsEnabled){ $matches+=,$e }
            }
        }
        $preferred=@($matches|Where-Object {$_.Current.AutomationId -ceq $id})
        if($preferred.Count -eq 1){Invoke-Control $preferred[0];return}
        if($preferred.Count -eq 0 -and $matches.Count -eq 1){Invoke-Control $matches[0];return}
        if($preferred.Count -gt 1 -or $matches.Count -gt 1){Unavailable 'ambiguous-dialog-confirmation-controls'}
        Start-Sleep -Milliseconds 250
    }while([DateTime]::UtcNow -lt $end)
    Add-Proof 'native-dialog-control-inventory' $inventory
    Write-Output ("Observed same-process dialog controls: "+(ConvertTo-Json -InputObject $inventory -Compress))
    $native=Locate-NativeDialogButtonUia $dialog $id $names
    if($null -ne $native){Invoke-Control $native;return}
    Unavailable 'exact-dialog-button-unavailable'
}
function Select-Fixture($dialog,[string]$fixture) {
    Require ($fixture -ceq $selected -or $fixture -ceq $wrong) 'fixture-selection-outside-allowlist'
    $condition=[System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty,'1001')
    $elements=$dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants,$condition)
    $matches=@()
    for($i=0;$i -lt $elements.Count;$i++){
        $e=$elements[$i]
        if($e.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit -and $e.Current.IsEnabled){$matches+=,$e}
    }
    if($matches.Count -eq 1){
        $value=$null
        if(-not $matches[0].TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern,[ref]$value) -or $value.Current.IsReadOnly){
            Unavailable 'folder-edit-UIA-value-pattern-unavailable'
        }
        $matches[0].SetFocus()
        $value.SetValue($fixture)
        Require ($value.Current.Value -ceq $fixture) 'fixture-edit-value-not-confirmed'
        Add-Proof 'native-picker-input' 'exact-fixture-value-confirmed'
    } else {
        # Only the fixture folder item inside the verified native picker.
        $name=Split-Path -Leaf $fixture
        $item=Get-Named $dialog $name 'ListItem' 5
        $selection=$null
        if(-not $item.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern,[ref]$selection)){
            Unavailable 'folder-item-selection-pattern-unavailable'
        }
        $selection.Select()
        Require ($selection.Current.IsSelected) 'fixture-item-not-selected'
        Add-Proof 'native-picker-input' 'exact-fixture-item-selected'
    }
    Dialog-Button $dialog '1' @('Select Folder','Sélectionner un dossier','Sélectionner le dossier','Choose Folder','Open','Ouvrir','Select','Sélectionner','OK')
}
function Get-EvidenceText($scope) {
    $pattern=$null
    $parts=[Collections.Generic.List[string]]::new()
    $condition=[System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,[System.Windows.Automation.ControlType]::Document)
    $docs=$scope.FindAll([System.Windows.Automation.TreeScope]::Descendants,$condition)
    for($i=0;$i -lt [Math]::Min(4,$docs.Count);$i++){
        $pattern=$null
        if($docs[$i].TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern,[ref]$pattern)){
            $parts.Add($pattern.DocumentRange.GetText(32000)) | Out-Null
        }
    }
    $condition=[System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,[System.Windows.Automation.ControlType]::Text)
    $items=$scope.FindAll([System.Windows.Automation.TreeScope]::Descendants,$condition)
    for($i=0;$i -lt [Math]::Min(400,$items.Count);$i++){
        $name=$items[$i].Current.Name
        if($name.Length -lt 32000){$parts.Add($name) | Out-Null}
    }
    return ($parts -join "`n")
}
function Read-Evidence($scope,[Diagnostics.Process]$process) {
    $text=Get-EvidenceText $scope
    $match=[regex]::Match($text,'(?s)\{\s*"process_id"\s*:\s*\d+[^{}]{0,8000}?"active_generation"\s*:\s*(?:null|"root-[0-9]+")\s*\}',[Text.RegularExpressions.RegexOptions]::None,[TimeSpan]::FromSeconds(1))
    if(-not $match.Success){return $null}
    try {$e=$match.Value | ConvertFrom-Json} catch {return $null}
    if($e.app_id -cne $qaId -or $e.process_id -ne $process.Id -or $e.scope_configured -ne $true){throw 'FAIL:unexpected-evidence-origin'}
    foreach($key in @('choose','preview','summary','picker','refused_selection','save','save_confirmed','list','inspect','breadcrumb','close','committed')){
        Require ($null -ne $e.$key -and $e.$key -ge 0 -and $e.$key -is [ValueType]) 'invalid-evidence-counter'
    }
    if($null -ne $e.active_generation){ Require ($e.active_generation -cmatch '^root-[0-9]+$') 'invalid-native-generation' }
    return $e
}
function Wait-Evidence($scope,[Diagnostics.Process]$process,[scriptblock]$predicate,[int]$seconds=20) {
    $end=[DateTime]::UtcNow.AddSeconds($seconds)
    $observed=$false
    do{
        Invoke-Button $scope 'Relever les compteurs natifs QA'
        Start-Sleep -Milliseconds 350
        $e=Read-Evidence $scope $process
        if($null -ne $e){
            $observed=$true
            if(& $predicate $e){return $e}
        }
        Start-Sleep -Milliseconds 350
    }while([DateTime]::UtcNow -lt $end)
    if(-not $observed){Unavailable 'WebView-evidence-not-readable-through-UIA'}
    throw 'FAIL:observed-native-evidence-did-not-match'
}
function Assert-Initial($e) {
    return ($e.choose -eq 0 -and $e.preview -eq 0 -and $e.summary -eq 0 -and $e.picker -eq 0 -and
        $e.save -eq 0 -and $e.save_confirmed -eq 0 -and $e.list -eq 0 -and $e.inspect -eq 0 -and
        $e.breadcrumb -eq 0 -and $e.close -eq 0 -and $e.committed -eq 0 -and $null -eq $e.active_generation)
}
function Proof-Db {
    Require (Test-Path -LiteralPath $database -PathType Leaf) 'session-db-missing-after-confirmed-save'
    $item=Get-Item -LiteralPath $database -Force
    Require (-not ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) 'session-db-reparse-refused'
    Require (@(Get-ChildItem -LiteralPath $databaseDir -Force).Count -eq 1) 'unexpected-session-sidecar'
    return [ordered]@{sha256=(Get-FileHash -LiteralPath $database -Algorithm SHA256).Hash; length=$item.Length; modified=$item.LastWriteTimeUtc.ToString('o')}
}
function Proof-Fixture {
    $relative=@('selected\alpha\nested\qa-sentinel-alpha.txt','selected\beta\qa-sentinel-beta.txt','selected\gamma\qa-sentinel-gamma.txt','wrong\alpha\nested\qa-sentinel-wrong.txt')
    $list=@()
    foreach($name in $relative){
        $file=Join-Path $fixturesDir $name
        $item=Get-Item -LiteralPath $file -Force
        Require (-not $item.PSIsContainer -and -not ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) 'fixture-file-not-ordinary'
        $list+=,[ordered]@{fixture=$name;length=$item.Length;sha256=(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash}
    }
    return $list
}
function Same-Db($baseline) {
    $current=Proof-Db
    Require ($current.sha256 -ceq $baseline.sha256 -and $current.length -eq $baseline.length -and $current.modified -ceq $baseline.modified) 'session-db-changed-without-save'
    return $current
}
function Start-Qa {
    $p=Start-Process -FilePath $script:exe -ArgumentList '--qa-fixture-v1' -WorkingDirectory $binDir -PassThru
    $script:proc=$p
    $script:window=Get-Window $p $appTitle 25
    Add-Proof 'window-observed' ([ordered]@{pid=$p.Id;title='exact-QA-title';native_uia=$true})
}
function Stop-Qa {
    Require ($null -ne $script:proc) 'no-qa-process'
    Require ($script:proc.CloseMainWindow()) 'graceful-window-close-not-available'
    Require ($script:proc.WaitForExit(15000)) 'qa-process-did-not-close'
    Require ($script:proc.ExitCode -eq 0) 'qa-process-close-exit-code'
    Add-Proof 'graceful-exit' $script:proc.Id
    $script:proc=$null
    $script:window=$null
}

try {
    if(-not $proof.session_interactive -or $proof.session_id -eq 0){Unavailable 'non-interactive-session'}
    try{
        Add-Type -AssemblyName UIAutomationClient
        Add-Type -AssemblyName UIAutomationTypes
        Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class FixtureDialogLookup {
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr hDlg, int id);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] public static extern bool IsChild(IntPtr parent, IntPtr child);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] public static extern bool IsWindowEnabled(IntPtr hWnd);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder value, int capacity);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder value, int capacity);
}
'@
        $desktop=[System.Windows.Automation.AutomationElement]::RootElement
        if($null -eq $desktop){Unavailable 'UIA-desktop-unavailable'}
        $proof.ui_automation=$true
    }catch{Unavailable 'UIA-framework-unavailable'}
    Add-Proof 'preflight' 'interactive session and UIA root available; no application or fixture opened'
    $stage='artifact'
    $files=@(Get-ChildItem -LiteralPath $download -File -Force)
    Require ($files.Count -eq 1) 'expected-one-raw-artifact'
    Require ((Get-FileHash -LiteralPath $files[0].FullName -Algorithm SHA256).Hash.ToLowerInvariant() -ceq $expectedArchiveSha) 'artifact-zip-hash-mismatch'
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive=[IO.Compression.ZipFile]::OpenRead($files[0].FullName)
    try{
        $names=@($archive.Entries | ForEach-Object {$_.FullName})
        $exact=@('fileforge-resume-qa.exe','fileforge-resume-qa.sha256','fileforge-resume-qa.build-info.json')
        Require ($names.Count -eq 3 -and @($names | Where-Object {$_ -cnotin $exact}).Count -eq 0 -and @($names|Sort-Object -Unique).Count -eq 3) 'unexpected-artifact-entries'
    }finally{$archive.Dispose()}
    New-Item -ItemType Directory -Path $binDir -ErrorAction Stop | Out-Null
    [IO.Compression.ZipFile]::ExtractToDirectory($files[0].FullName,$binDir)
    $script:exe=Join-Path $binDir 'fileforge-resume-qa.exe'
    $meta=Get-Content -LiteralPath (Join-Path $binDir 'fileforge-resume-qa.build-info.json') -Raw | ConvertFrom-Json
    $hash=(Get-FileHash -LiteralPath $script:exe -Algorithm SHA256).Hash
    $shaText=(Get-Content -LiteralPath (Join-Path $binDir 'fileforge-resume-qa.sha256') -Raw).Trim()
    Require ($meta.commit -ceq $expectedCommit -and $meta.architecture -ceq 'arm64' -and
        $meta.app_id -ceq $qaId -and $meta.purpose -ceq 'fixture-only; GUI_NOT_RUN' -and
        $hash -ceq $meta.sha256 -and $shaText -ceq "$hash  fileforge-resume-qa.exe") 'artifact-provenance-mismatch'
    $bytes=[IO.File]::ReadAllBytes($script:exe)
    $offset=[BitConverter]::ToInt32($bytes,0x3c)
    Require ([BitConverter]::ToUInt16($bytes,$offset+4) -eq 0xaa64) 'artifact-machine-not-arm64'
    Add-Proof 'artifact-verified' ([ordered]@{binary_sha256=$hash;commit=$meta.commit;machine='AA64'})
    $stage='fixture'
    Require (-not (Test-Path -LiteralPath $profile) -and @(Get-Process -Name 'fileforge-resume-qa' -ErrorAction SilentlyContinue).Count -eq 0) 'preexisting-qa-profile-or-process'
    & (Join-Path $PSScriptRoot 'Prepare-Fixture.ps1') -Confirm 'QA-FIXTURE-V1' -HostedFixture
    Require (-not (Test-Path -LiteralPath $database) -and @(Get-ChildItem -LiteralPath $databaseDir -Force).Count -eq 0) 'db-present-before-app'
    $baselineFixture=Proof-Fixture
    Add-Proof 'fixture-provisioned' $baselineFixture
    $stage='startup'
    Start-Qa
    $pid1=$proc.Id
    $initial=Wait-Evidence $window $proc {param($e) Assert-Initial $e}
    Require (-not (Test-Path -LiteralPath $database)) 'db-created-without-consent'
    Add-Proof 'initial-zero-counters-and-no-db' $initial
    $stage='selection'
    Invoke-Button $window 'Choisir la racine FileForge'
    $dialog=Get-Window $proc $pickerTitle
    Select-Fixture $dialog $selected
    $first=Wait-Evidence $window $proc {param($e) $e.choose -eq 1 -and $e.picker -eq 1 -and $e.committed -eq 1 -and $e.list -ge 1 -and $null -ne $e.active_generation}
    $generation1=$first.active_generation
    Add-Proof 'fresh-selection' $first
    $stage='workspace'
    Invoke-Button $window 'Nouvel onglet'
    $null=Get-Named $window 'Onglet 2'
    Invoke-Button $window 'Double panneau'
    $workspace=Wait-Evidence $window $proc {param($e) $e.list -ge 3 -and $e.committed -eq 1}
    Add-Proof 'second-tab-and-double-pane-commands-observed' $workspace
    $stage='save'
    Invoke-Button $window 'Enregistrer la session'
    $dialog=Get-Window $proc $saveTitle
    Dialog-Button $dialog '1' @('OK')
    $saved=Wait-Evidence $window $proc {param($e) $e.save -eq 1 -and $e.save_confirmed -eq 1}
    $end=[DateTime]::UtcNow.AddSeconds(12)
    do{if(Test-Path -LiteralPath $database -PathType Leaf){break};Start-Sleep -Milliseconds 250}while([DateTime]::UtcNow -lt $end)
    $null=Get-Named $window 'Enregistrer la session'
    $db=Proof-Db
    Add-Proof 'explicit-save' ([ordered]@{counters=$saved;database=$db})
    $stage='close-restart'
    Invoke-Button $window 'Fermer la racine FileForge'
    $closed=Wait-Evidence $window $proc {param($e) $e.close -eq 1 -and $null -eq $e.active_generation}
    Add-Proof 'root-closed' $closed
    Stop-Qa
    $null=Same-Db $db
    Start-Qa
    Require ($proc.Id -ne $pid1) 'restart-pid-not-distinct'
    $zero=Wait-Evidence $window $proc {param($e) Assert-Initial $e}
    $null=Same-Db $db
    Add-Proof 'new-process-zero-counters-db-unchanged' $zero
    $stage='declined-resume'
    Invoke-Button $window 'Reprendre la session'
    $dialog=Get-Window $proc $resumeTitle
    Dialog-Button $dialog '2' @('Cancel','Annuler')
    $declined=Wait-Evidence $window $proc {param($e) $e.preview -eq 1 -and $e.summary -eq 1 -and $e.picker -eq 0 -and $e.committed -eq 0 -and $null -eq $e.active_generation}
    $null=Get-Named $window 'Reprendre la session'
    $null=Same-Db $db
    Add-Proof 'declined-summary-no-picker-or-rewrite' $declined
    $stage='wrong-fixture'
    Invoke-Button $window 'Reprendre la session'
    $dialog=Get-Window $proc $resumeTitle
    Dialog-Button $dialog '1' @('OK')
    $dialog=Get-Window $proc $pickerTitle
    Select-Fixture $dialog $wrong
    $refused=Wait-Evidence $window $proc {param($e) $e.preview -eq 2 -and $e.summary -eq 2 -and $e.picker -eq 1 -and $e.committed -eq 0 -and $null -eq $e.active_generation}
    $null=Get-Named $window 'Reprendre la session'
    $nativeText=Get-EvidenceText $window
    if(-not $nativeText.Contains('Reprise indisponible')){Unavailable 'wrong-fixture-refusal-message-not-readable'}
    $null=Same-Db $db
    Add-Proof 'wrong-fixture-no-publication-or-rewrite' $refused
    $stage='explicit-resume'
    Invoke-Button $window 'Reprendre la session'
    $dialog=Get-Window $proc $resumeTitle
    Dialog-Button $dialog '1' @('OK')
    $dialog=Get-Window $proc $pickerTitle
    Select-Fixture $dialog $selected
    $resumed=Wait-Evidence $window $proc {param($e) $e.preview -eq 3 -and $e.summary -eq 3 -and $e.picker -eq 2 -and $e.committed -eq 1 -and $e.list -ge 3 -and $null -ne $e.active_generation}
    Require ($resumed.active_generation -cne $generation1) 'old-generation-reused'
    $null=Get-Named $window 'Onglet 2'
    $null=Get-Named $window 'Panneau droit FileForge' 'Any'
    $after=Same-Db $db
    Add-Proof 'explicit-resume-fresh-generation-layout-db-unchanged' ([ordered]@{counters=$resumed;database=$after;old_generation=$generation1;two_tabs=$true;right_panel=$true})
    $stage='final-close'
    Invoke-Button $window 'Fermer la racine FileForge'
    $null=Wait-Evidence $window $proc {param($e) $e.close -eq 1 -and $null -eq $e.active_generation}
    Stop-Qa
    $null=Same-Db $db
    $afterFixture=Proof-Fixture
    Require ((ConvertTo-Json -InputObject $afterFixture -Compress) -ceq (ConvertTo-Json -InputObject $baselineFixture -Compress)) 'fixture-manifest-changed'
    Add-Proof 'fixture-hashes-unchanged' $afterFixture
    $proof.result='PASS_HOSTED_GUI_MINIMAL'
    $proof.stage='complete'
} catch {
    $message=$_.Exception.Message
    if($message.StartsWith('NOT_RUN:')){
        $proof.result='NOT_RUN_OR_PARTIAL_GUI'
        $proof['reason']=$message
    } elseif($message.StartsWith('FAIL:')){
        $proof.result='FAIL_OBSERVED'
        $proof.reason=$message
    } else {
        # No raw exception/path passed through to proof.
        $proof.result='NOT_RUN_OR_PARTIAL_GUI'
        $proof['reason']='NOT_RUN:UIAutomation-or-runner-error'
    }
    $proof.stage=$stage
} finally {
    if($null -ne $proc){
        try {
            $proc.Refresh()
            if(-not $proc.HasExited){
                # Only the exact process started by this script.
                $null=$proc.CloseMainWindow()
                if(-not $proc.WaitForExit(5000)){ $proc.Kill(); $null=$proc.WaitForExit(10000) }
                Add-Proof 'cleanup-exact-owned-process' $proc.Id
            }
        } catch { Add-Proof 'cleanup-status' 'owned-process-close-not-verified' }
    }
    $proof | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $proofDir 'proof.json') -Encoding UTF8
    Write-Output ("GUI recipe result: "+$proof.result+" / stage: "+$proof.stage)
    if($proof.Contains('reason')){Write-Output $proof.reason}
    # All steps contain only the synthetic profile/fixture identifiers, counters
    # and hashes (never real paths or raw accessibility trees).
    Write-Output ("Synthetic evidence steps: "+($proof.steps|ConvertTo-Json -Depth 10 -Compress))
}
if($proof.result -eq 'FAIL_OBSERVED'){exit 1}
# NOT_RUN/partial is also non-green; proof distinguishes environment from observed failure.
if($proof.result -ne 'PASS_HOSTED_GUI_MINIMAL'){exit 2}
