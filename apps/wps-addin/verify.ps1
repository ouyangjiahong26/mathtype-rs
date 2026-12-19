#Requires -Version 5.1
<#
.SYNOPSIS
    Acceptance test for the MathTypeRs WPS 文字 add-in.

.DESCRIPTION
    One command that installs the add-in, checks the installed files, the manifests
    and the logon entry that starts the bridge, starts WPS 文字 as a plain process
    (no COM/VBA), waits for it to load add-ins, and proves the add-in actually ran by
    finding the health probe it issues on start-up in the conversion bridge log. Then
    it closes WPS and uninstalls.

    Prints PASS or FAIL, and on FAIL prints the exact step that blocked.

    The bridge log comes from the MATHTYPE_BRIDGE_LOG environment variable or an explicit
    -BridgeLog <path>; there is no default path, so the script never inspects a log it was not
    pointed at.

.PARAMETER Installed
    Exercise an add-in the release installer already placed in %APPDATA% instead of running
    install.ps1 and uninstall.ps1. The installed files, manifests, version stamp and logon entry
    are still checked; the installation is left in place.

.PARAMETER InstallDir
    Package directory to read the installation from with -Installed, for example
    C:\Program Files\mathtype-rs.

.PARAMETER ManualConfirm
    Pause after starting WPS so a person can confirm the add-in in the WPS UI, insert an equation
    and double-click it to edit. WPS personal builds require that first confirmation, and the
    embedded browser gives no automation surface to drive it. The script waits for the add-in's
    health probe after the pause and always captures the WPS window afterwards.

.PARAMETER ScreenshotPath
    Where to write the WPS window screenshot. Defaults to a file under %TEMP%.
#>
[CmdletBinding()]
param(
    # The conversion bridge log to watch; MATHTYPE_BRIDGE_LOG fills the default.
    [string]$BridgeLog  = $env:MATHTYPE_BRIDGE_LOG,
    [int]$LaunchTimeout = 150,
    [string]$AddinName  = 'MathTypeRs',
    [string]$Version    = '',
    [switch]$Installed,
    [string]$InstallDir = '',
    [switch]$ManualConfirm,
    [string]$ScreenshotPath = ''
)

$ErrorActionPreference = 'Stop'
if (-not $BridgeLog) {
    Write-Host '[FAIL] no bridge log given: pass -BridgeLog <path> or set the MATHTYPE_BRIDGE_LOG environment variable' -ForegroundColor Red
    exit 1
}
$SourceDir = $PSScriptRoot
if ($Installed) {
    if (-not $InstallDir) { Write-Host '[FAIL] -Installed needs -InstallDir' -ForegroundColor Red; exit 1 }
    if (-not (Test-Path -LiteralPath $InstallDir)) { Write-Host "[FAIL] the installation directory does not exist: $InstallDir" -ForegroundColor Red; exit 1 }
    $InstallDir = (Resolve-Path -LiteralPath $InstallDir).Path
    $installedAddin = Join-Path $InstallDir 'apps\wps-addin'
    if (Test-Path -LiteralPath (Join-Path $installedAddin 'version.ps1')) { $SourceDir = $installedAddin }
}
. (Join-Path $SourceDir 'version.ps1')
$Version     = Get-AddinVersion -Explicit $Version -ScriptRoot $SourceDir
$RealName    = "${AddinName}_$Version"
$LinkName    = "${AddinName}_"
$JsAddonsDir = Join-Path $env:APPDATA 'kingsoft\wps\jsaddons'
$TargetDir   = Join-Path $JsAddonsDir $RealName
$LinkDir     = Join-Path $JsAddonsDir $LinkName
if (-not $ScreenshotPath) { $ScreenshotPath = Join-Path $env:TEMP 'mathtype-wps-verify.png' }

# The same language rule install.ps1 applies: the system UI language decides between
# the zh-CN and en-US resources. Get-UICulture answers the user interface language,
# whose zh prefix covers every Chinese variant.
function Get-AddinLanguage {
    $name = ''
    try { $name = (Get-UICulture).Name } catch { $name = '' }
    if ($name -and $name.ToLower().StartsWith('zh')) { return 'zh-CN' }
    return 'en-US'
}
$AddinLanguage = Get-AddinLanguage

$script:Failures = New-Object System.Collections.Generic.List[string]
function Fail([string]$m) { $script:Failures.Add($m) | Out-Null; Write-Host "[FAIL] $m" -ForegroundColor Red }
function Ok([string]$m)   { Write-Host "[ok]   $m" -ForegroundColor Green }

function CountLike($lines, $pat) { @($lines | Where-Object { $_ -match $pat }).Count }

Write-Host '=== 1. install ===' -ForegroundColor Cyan
if ($Installed) {
    Write-Host "using the add-in the installer placed in $TargetDir"
} else {
    & (Join-Path $SourceDir 'install.ps1') -AddinName $AddinName -Version $Version
}

Write-Host '=== 2. files and manifests ===' -ForegroundColor Cyan

$ribbon = Join-Path $TargetDir 'ribbon.xml'
$mainjs = Join-Path $TargetDir 'main.js'
$jsmain = Join-Path $TargetDir 'js\main.js'
$dialoghtml = Join-Path $TargetDir 'dialog.html'
$images = Join-Path $TargetDir 'images'
foreach ($f in @($ribbon, $mainjs, $jsmain, $dialoghtml)) {
    if (Test-Path -LiteralPath $f) { Ok "exists: $f" } else { Fail "missing: $f" }
}
if (Test-Path -LiteralPath $LinkDir) { Ok "add-in link exists: $LinkDir" } else { Fail "missing add-in link: $LinkDir" }
if (Test-Path -LiteralPath $images) {
    $pngCount = @(Get-ChildItem -LiteralPath $images -Filter '*.png' -File -ErrorAction SilentlyContinue).Count
    if ($pngCount -ge 15) { Ok "icon directory holds $pngCount PNG files: $images" }
    else { Fail "icon directory holds only $pngCount PNG files: $images" }
} else {
    Fail "missing icon directory: $images"
}

foreach ($x in @($ribbon, (Join-Path $JsAddonsDir 'jsplugins.xml'))) {
    if (Test-Path -LiteralPath $x) {
        try { $null = [xml](Get-Content -Raw -Encoding UTF8 -LiteralPath $x); Ok "parses as XML: $x" }
        catch { Fail "not valid XML: $x ($($_.Exception.Message))" }
    } else {
        Fail "missing manifest: $x"
    }
}

# The installer copies one language resource under the fixed name ribbon.xml, so the
# installed copy must be that file, byte for byte apart from the encoding marker.
$ribbonResource = Join-Path $SourceDir ('ribbon.' + $AddinLanguage + '.xml')
if (-not (Test-Path -LiteralPath $ribbonResource)) {
    Fail "missing ribbon resource: $ribbonResource"
} elseif (-not (Test-Path -LiteralPath $ribbon)) {
    Fail "missing installed ribbon: $ribbon"
} elseif ([IO.File]::ReadAllText($ribbon) -eq [IO.File]::ReadAllText($ribbonResource)) {
    Ok "ribbon.xml matches the $AddinLanguage resource"
} else {
    Fail "ribbon.xml does not match the $AddinLanguage resource: $ribbonResource"
}

# The installed ribbon is the user-visible contract: five task groups in order, and every
# button carries the tooltips and getImage hook that fill in its text and icon.
try {
    $doc = [xml](Get-Content -Raw -Encoding UTF8 -LiteralPath $ribbon)
    $groups = @($doc.SelectNodes("//*[local-name()='group']"))
    $actual = @($groups | ForEach-Object {
        [string]$_.label + ':' + @($_.SelectNodes("./*[local-name()='button']")).Count
    })
    $expected = if ($AddinLanguage -eq 'zh-CN') {
        @('插入公式:4', '编号:5', '编辑与转换:6', '文档:3', '服务:1')
    } else {
        @('Insert Equation:4', 'Numbering:5', 'Edit and Convert:6', 'Document:3', 'Service:1')
    }
    if (($actual -join '|') -eq ($expected -join '|')) {
        Ok "ribbon groups ($AddinLanguage): $($actual -join '，')"
    } else {
        Fail "ribbon groups differ: got '$($actual -join '，')', want '$($expected -join '，')'"
    }
    $incomplete = New-Object System.Collections.Generic.List[string]
    foreach ($g in $groups) {
        foreach ($b in @($g.SelectNodes("./*[local-name()='button']"))) {
            $absent = @(@('label', 'screentip', 'supertip', 'getImage', 'onAction') | Where-Object { -not $b.GetAttribute($_) })
            if ($absent.Count -gt 0) { $incomplete.Add("$($b.id) lacks $($absent -join '/')") | Out-Null }
            $callback = $b.GetAttribute('getImage')
            if ($callback -and $callback -ne 'GetImage') { $incomplete.Add("$($b.id) uses getImage '$callback'") | Out-Null }
        }
    }
    if ($incomplete.Count -eq 0) { Ok 'every button has label, screentip, supertip, getImage and onAction' }
    else { Fail "buttons with missing attributes: $($incomplete -join '; ')" }
} catch {
    Fail "could not read ribbon groups: $($_.Exception.Message)"
}

# jsplugins.xml must actually list this add-in with name, version and url.
$jsp = Join-Path $JsAddonsDir 'jsplugins.xml'
if (Test-Path -LiteralPath $jsp) {
    try {
        $doc = [xml](Get-Content -Raw -Encoding UTF8 -LiteralPath $jsp)
        $entry = $doc.jsplugins.jsplugin | Where-Object { $_.name -eq $AddinName } | Select-Object -First 1
        if ($entry -and $entry.version -eq $Version -and $entry.url) {
            Ok "jsplugins.xml lists $AddinName v$Version -> $($entry.url)"
        } else {
            Fail "jsplugins.xml entry for $AddinName is missing or wrong (name/version/url)"
        }
    } catch { Fail "could not read jsplugins.xml entry: $($_.Exception.Message)" }
}

# publish.xml is the manifest newer WPS builds read; its entry carries the same version.
$pub = Join-Path $JsAddonsDir 'publish.xml'
if (Test-Path -LiteralPath $pub) {
    try {
        $doc = [xml](Get-Content -Raw -Encoding UTF8 -LiteralPath $pub)
        $entry = $doc.jsplugins.jsplugin | Where-Object { $_.name -eq $AddinName } | Select-Object -First 1
        if ($entry -and $entry.version -eq $Version) {
            Ok "publish.xml lists $AddinName v$Version"
        } else {
            Fail "publish.xml entry for $AddinName is missing or has the wrong version"
        }
    } catch { Fail "could not read publish.xml entry: $($_.Exception.Message)" }
} else {
    Fail "missing manifest: $pub"
}

# The installed code must report the same version the manifests declare, choose
# the Windows start-up steps, and read the texts of the language installed; all
# three travel in the code because the browser host gives the add-in no way to
# ask for any of them.
foreach ($stamped in @($mainjs, $jsmain)) {
    if (-not (Test-Path -LiteralPath $stamped)) { continue }
    $code = Get-Content -Raw -Encoding UTF8 -LiteralPath $stamped
    $marker = "var ADDIN_VERSION = '$Version';"
    if ($code.Contains($marker)) { Ok "version $Version stamped into $stamped" }
    else { Fail "version $Version not stamped into $stamped" }
    if ($code.Contains("var BRIDGE_PLATFORM = 'windows';")) { Ok "Windows bridge hint stamped into $stamped" }
    else { Fail "Windows bridge hint not stamped into $stamped" }
    if ($code.Contains('var BRIDGE_DATA_DIR = "')) { Ok "bridge data directory stamped into $stamped" }
    else { Fail "bridge data directory not stamped into $stamped" }
    if ($code.Contains("var ADDIN_LANGUAGE = '$AddinLanguage';")) { Ok "language $AddinLanguage stamped into $stamped" }
    else { Fail "language $AddinLanguage not stamped into $stamped" }
}

# The logon entry is what makes the bridge reachable after the next sign-in. Compare
# it with the executable install.ps1 resolves, so a stale or foreign value fails here.
$root = if ($Installed) { $InstallDir } else { Split-Path -Parent (Split-Path -Parent $SourceDir) }
$bridgeCandidates = @(
    (Join-Path $root 'mathtype-rs.exe'),
    (Join-Path $root 'target\release\mathtype-rs.exe')
)
$bridge = @($bridgeCandidates | Where-Object { Test-Path -LiteralPath $_ }) | Select-Object -First 1
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
if (-not $bridge) {
    Fail 'mathtype-rs.exe not found: build it before running verify.ps1'
} elseif ($logon -and $logon.MathTypeRsBridge -eq ('"' + $bridge + '" --serve 0')) {
    Ok "logon entry starts $bridge on a temporary port"
} else {
    Fail "logon entry MathTypeRsBridge is missing or wrong: $($logon.MathTypeRsBridge)"
}

$node = Get-Command node -ErrorAction SilentlyContinue
if ($node) {
    & $node.Source --check $mainjs
    if ($LASTEXITCODE -eq 0) { Ok 'main.js passes node --check' }
    else { Fail 'main.js fails node --check' }
    if ($Installed) {
        # main.test.js builds the bridge from a source checkout; an installed package has no
        # Cargo.toml next to it, so the source-tree behaviour tests stay with the CI checkout.
        Write-Host '[note] installed mode: main.test.js is not run against the installed copy'
    } else {
        & $node.Source --test (Join-Path $SourceDir 'main.test.js')
        if ($LASTEXITCODE -eq 0) { Ok 'main.js behaviour tests pass' }
        else { Fail 'main.js behaviour tests fail' }
    }

    # getImage names the icon file; resolve every button against the installed copy so a
    # missing or renamed image fails here instead of showing a blank button in the ribbon.
    $iconCheck = @'
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const dir = process.argv[2];
const context = {};
vm.runInNewContext(fs.readFileSync(path.join(dir, 'main.js'), 'utf8'), context);
const ribbon = fs.readFileSync(path.join(dir, 'ribbon.xml'), 'utf8');
const ids = [...ribbon.matchAll(/<button\b[^>]*\bid="([^"]+)"/g)].map((m) => m[1]);
const missing = ids.filter((id) => {
  const icon = context.GetImage({ Id: id });
  return !icon || !fs.existsSync(path.join(dir, icon));
});
if (missing.length) {
  console.error('buttons without an installed icon: ' + missing.join(', '));
  process.exit(1);
}
console.log(ids.length + ' ribbon icons installed');
'@
    # A here-string passed through -e loses its double quotes in Windows PowerShell 5.1,
    # so the check goes through a temporary file.
    $iconCheckPath = [IO.Path]::GetTempFileName()
    try {
        Set-Content -LiteralPath $iconCheckPath -Value $iconCheck -Encoding UTF8
        & $node.Source $iconCheckPath $TargetDir
        if ($LASTEXITCODE -eq 0) { Ok 'every button icon is installed and resolvable' }
        else { Fail 'one or more button icons are missing from the installed add-in' }
    } finally {
        Remove-Item -LiteralPath $iconCheckPath -Force -ErrorAction SilentlyContinue
    }
} else {
    Write-Warning 'node not found; skipping JavaScript checks'
}

Write-Host '=== 3. start WPS and wait for the add-in probe ===' -ForegroundColor Cyan

# A fresh WPS process is required: add-ins only load at start-up.
$running = @(Get-Process -Name wps -ErrorAction SilentlyContinue)
if ($running.Count -gt 0) {
    Write-Host "[verify] closing $($running.Count) running WPS process(es) so add-ins reload"
    $running | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 4
}

$lines = @(Get-Content -LiteralPath $BridgeLog -ErrorAction SilentlyContinue)
if ($lines.Count -eq 0) { Fail "bridge log missing or empty: $BridgeLog" }
$script:baseListen = CountLike $lines 'listening on'
# The add-in probes /health?src=wps-addin, so the marker is unambiguous and other
# clients hitting the bridge cannot produce a false pass.
$script:baseHealth = CountLike $lines 'src=wps-addin'
Write-Host "[verify] bridge log baseline: listen=$($script:baseListen) health=$($script:baseHealth)"

$wpsBases = @()
if ($env:LOCALAPPDATA) { $wpsBases += (Join-Path $env:LOCALAPPDATA 'Kingsoft\WPS Office') }
if ($env:ProgramFiles) { $wpsBases += (Join-Path $env:ProgramFiles 'Kingsoft\WPS Office') }
if (${env:ProgramFiles(x86)}) { $wpsBases += (Join-Path ${env:ProgramFiles(x86)} 'Kingsoft\WPS Office') }
$exe = $null
foreach ($wpsBase in $wpsBases) {
    if (-not (Test-Path -LiteralPath $wpsBase)) { continue }
    $exe = Get-ChildItem -Path $wpsBase -Recurse -Filter 'wps.exe' -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if ($exe) { break }
}
if (-not $exe) { Fail 'could not find wps.exe under the WPS Office installation directories' }
$started = $false
if ($exe) {
    Start-Process -FilePath $exe.FullName | Out-Null
    $started = $true
    Ok "started WPS via $($exe.FullName) (plain process, no COM)"
}

function Wait-ForHealthProbe([int]$TimeoutSeconds) {
    $iters = [Math]::Ceiling($TimeoutSeconds / 2)
    for ($i = 0; $i -lt $iters; $i++) {
        Start-Sleep -Seconds 2
        $probeLines = @(Get-Content -LiteralPath $BridgeLog -ErrorAction SilentlyContinue)
        $l = CountLike $probeLines 'listening on'
        $h = CountLike $probeLines 'src=wps-addin'
        if ($l -gt $script:baseListen) { $script:baseListen = $l; $script:baseHealth = $h }  # log rotated; rebaseline
        if ($h -gt $script:baseHealth) {
            return ($probeLines | Where-Object { $_ -match 'src=wps-addin' } | Select-Object -Last 1)
        }
    }
    return $null
}

function Save-WpsWindowScreenshot([string]$Path) {
    try {
        Add-Type -AssemblyName System.Drawing
        if (-not ('Verify.WpsNative' -as [type])) {
            Add-Type -Namespace Verify -Name WpsNative -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
public struct RECT { public int Left, Top, Right, Bottom; }
'@
        }
        $process = Get-Process -Name wps -ErrorAction SilentlyContinue |
            Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
        if (-not $process) { return $false }
        $rect = New-Object 'Verify.WpsNative+RECT'
        if (-not [Verify.WpsNative]::GetWindowRect($process.MainWindowHandle, [ref]$rect)) { return $false }
        $width = $rect.Right - $rect.Left
        $height = $rect.Bottom - $rect.Top
        if ($width -le 0 -or $height -le 0) { return $false }
        $directory = Split-Path -Parent $Path
        if ($directory -and -not (Test-Path -LiteralPath $directory)) {
            New-Item -ItemType Directory -Force -Path $directory | Out-Null
        }
        $bitmap = New-Object System.Drawing.Bitmap($width, $height)
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
            $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
        } finally {
            $graphics.Dispose()
            $bitmap.Dispose()
        }
        return (Test-Path -LiteralPath $Path)
    } catch {
        Write-Host "[verify] capturing the WPS window failed: $($_.Exception.Message)"
        return $false
    }
}

$matched = $null
if ($started) {
    if ($ManualConfirm) {
        # WPS personal builds gate local add-ins behind a first-run confirmation in the UI, and
        # the embedded browser cannot be automated. Wait for the window, then let the operator
        # perform the three user-visible steps this gate is about.
        $windowDeadline = (Get-Date).AddSeconds(90)
        while ((Get-Date) -lt $windowDeadline -and
            -not (Get-Process -Name wps -ErrorAction SilentlyContinue |
                Where-Object { $_.MainWindowHandle -ne 0 })) {
            Start-Sleep -Seconds 2
        }
        Write-Host ''
        Write-Host 'Manual WPS steps:' -ForegroundColor Yellow
        Write-Host '  1. If WPS asks to confirm the MathTypeRs add-in, confirm it.'
        Write-Host '  2. Insert an inline equation with the MathTypeRs ribbon button.'
        Write-Host '  3. Double-click the equation, change it in the mathtype-rs editor, save and close.'
        Write-Host 'Leave the edited equation visible in the document.'
        $answer = Read-Host 'Press Enter after the three steps are done (type skip to stop)'
        if ($answer -match '^(skip|no)$') {
            Fail 'the operator did not confirm the WPS first-enable, insert and edit steps'
        } else {
            Ok 'the operator confirmed WPS first enable, insert and edit by hand'
        }
    }
    $matched = Wait-ForHealthProbe $LaunchTimeout
    if ($matched) {
        Ok "add-in health probe seen in bridge log: $matched"
        Write-Host "       matched line: $matched" -ForegroundColor Yellow
    } else {
        Fail ("no new '/health?src=wps-addin' line in $BridgeLog within $LaunchTimeout s: WPS did not execute the add-in. " +
              "On WPS personal builds the add-in must be confirmed in the WPS UI before it loads (and local jsplugins loading is restricted from 12.1.0.16910); " +
              "confirm the add-in in WPS once, then re-run.")
    }
}

$screenshotSaved = Save-WpsWindowScreenshot $ScreenshotPath
if ($screenshotSaved) {
    Ok "captured the WPS window to $ScreenshotPath"
} elseif ($ManualConfirm) {
    Fail "could not capture the WPS window to $ScreenshotPath"
} else {
    Write-Host "[verify] no WPS window screenshot was written to $ScreenshotPath"
}

Write-Host '=== 4. close WPS ===' -ForegroundColor Cyan
Get-Process -Name wps -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 2

if ($Installed) {
    if (Test-Path -LiteralPath $TargetDir) { Ok 'installed add-in directory remains in place' }
    else { Fail "installed add-in directory disappeared: $TargetDir" }
    $logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
    if ($logon) { Ok 'installed logon entry remains in place' }
    else { Fail 'installed logon entry MathTypeRsBridge disappeared' }
} else {
    Write-Host '=== 4b. uninstall ===' -ForegroundColor Cyan
    & (Join-Path $SourceDir 'uninstall.ps1') -AddinName $AddinName -Version $Version

    if (Test-Path -LiteralPath $TargetDir) { Fail "add-in directory still present after uninstall: $TargetDir" }
    else { Ok 'add-in directory removed' }

    $logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
    if ($logon) { Fail "logon entry MathTypeRsBridge still present after uninstall: $($logon.MathTypeRsBridge)" }
    else { Ok 'logon entry removed' }
}

Write-Host ''
if ($script:Failures.Count -eq 0) {
    Write-Host 'PASS' -ForegroundColor Green
    exit 0
} else {
    Write-Host 'FAIL' -ForegroundColor Red
    Write-Host "blocked at: $($script:Failures[0])"
    exit 1
}
