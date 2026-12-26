# Real WebView UIAutomation on hosted runner. NO OS picker or native
# confirmation-dialog claim: only the separate fixed QA controls.
$ErrorActionPreference='Stop'
if ($env:OS -cne 'Windows_NT' -or $env:GITHUB_ACTIONS -cne 'true' -or
    $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or $env:RUNNER_OS -cne 'Windows' -or
    $env:GITHUB_REPOSITORY -cne 'LylianMichel/DiskForge' -or
    $env:GITHUB_REF -cne 'refs/heads/test/P11-019-fileforge-resume-qa' -or
    $env:GITHUB_EVENT_NAME -cne 'push' -or $env:DFU_FILEFORGE_QA_CONTROLS -cne 'hosted-controls-v1') {
    throw 'REFUSED_HOSTED_QA_CONTROLS_SCOPE'
}
$qaId='com.diskforge.qa.fileforge.resume.controls'
$appTitle='DiskForge FileForge — QA CONTROLS (fixtures uniquement)'
$proofDir=Join-Path $env:RUNNER_TEMP 'fileforge-qa-controls-proof'
$binDir=Join-Path $env:GITHUB_WORKSPACE 'src-tauri\target\release'
$profile=Join-Path ([Environment]::GetFolderPath([Environment+SpecialFolder]::LocalApplicationData)) $qaId
$databaseDir=Join-Path $profile 'database'
$database=Join-Path $databaseDir 'fileforge-session.sqlite3'
$fixturesDir=Join-Path $profile 'fixtures'
$selected=Join-Path $fixturesDir 'selected'
$held=Join-Path $fixturesDir 'selected-held'
$proc=$null
$window=$null
$stage='preflight'
$script:uiaOperation='preflight'
$script:uiaControl='none'
$proof=[ordered]@{
    result='NOT_RUN'
    stage=$stage
    input_commit=$env:GITHUB_SHA
    app_id=$qaId
    architecture='arm64'
    runner='github-hosted-windows-arm64'
    session_interactive=[Environment]::UserInteractive
    session_id=[Diagnostics.Process]::GetCurrentProcess().SessionId
    ui_automation=$false
    os_picker='NOT_RUN'
    native_confirmation_dialog='NOT_RUN'
    physical_vhd_usb='NOT_RUN'
    history_favorites_detailed='NOT_RUN'
    steps=[Collections.Generic.List[object]]::new()
    limitation='Vraie WebView et propriétaire natif de fixture; contrôles QA explicites distincts, pas le sélecteur/dialogue système ni le produit.'
}
New-Item -ItemType Directory -Path $proofDir -ErrorAction Stop | Out-Null
function Add-Proof([string]$name,$value){$proof.steps.Add([ordered]@{name=$name;value=$value})|Out-Null}
function Require($condition,[string]$code){if(-not $condition){throw "FAIL:$code"}}
function Unavailable([string]$code){throw "NOT_RUN:$code"}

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
# WebView may replace accessibility nodes on React state transitions. Only
# retry read-only UIA observations after a typed stale-element exception;
# never retry InvokePattern, which could already have consumed a stage.
function Is-StaleElement($exception) {
    for($e=$exception;$null -ne $e;$e=$e.InnerException) {
        if($e.GetType().FullName -eq 'System.Windows.Automation.ElementNotAvailableException'){return $true}
    }
    return $false
}
function Get-Named($scope,[string]$label,[string]$type='Button',[int]$seconds=12) {
    $end=[DateTime]::UtcNow.AddSeconds($seconds)
    $condition=[System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty,$label)
    do {
        $matches=@()
        try {
            $elements=$scope.FindAll([System.Windows.Automation.TreeScope]::Descendants,$condition)
            for($i=0;$i -lt $elements.Count;$i++){
                $element=$elements[$i]
                if ($element.Current.Name -ceq $label -and
                    ($type -eq 'Any' -or $element.Current.ControlType.ProgrammaticName -eq "ControlType.$type") -and
                    $element.Current.IsEnabled) { $matches+=,$element }
            }
        } catch {
            if(-not (Is-StaleElement $_.Exception)){throw}
            Start-Sleep -Milliseconds 250
            continue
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
        Add-Proof 'required-control-no-invoke-pattern' $element.Current.Name
        Unavailable 'UIA-invoke-pattern-unavailable'
    }
    $pattern.Invoke()
}
function Invoke-Button($scope,[string]$label) {
    $script:uiaControl=$label
    $script:uiaOperation='find'
    $element=Get-Named $scope $label
    $script:uiaOperation='invoke-once'
    Invoke-Control $element
    $script:uiaOperation='invoked'
}
# The real UI exposes Double panneau with aria-pressed. WebView UIA can
# map this one workspace-only button to TogglePattern instead of Invoke.
# Never use this helper for consent buttons, never perform a second toggle.
function Enable-DoublePane($scope) {
    $label='Double panneau'
    $script:uiaControl=$label
    $script:uiaOperation='find-workspace-toggle'
    $element=Get-Named $scope $label
    $pattern=$null
    if(-not $element.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern,[ref]$pattern)){
        Unavailable 'double-pane-toggle-pattern-unavailable'
    }
    Require ($pattern.Current.ToggleState -eq [System.Windows.Automation.ToggleState]::Off) 'double-pane-not-initially-off'
    $script:uiaOperation='workspace-toggle-once'
    $pattern.Toggle()
    $script:uiaOperation='observe-workspace-toggle'
    $end=[DateTime]::UtcNow.AddSeconds(12)
    do{
        try{
            $observed=Get-Named $scope $label
            $current=$null
            if($observed.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern,[ref]$current) -and
               $current.Current.ToggleState -eq [System.Windows.Automation.ToggleState]::On){
                Add-Proof 'workspace-double-pane-toggle' 'TogglePattern: Off -> On; exactly one action'
                return
            }
        }catch{
            if(-not (Is-StaleElement $_.Exception)){throw}
        }
        Start-Sleep -Milliseconds 250
    }while([DateTime]::UtcNow -lt $end)
    throw 'FAIL:double-pane-toggle-on-not-observed'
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
    # Evidence may include a nested last_stage object. Parse one complete
    # bounded JSON object from the actual accessibility document, not a mock.
    $match=[regex]::Match($text,'\{\s*"process_id"\s*:',[Text.RegularExpressions.RegexOptions]::None,[TimeSpan]::FromSeconds(1))
    if(-not $match.Success){return $null}
    $start=$match.Index
    $depth=0
    $quoted=$false
    $escape=$false
    $json=$null
    for($i=$start;$i -lt [Math]::Min($text.Length,$start+12000);$i++){
        $char=$text[$i]
        if($quoted){
            if($escape){$escape=$false;continue}
            if($char -eq '\'){$escape=$true;continue}
            if($char -eq '"'){$quoted=$false}
            continue
        }
        if($char -eq '"'){$quoted=$true;continue}
        if($char -eq '{'){$depth++}
        if($char -eq '}'){$depth--;if($depth -eq 0){$json=$text.Substring($start,$i-$start+1);break}}
    }
    if($null -eq $json){return $null}
    try{$e=$json|ConvertFrom-Json}catch{return $null}
    if($e.app_id -cne $qaId -or $e.process_id -ne $process.Id -or $e.scope_configured -ne $true){throw 'FAIL:unexpected-evidence-origin'}
    foreach($key in @('choose_stage','choose_confirm','save_stage','save_confirm','resume_stage','resume_confirm','cancelled','rejected','committed','list','inspect','breadcrumb','close')){
        Require ($null -ne $e.$key -and $e.$key -ge 0 -and $e.$key -is [ValueType]) 'invalid-evidence-counter'
    }
    if($null -ne $e.active_generation){Require ($e.active_generation -cmatch '^root-[0-9]+$') 'invalid-native-generation'}
    return $e
}
function Wait-Evidence($scope,[Diagnostics.Process]$process,[scriptblock]$predicate,[int]$seconds=20){
    $end=[DateTime]::UtcNow.AddSeconds($seconds)
    $observed=$false
    do{
        Invoke-Button $scope 'Relever les compteurs natifs QA'
        Start-Sleep -Milliseconds 350
        $script:uiaOperation='read-evidence'
        try{$e=Read-Evidence $scope $process}
        catch{
            if(-not (Is-StaleElement $_.Exception)){throw}
            $e=$null
        }
        if($null -ne $e){$observed=$true;if(& $predicate $e){return $e}}
        Start-Sleep -Milliseconds 350
    }while([DateTime]::UtcNow -lt $end)
    if(-not $observed){Unavailable 'WebView-evidence-not-readable-through-UIA'}
    if($observed -and $null -ne $e){Add-Proof 'last-observed-evidence' $e}
    throw 'FAIL:observed-native-evidence-did-not-match'
}
function Assert-Initial($e){
    return ($e.choose_stage -eq 0 -and $e.choose_confirm -eq 0 -and $e.save_stage -eq 0 -and $e.save_confirm -eq 0 -and
        $e.resume_stage -eq 0 -and $e.resume_confirm -eq 0 -and $e.cancelled -eq 0 -and $e.rejected -eq 0 -and
        $e.list -eq 0 -and $e.inspect -eq 0 -and $e.breadcrumb -eq 0 -and $e.close -eq 0 -and
        $e.committed -eq 0 -and $null -eq $e.active_generation -and $null -eq $e.last_stage)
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

function Start-Qa{
    $p=Start-Process -FilePath $script:exe -ArgumentList '--qa-controls-v1' -WorkingDirectory $binDir -PassThru
    $script:proc=$p
    $script:window=Get-Window $p $appTitle 25
    Add-Proof 'window-observed' ([ordered]@{pid=$p.Id;title='exact-QA-controls-title';native_uia=$true})
}
function Stop-Qa{
    Require ($null -ne $script:proc) 'no-qa-process'
    Require ($script:proc.CloseMainWindow()) 'graceful-window-close-not-available'
    Require ($script:proc.WaitForExit(15000)) 'qa-process-did-not-close'
    Require ($script:proc.ExitCode -eq 0) 'qa-process-close-exit-code'
    Add-Proof 'graceful-exit' $script:proc.Id
    $script:proc=$null
    $script:window=$null
}
function Optional-Label($scope,[string]$name,[string]$type='Button'){
    try{return Get-Named $scope $name $type 3}
    catch{if($_.Exception.Message.StartsWith('NOT_RUN:')){return $null};throw}
}
function Wait-Resume-Ready{
    $null=Get-Named $window 'Reprendre la session'
}
try{
    if(-not $proof.session_interactive -or $proof.session_id -eq 0){Unavailable 'non-interactive-session'}
    try{
        Add-Type -AssemblyName UIAutomationClient
        Add-Type -AssemblyName UIAutomationTypes
        $desktop=[System.Windows.Automation.AutomationElement]::RootElement
        if($null -eq $desktop){Unavailable 'UIA-desktop-unavailable'}
        $proof.ui_automation=$true
    }catch{Unavailable 'UIA-framework-unavailable'}
    Add-Proof 'preflight' 'interactive session and UIA root available; no app or fixture opened'
    $stage='artifact'
    $script:exe=Join-Path $binDir 'fileforge-resume-qa-controls.exe'
    $meta=Get-Content -LiteralPath (Join-Path $binDir 'fileforge-resume-qa-controls.build-info.json') -Raw|ConvertFrom-Json
    $hash=(Get-FileHash -LiteralPath $script:exe -Algorithm SHA256).Hash
    $shaText=(Get-Content -LiteralPath (Join-Path $binDir 'fileforge-resume-qa-controls.sha256') -Raw).Trim()
    Require ($meta.commit -ceq $env:GITHUB_SHA -and $meta.architecture -ceq 'arm64' -and
        $meta.app_id -ceq $qaId -and $meta.purpose -ceq 'fixture-controls-only; OS_PICKER_NOT_RUN' -and
        $hash -ceq $meta.sha256 -and $shaText -ceq "$hash  fileforge-resume-qa-controls.exe") 'artifact-provenance-mismatch'
    $bytes=[IO.File]::ReadAllBytes($script:exe)
    $offset=[BitConverter]::ToInt32($bytes,0x3c)
    Require ([BitConverter]::ToUInt16($bytes,$offset+4) -eq 0xaa64) 'artifact-machine-not-arm64'
    Add-Proof 'artifact-verified' ([ordered]@{binary_sha256=$hash;commit=$meta.commit;machine='AA64'})
    $stage='fixture'
    Require (-not (Test-Path -LiteralPath $profile) -and @(Get-Process -Name 'fileforge-resume-qa-controls' -ErrorAction SilentlyContinue).Count -eq 0) 'preexisting-qa-profile-or-process'
    & (Join-Path $PSScriptRoot 'Prepare-Fixture.ps1') -Confirm 'QA-CONTROLS-V1'
    Require (-not (Test-Path -LiteralPath $database) -and @(Get-ChildItem -LiteralPath $databaseDir -Force).Count -eq 0) 'db-present-before-app'
    $baselineFixture=Proof-Fixture
    Add-Proof 'fixture-provisioned' $baselineFixture
    $stage='startup'
    Start-Qa
    $pid1=$proc.Id
    $initial=Wait-Evidence $window $proc {param($e) Assert-Initial $e}
    Require (-not (Test-Path -LiteralPath $database)) 'db-created-without-consent'
    Add-Proof 'initial-zero-counters-and-no-db' $initial
    $stage='explicit-fixture-selection'
    Invoke-Button $window 'Choisir la racine FileForge'
    $preview=Wait-Evidence $window $proc {param($e) $e.choose_stage -eq 1 -and $e.choose_confirm -eq 0 -and $e.committed -eq 0 -and $null -eq $e.active_generation}
    Add-Proof 'staged-selection-no-access' $preview
    Invoke-Button $window 'Confirmer fixture selected'
    $first=Wait-Evidence $window $proc {param($e) $e.choose_stage -eq 1 -and $e.choose_confirm -eq 1 -and $e.committed -eq 1 -and $e.list -ge 1 -and $null -ne $e.active_generation}
    $generation1=$first.active_generation
    Add-Proof 'explicit-qa-fixture-selection' $first
    $stage='workspace'
    $favorite=Optional-Label $window 'Favori alpha'
    $folder=Optional-Label $window 'Ouvrir le dossier alpha'
    if($null -ne $favorite -and $null -ne $folder){
        $favoritePattern=$null
        $folderPattern=$null
        if($favorite.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$favoritePattern) -and
           $folder.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$folderPattern)){
            try{
                $favoritePattern.Invoke()
                $folderPattern.Invoke()
                $null=Get-Named $window 'Dossier précédent'
                Invoke-Button $window 'Dossier précédent'
                $null=Get-Named $window 'Dossier suivant'
                Invoke-Button $window 'Dossier suivant'
                $proof.history_favorites_detailed='QA_history_and_favorite_controls_observed'
                Add-Proof 'history-and-favorite-ui-actions' 'favorite-alpha, enter, back, forward'
            }catch{
                if(-not $_.Exception.Message.StartsWith('NOT_RUN:')){throw}
                $proof.history_favorites_detailed='partial_optional_history_UIA_NOT_RUN'
                Add-Proof 'history-and-favorite-ui-actions' 'Optional partial UIA; no history/favorite restoration claim'
            }
        }else{
            Add-Proof 'history-and-favorite-ui-actions' 'NOT_RUN: optional controls lack InvokePattern; no action taken'
        }
    }
    Invoke-Button $window 'Nouvel onglet'
    $null=Get-Named $window 'Onglet 2'
    Enable-DoublePane $window
    Start-Sleep -Milliseconds 1000
    $workspace=Wait-Evidence $window $proc {param($e) $e.list -ge 3 -and $e.committed -eq 1}
    Add-Proof 'second-tab-and-double-pane-commands-observed' $workspace
    $stage='save-cancel'
    Invoke-Button $window 'Enregistrer la session'
    $staged=Wait-Evidence $window $proc {param($e) $e.save_stage -eq 1 -and $e.save_confirm -eq 0 -and $e.last_stage.action -eq 'save'}
    Require ($staged.last_stage.counts.tabs -eq 2 -and $staged.last_stage.counts.right -eq $true) 'workspace-summary-lacks-two-tabs-or-right-pane'
    Require (-not (Test-Path -LiteralPath $database)) 'db-created-at-save-stage'
    Invoke-Button $window 'Annuler contrôle QA'
    $cancelled=Wait-Evidence $window $proc {param($e) $e.cancelled -eq 1 -and $e.save_confirm -eq 0}
    Require (-not (Test-Path -LiteralPath $database)) 'db-created-by-cancelled-save'
    Add-Proof 'save-cancelled-no-db' $cancelled
    $stage='save-confirmed'
    Invoke-Button $window 'Enregistrer la session'
    $stageSave=Wait-Evidence $window $proc {param($e) $e.save_stage -eq 2 -and $e.save_confirm -eq 0 -and $e.last_stage.action -eq 'save'}
    Require ($stageSave.last_stage.id -cne $staged.last_stage.id -and $stageSave.last_stage.counts.tabs -eq 2 -and $stageSave.last_stage.counts.right -eq $true) 'save-summary-or-stage-not-fresh'
    Require (-not (Test-Path -LiteralPath $database)) 'db-created-before-save-confirmation'
    Invoke-Button $window 'Confirmer enregistrement QA'
    $saved=Wait-Evidence $window $proc {param($e) $e.save_stage -eq 2 -and $e.save_confirm -eq 1 -and $e.rejected -eq 0}
    $null=Get-Named $window 'Enregistrer la session'
    $db=Proof-Db
    Add-Proof 'explicit-qa-save-database-created' ([ordered]@{counters=$saved;database=$db})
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
    $previewResume=Wait-Evidence $window $proc {param($e) $e.resume_stage -eq 1 -and $e.resume_confirm -eq 0 -and $e.last_stage.action -eq 'resume'}
    Require ($previewResume.last_stage.counts.tabs -eq 2 -and $previewResume.last_stage.counts.right -eq $true) 'resume-preview-lost-layout'
    Invoke-Button $window 'Annuler contrôle QA'
    $declined=Wait-Evidence $window $proc {param($e) $e.resume_stage -eq 1 -and $e.resume_confirm -eq 0 -and $e.cancelled -eq 1 -and $e.committed -eq 0 -and $null -eq $e.active_generation}
    Wait-Resume-Ready
    $null=Same-Db $db
    Add-Proof 'resume-preview-cancelled-without-access-or-rewrite' $declined
    $stage='wrong-fixture'
    Invoke-Button $window 'Reprendre la session'
    $null=Wait-Evidence $window $proc {param($e) $e.resume_stage -eq 2 -and $e.resume_confirm -eq 0}
    Invoke-Button $window 'Confirmer fixture wrong'
    $refused=Wait-Evidence $window $proc {param($e) $e.resume_stage -eq 2 -and $e.resume_confirm -eq 1 -and $e.rejected -eq 1 -and $e.committed -eq 0 -and $null -eq $e.active_generation}
    Wait-Resume-Ready
    $null=Same-Db $db
    Add-Proof 'wrong-fixture-refused-no-publication-or-rewrite' $refused
    $stage='absent-synthetic-root'
    $selectedInfo=Get-Item -LiteralPath $selected -Force
    Require ($selectedInfo.PSIsContainer -and -not ($selectedInfo.Attributes -band [IO.FileAttributes]::ReparsePoint) -and -not (Test-Path -LiteralPath $held)) 'fixture-rename-scope-refused'
    Rename-Item -LiteralPath $selected -NewName 'selected-held' -ErrorAction Stop
    Require (-not (Test-Path -LiteralPath $selected) -and (Test-Path -LiteralPath $held -PathType Container)) 'fixture-not-absent'
    Invoke-Button $window 'Reprendre la session'
    $null=Wait-Evidence $window $proc {param($e) $e.resume_stage -eq 3 -and $e.resume_confirm -eq 1}
    Invoke-Button $window 'Confirmer fixture selected'
    $missing=Wait-Evidence $window $proc {param($e) $e.resume_stage -eq 3 -and $e.resume_confirm -eq 2 -and $e.rejected -eq 2 -and $e.committed -eq 0 -and $null -eq $e.active_generation}
    Wait-Resume-Ready
    $null=Same-Db $db
    Add-Proof 'absent-synthetic-root-refused-not-VHD-no-rewrite' $missing
    Rename-Item -LiteralPath $held -NewName 'selected' -ErrorAction Stop
    $stage='explicit-resume'
    Invoke-Button $window 'Reprendre la session'
    $previewFinal=Wait-Evidence $window $proc {param($e) $e.resume_stage -eq 4 -and $e.resume_confirm -eq 2}
    Require ($previewFinal.last_stage.counts.tabs -eq 2 -and $previewFinal.last_stage.counts.right -eq $true) 'resume-layout-summary-mismatch'
    Invoke-Button $window 'Confirmer fixture selected'
    $resumed=Wait-Evidence $window $proc {param($e) $e.resume_stage -eq 4 -and $e.resume_confirm -eq 3 -and $e.rejected -eq 2 -and $e.committed -eq 1 -and $e.list -ge 3 -and $null -ne $e.active_generation}
    Require ($resumed.active_generation -cne $generation1) 'old-generation-reused'
    $null=Get-Named $window 'Onglet 2'
    $rightPanel=Optional-Label $window 'Panneau droit FileForge' 'Any'
    $after=Same-Db $db
    Add-Proof 'explicit-qa-resume-fresh-generation-layout-db-unchanged' ([ordered]@{counters=$resumed;database=$after;old_generation=$generation1;two_tabs=$true;right_panel_uia_observed=($null -ne $rightPanel)})
    if($proof.history_favorites_detailed -eq 'QA_history_and_favorite_controls_observed'){
        try{
            Invoke-Button $window 'Onglet 1'
            $null=Get-Named $window 'Dossier précédent'
            Invoke-Button $window 'Dossier précédent'
            $null=Get-Named $window 'Retirer le favori alpha'
            $null=Get-Named $window 'Dossier suivant'
            $proof.history_favorites_detailed='restored_history_and_favorite_UIA_observed'
            Add-Proof 'history-and-favorite-restored' 'tab-one-back/favorite-visible/forward-enabled'
        }catch{
            if(-not $_.Exception.Message.StartsWith('NOT_RUN:')){throw}
            $proof.history_favorites_detailed='partial_UIA_not_observed_after_restore'
        }
    }
    $stage='final-close'
    Invoke-Button $window 'Fermer la racine FileForge'
    $null=Wait-Evidence $window $proc {param($e) $e.close -eq 1 -and $null -eq $e.active_generation}
    Stop-Qa
    $null=Same-Db $db
    $afterFixture=Proof-Fixture
    Require ((ConvertTo-Json -InputObject $afterFixture -Compress) -ceq (ConvertTo-Json -InputObject $baselineFixture -Compress)) 'fixture-manifest-changed'
    Add-Proof 'fixture-hashes-unchanged' $afterFixture
    $proof.result='PASS_HOSTED_FIXED_CONTROLS_GUI'
    $proof.stage='complete'
}catch{
    $message=$_.Exception.Message
    if($message.StartsWith('NOT_RUN:')){$proof.result='NOT_RUN_OR_PARTIAL_GUI';$proof['reason']=$message}
    elseif($message.StartsWith('FAIL:')){$proof.result='FAIL_OBSERVED';$proof['reason']=$message}
    else{
        $proof.result='NOT_RUN_OR_PARTIAL_GUI';$proof['reason']='NOT_RUN:UIAutomation-or-runner-error'
        # Omit raw exception message/stack (may include paths). Only record
        # exact internal control/operation and bounded exception types/codes.
        $types=@()
        for($e=$_.Exception;$null -ne $e -and $types.Count -lt 4;$e=$e.InnerException){
            $types+=,[ordered]@{type=$e.GetType().FullName;hresult=$e.HResult}
        }
        Add-Proof 'uia-failure-diagnostic' ([ordered]@{operation=$script:uiaOperation;control=$script:uiaControl;exceptions=$types})
    }
    $proof.stage=$stage
}finally{
    if($null -ne $proc){
        try{
            $proc.Refresh()
            if(-not $proc.HasExited){
                $null=$proc.CloseMainWindow()
                if(-not $proc.WaitForExit(5000)){$proc.Kill();$null=$proc.WaitForExit(10000)}
                Add-Proof 'cleanup-exact-owned-process' $proc.Id
            }
        }catch{Add-Proof 'cleanup-status' 'owned-process-close-not-verified'}
    }
    if((Test-Path -LiteralPath $held -PathType Container) -and -not (Test-Path -LiteralPath $selected)){
        try{Rename-Item -LiteralPath $held -NewName 'selected' -ErrorAction Stop;Add-Proof 'fixture-name-cleanup' 'restored'}catch{Add-Proof 'fixture-name-cleanup' 'not-restored'}
    }
    $proof|ConvertTo-Json -Depth 15|Set-Content -LiteralPath (Join-Path $proofDir 'proof.json') -Encoding UTF8
    Write-Output ("GUI fixed controls result: "+$proof.result+" / stage: "+$proof.stage)
    if($proof.Contains('reason')){Write-Output $proof.reason}
    Write-Output ("Synthetic evidence steps: "+($proof.steps|ConvertTo-Json -Depth 15 -Compress))
}
if($proof.result -eq 'FAIL_OBSERVED'){exit 1}
if($proof.result -ne 'PASS_HOSTED_FIXED_CONTROLS_GUI'){exit 2}
