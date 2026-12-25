# Windows PowerShell (desktop CLR), MTA. Only the gated hosted runner runs this.
# No debugging port, new IPC, external connection, install, or real user access.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$stage = 'autorisation hosted'
$app = $null
if ($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or
    $env:RUNNER_OS -cne 'Windows' -or $env:RUNNER_ARCH -cne 'ARM64' -or
    $env:GITHUB_EVENT_NAME -cne 'pull_request' -or
    $env:GITHUB_HEAD_REF -cne 'test/P11-015-016-hosted-ui-smoke' -or
    $env:DF_HOSTED_UI_FIXTURE -cne 'read-only-ui-v1') {
    throw 'REFUS : recette uniquement sur la branche dédiée du runner Windows hébergé.'
}

# Names are fixed from the app's accessibility tree, not arbitrary scripts/text.
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class HostedUiDesktop {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint f);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint f);
    [DllImport("user32.dll", SetLastError=true)] public static extern IntPtr OpenInputDesktop(uint f, bool inherit, uint access);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] public static extern bool CloseDesktop(IntPtr h);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool GetUserObjectInformation(IntPtr h, int index, StringBuilder value, uint bytes, out uint needed);
    public static bool DefaultDesktop() {
        IntPtr d=OpenInputDesktop(0,false,1); // DESKTOP_READOBJECTS only
        if(d==IntPtr.Zero) return false;
        try { var s=new StringBuilder(128); uint n;
            return GetUserObjectInformation(d,2,s,256,out n) && s.ToString()=="Default";
        } finally { CloseDesktop(d); }
    }
}
'@

function Require-Interactive {
    if (-not [Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0 -or
        -not [HostedUiDesktop]::DefaultDesktop()) {
        throw 'NON VALIDÉ : aucun bureau interactif déverrouillé au runner.'
    }
}
function ByName([string]$name, $kind = $null) {
    $nameCondition = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $name)
    if ($null -eq $kind) { return $nameCondition }
    $kindCondition = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, $kind)
    return [Windows.Automation.AndCondition]::new($nameCondition, $kindCondition)
}
function Wait-One($root, $condition, [bool]$unique = $true) {
    $until = [DateTime]::UtcNow.AddSeconds(15)
    do {
        try {
            $hits = $root.FindAll([Windows.Automation.TreeScope]::Descendants, $condition)
            if ($hits.Count -gt 0 -and (-not $unique -or $hits.Count -eq 1)) { return $hits.Item(0) }
        } catch [Windows.Automation.ElementNotAvailableException] { }
        Start-Sleep -Milliseconds 150
    } until ([DateTime]::UtcNow -ge $until)
    throw 'NON VALIDÉ : élément UIA exact absent ou ambigu.'
}
function Find-AppControl([string]$name, $kind = [Windows.Automation.ControlType]::Button) {
    return Wait-One $script:window (ByName $name $kind)
}
function Invoke-Exact($element) {
    if (-not $element.Current.IsEnabled) { throw 'NON VALIDÉ : commande UI désactivée.' }
    ([Windows.Automation.InvokePattern]$element.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)).Invoke()
}
function Click-Button([string]$name) { Invoke-Exact (Find-AppControl $name) }
function Observe([string]$name) { $null = Wait-One $script:window (ByName $name) $false }
function Disabled([string]$name) {
    if ((Find-AppControl $name).Current.IsEnabled) { throw 'NON VALIDÉ : commande devrait être désactivée.' }
}
function Enabled([string]$name) {
    if (-not (Find-AppControl $name).Current.IsEnabled) { throw 'NON VALIDÉ : commande devrait être disponible.' }
}
function Is-InApp($element) {
    $walker = [Windows.Automation.TreeWalker]::ControlViewWalker
    $target = [string]::Join(',', $script:window.GetRuntimeId())
    for ($i=0; $i -lt 64 -and $null -ne $element; $i++) {
        if ([string]::Join(',', $element.GetRuntimeId()) -ceq $target) { return $true }
        $element = $walker.GetParent($element)
    }
    return $false
}
function Require-Focus([string]$name) {
    $until=[DateTime]::UtcNow.AddSeconds(5)
    do {
        Require-Interactive
        if ([HostedUiDesktop]::GetAncestor([HostedUiDesktop]::GetForegroundWindow(),3) -ne $script:hwnd) {
            throw "NON VALIDÉ : la fenêtre DiskForge n’est pas au premier plan."
        }
        $focused = [Windows.Automation.AutomationElement]::FocusedElement
        if ($null -ne $focused -and (Is-InApp $focused) -and $focused.Current.Name -ceq $name -and
            $focused.Current.ControlType -eq [Windows.Automation.ControlType]::Button -and -not $focused.Current.IsOffscreen) { return }
        Start-Sleep -Milliseconds 100
    } until ([DateTime]::UtcNow -ge $until)
    throw 'NON VALIDÉ : focus clavier réel non observé dans DiskForge.'
}
function Arrow-Key([string]$from, [string]$to, [string]$key) {
    if ($key -cnotin @('{RIGHT}', '{HOME}', '{END}')) { throw 'Touche hors fixture.' }
    Require-Focus $from
    # No text, path, commands, shortcuts or OS keys are injected: only navigation.
    [System.Windows.Forms.SendKeys]::SendWait($key)
    Require-Focus $to
}

try {
    $stage = 'préflight interactif et identité artefact'
    Require-Interactive
    if ([Threading.Thread]::CurrentThread.GetApartmentState() -ne [Threading.ApartmentState]::MTA) { throw 'NON VALIDÉ : UIA doit être exécutée en MTA.' }
    $exe = (Resolve-Path -LiteralPath (Join-Path $env:GITHUB_WORKSPACE 'src-tauri/target/release/diskforge.exe')).Path
    $buildDir = Split-Path -Parent $exe
    $build = Get-Content -Raw -LiteralPath (Join-Path $buildDir 'diskforge.build-info.json') | ConvertFrom-Json
    $actualCommit = (git -C $env:GITHUB_WORKSPACE rev-parse HEAD).Trim()
    if ($LASTEXITCODE -ne 0) { throw 'Commit indisponible.' }
    $actualTree = (git -C $env:GITHUB_WORKSPACE rev-parse 'HEAD^{tree}').Trim()
    if ($LASTEXITCODE -ne 0 -or $actualCommit -cne $env:GITHUB_SHA -or $actualCommit -cne $build.commit -or
        $actualTree -cne $build.tree -or $build.architecture -cne 'arm64' -or $build.profile -cne 'release' -or
        $build.run_id -cne $env:GITHUB_RUN_ID -or $build.run_attempt -cne $env:GITHUB_RUN_ATTEMPT -or
        (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -cne $build.executable_sha256) { throw 'Artefact CI non conforme.' }
    # No prior app data may be reused. Hosted VM is disposable; do not override or delete known folders.
    $local = [Environment]::GetFolderPath([Environment+SpecialFolder]::LocalApplicationData)
    $roaming = [Environment]::GetFolderPath([Environment+SpecialFolder]::ApplicationData)
    if ([string]::IsNullOrWhiteSpace($local) -or [string]::IsNullOrWhiteSpace($roaming) -or
        (Test-Path -LiteralPath (Join-Path $local 'com.diskforge.app')) -or
        (Test-Path -LiteralPath (Join-Path $roaming 'com.diskforge.app'))) { throw 'Profil non vierge : pas de recette.' }
    $drive = [IO.DriveInfo]::new([IO.Path]::GetPathRoot($local))
    if ($drive.DriveType -ne [IO.DriveType]::Fixed -or $drive.DriveFormat -cne 'NTFS') { throw 'Fixture locale NTFS indisponible.' }
    if (@(Get-Process -Name diskforge -ErrorAction SilentlyContinue).Count -ne 0) { throw 'DiskForge déjà en cours : refus.' }
    $base = Join-Path $local ('df-hosted-ui-' + [Guid]::NewGuid().ToString('N'))
    $null = New-Item -ItemType Directory -Path $base -ErrorAction Stop
    $root = Join-Path $base 'fixture'
    $alpha = Join-Path $root '00-alpha'
    $empty = Join-Path $root '01-empty'
    $rootFile = Join-Path $root '02-root.txt'
    $child = Join-Path $alpha 'child.txt'
    $null = New-Item -ItemType Directory -Path $root,$alpha,$empty -ErrorAction Stop
    # Exclusively created tiny fixture. Do not copy, rename, delete, or scan a disk.
    foreach ($row in @(@{p=$rootFile; b=[byte[]]@(1,2,3)},@{p=$child; b=[byte[]]@(4,5)})) {
        $stream=[IO.File]::Open($row.p,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
        try { $stream.Write($row.b,0,$row.b.Length) } finally { $stream.Dispose() }
    }
    $hashRoot=(Get-FileHash -LiteralPath $rootFile -Algorithm SHA256).Hash
    $hashChild=(Get-FileHash -LiteralPath $child -Algorithm SHA256).Hash
    $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $base 'webview-profile'
    foreach ($name in @('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER','WEBVIEW2_BROWSER_EXECUTABLE_FOLDER')) {
        if (-not [string]::IsNullOrEmpty([Environment]::GetEnvironmentVariable($name,'Process'))) { throw 'WebView préconfiguré : refus.' }
    }
    $stage = 'lancer la release ARM64 et entrer dans FileForge natif'
    $app = Start-Process -FilePath $exe -WorkingDirectory $base -PassThru
    if ($app.SessionId -ne (Get-Process -Id $PID).SessionId) { throw 'Session de fenêtre différente.' }
    $until=[DateTime]::UtcNow.AddSeconds(30)
    do { $app.Refresh(); if ($app.HasExited) { throw 'Application arrêtée.' }; $script:hwnd=$app.MainWindowHandle; Start-Sleep -Milliseconds 150 } until ($script:hwnd -ne [IntPtr]::Zero -or [DateTime]::UtcNow -ge $until)
    if ($script:hwnd -eq [IntPtr]::Zero) { throw 'Fenêtre native absente.' }
    $script:window=[Windows.Automation.AutomationElement]::FromHandle($script:hwnd)
    if ($script:window.Current.ProcessId -ne $app.Id -or $script:window.Current.Name -cne 'DiskForge') { throw 'Fenêtre inattendue.' }
    # A true app maximization, not a resolution or DPI emulation.
    ([Windows.Automation.WindowPattern]$script:window.GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern)).SetWindowVisualState([Windows.Automation.WindowVisualState]::Maximized)
    $bounds=$script:window.Current.BoundingRectangle
    Write-Output ("HOSTED_UI viewport_observe={0}x{1} (rectangle UIA; pas résolution physique)" -f $bounds.Width,$bounds.Height)
    # Sidebar.tsx renders the exact anchor aria-label from moduleRegistry.ts.
    # No coordinates, alternate roles, generic search or desktop-wide fallback.
    $stage = 'menu : recherche du lien Explorateur exact et unique dans la fenêtre'
    $menu = Find-AppControl 'Explorateur' ([Windows.Automation.ControlType]::Hyperlink)
    $stage = 'menu : invocation du lien Explorateur exact'
    Invoke-Exact $menu
    $stage = 'FileForge : chargement du titre natif exact'
    Observe 'FileForge — navigation locale'
    $stage = 'FileForge : état initial sans autorisation de racine'
    Observe "Aucun accès FileForge tant qu’un dossier n’a pas été choisi."
    $stage = 'sélection positive native de la racine synthétique'
    Click-Button 'Choisir la racine FileForge'
    # Match the exact app-owned folder dialog. No desktop-wide input or title guess.
    $title='FileForge — choisissez un dossier local (lecture seule)'
    $byProc=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ProcessIdProperty,$app.Id)
    $cond=[Windows.Automation.AndCondition]::new((ByName $title ([Windows.Automation.ControlType]::Window)),$byProc)
    $desktop=[Windows.Automation.AutomationElement]::RootElement
    $until=[DateTime]::UtcNow.AddSeconds(15); $dialog=$null
    do {
        $dialogs=$desktop.FindAll([Windows.Automation.TreeScope]::Children,$cond)
        if ($dialogs.Count -eq 1) { $dialog=$dialogs.Item(0); break }
        Start-Sleep -Milliseconds 150
    } until ([DateTime]::UtcNow -ge $until)
    if ($null -eq $dialog) { throw 'Dialogue natif exact absent.' }
    $dialogH=[IntPtr]$dialog.Current.NativeWindowHandle
    if ($dialogH -eq [IntPtr]::Zero -or [HostedUiDesktop]::GetWindow($dialogH,4) -ne $script:hwnd) { throw 'Dialogue non possédé par la fenêtre DiskForge.' }
    # Common Item Dialog filename/folder box standard IDs only, and exact readback.
    $editCondition=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::Edit)
    $edits=$dialog.FindAll([Windows.Automation.TreeScope]::Descendants,$editCondition)
    $candidates=@(for ($i=0; $i -lt $edits.Count; $i++) { $e=$edits.Item($i); if ($e.Current.AutomationId -ceq '1001' -or $e.Current.AutomationId -ceq '1148') { $e } })
    if ($candidates.Count -ne 1) { throw 'Champ dossier natif absent ou ambigu.' }
    $value=[Windows.Automation.ValuePattern]$candidates[0].GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern)
    if ($value.Current.IsReadOnly) { throw 'Champ dossier natif non modifiable.' }
    $value.SetValue($root)
    if ($value.Current.Value -cne $root) { throw "La racine synthétique n’est pas confirmée dans le dialogue." }
    $id=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty,'1')
    $button=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::Button)
    Invoke-Exact (Wait-One $dialog ([Windows.Automation.AndCondition]::new($id,$button)))
    # Only the exact synthetic path/entries and expected file counts allow continuing.
    Observe '3 résultat(s) sur 3 entrées de la page.'
    $null=Find-AppControl $alpha
    $stage = '102 historique, favori et indépendance des onglets'
    Disabled 'Dossier précédent'; Disabled 'Dossier suivant'
    Click-Button 'Favori 00-alpha'
    Observe 'Favoris de la session'
    Click-Button $alpha
    Observe '1 résultat(s) sur 1 entrées de la page.'
    Observe $child
    Enabled 'Dossier précédent'; Disabled 'Dossier suivant'
    Click-Button 'Dossier précédent'
    Observe '3 résultat(s) sur 3 entrées de la page.'
    Enabled 'Dossier suivant'
    Click-Button 'Dossier suivant'
    Observe $child
    Click-Button 'Dossier précédent'
    $null=Find-AppControl $alpha
    Click-Button '00-alpha' # exact favorite button text, not the full path row
    Observe $child
    Click-Button 'Nouvel onglet'
    $null=Find-AppControl $alpha
    Disabled 'Dossier précédent'; Disabled 'Dossier suivant'
    Click-Button 'Onglet 1'
    Observe $child
    Click-Button 'Onglet 2'
    $null=Find-AppControl $alpha
    $stage = '103 basculement natif grille et clavier réel'
    Click-Button 'Grille'
    Observe 'Catalogue local • métadonnées observées'
    $first='Sélectionner '+$alpha; $second='Sélectionner '+$empty; $last='Sélectionner '+$rootFile
    $tile=Find-AppControl $first
    Require-Interactive
    if (-not [HostedUiDesktop]::SetForegroundWindow($script:hwnd) -and [HostedUiDesktop]::GetForegroundWindow() -ne $script:hwnd) { throw 'Impossible de placer DiskForge au premier plan.' }
    $tile.SetFocus(); Require-Focus $first
    Arrow-Key $first $second '{RIGHT}'
    Observe ('Sélection observée : '+$empty)
    Arrow-Key $second $last '{END}'
    Observe ('Sélection observée : '+$rootFile)
    Arrow-Key $last $first '{HOME}'
    Observe ('Sélection observée : '+$alpha)
    Click-Button 'Liste'
    $null=Find-AppControl $alpha
    Observe '3 résultat(s) sur 3 entrées de la page.'
    Click-Button 'Grille'
    Observe ('Sélection observée : '+$alpha)
    Click-Button ('Naviguer dans '+$empty)
    Observe 'Aucune entrée disponible sur cette page.'
    Click-Button 'Liste'
    Observe '0 résultat(s) sur 0 entrées de la page.'
    Observe 'Aucune entrée disponible sur cette page.'
    $stage = 'fermeture de la racine et témoin intégrité'
    Click-Button 'Fermer la racine FileForge'
    Observe "Aucun accès FileForge tant qu’un dossier n’a pas été choisi."
    if ((Get-FileHash -LiteralPath $rootFile -Algorithm SHA256).Hash -cne $hashRoot -or
        (Get-FileHash -LiteralPath $child -Algorithm SHA256).Hash -cne $hashChild -or
        @(Get-ChildItem -LiteralPath $root -Force).Count -ne 3 -or
        @(Get-ChildItem -LiteralPath $alpha -Force).Count -ne 1 -or
        @(Get-ChildItem -LiteralPath $empty -Force).Count -ne 0) { throw 'Fixture modifiée.' }
    Write-Output 'HOSTED_UI PASS: #102 onglets/favoris/historique, #103 liste/grille/vide/clavier, racine refermée, intégrité des témoins.'
    Write-Output 'Recette Windows ARM64 hébergée uniquement ; ni PC utilisateur, ni stockage physique, ni Narrator ou zoom, ni simulation de révocation matérielle.'
} catch {
    Write-Output ("HOSTED_UI NOT_VALIDATED stage={0}" -f $stage)
    # Labels and fixture facts only, no UI tree dump, user/profile information, or logs of arbitrary data.
    throw ("Recette hébergée non validée à l’étape : "+$stage)
} finally {
    if ($null -ne $app) {
        $app.Refresh()
        if (-not $app.HasExited) {
            $null=$app.CloseMainWindow()
            if (-not $app.WaitForExit(5000)) { $app.Kill(); $app.WaitForExit() }
        }
    }
    # Tiny synthetic fixture + fresh profile remain on the disposable hosted VM;
    # no recursive cleanup or deletion by path.
}
