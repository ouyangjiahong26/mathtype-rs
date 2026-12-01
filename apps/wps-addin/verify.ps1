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
#>
[CmdletBinding()]
param(
    # The conversion bridge log to watch; MATHTYPE_BRIDGE_LOG fills the default.
    [string]$BridgeLog  = $env:MATHTYPE_BRIDGE_LOG,
    [int]$LaunchTimeout = 150,
    [string]$AddinName  = 'MathTypeRs',
    [string]$Version    = ''
)

$ErrorActionPreference = 'Stop'
if (-not $BridgeLog) {
    Write-Host '[FAIL] no bridge log given: pass -BridgeLog <path> or set the MATHTYPE_BRIDGE_LOG environment variable' -ForegroundColor Red
    exit 1
}
$SourceDir = $PSScriptRoot
. (Join-Path $SourceDir 'version.ps1')
$Version     = Get-AddinVersion -Explicit $Version -ScriptRoot $SourceDir
$RealName    = "${AddinName}_$Version"
$LinkName    = "${AddinName}_"
$JsAddonsDir = Join-Path $env:APPDATA 'kingsoft\wps\jsaddons'
$TargetDir   = Join-Path $JsAddonsDir $RealName
$LinkDir     = Join-Path $JsAddonsDir $LinkName

$script:Failures = New-Object System.Collections.Generic.List[string]
function Fail([string]$m) { $script:Failures.Add($m) | Out-Null; Write-Host "[FAIL] $m" -ForegroundColor Red }
function Ok([string]$m)   { Write-Host "[ok]   $m" -ForegroundColor Green }

function CountLike($lines, $pat) { @($lines | Where-Object { $_ -match $pat }).Count }

Write-Host '=== 1. install ===' -ForegroundColor Cyan
& (Join-Path $SourceDir 'install.ps1') -AddinName $AddinName -Version $Version

Write-Host '=== 2. files and manifests ===' -ForegroundColor Cyan

$ribbon = Join-Path $TargetDir 'ribbon.xml'
$mainjs = Join-Path $TargetDir 'main.js'
$jsmain = Join-Path $TargetDir 'js\main.js'
$images = Join-Path $TargetDir 'images'
foreach ($f in @($ribbon, $mainjs, $jsmain)) {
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

# The installed ribbon is the user-visible contract: five task groups in order, and every
# button carries the tooltips and getImage hook that fill in its text and icon.
try {
    $doc = [xml](Get-Content -Raw -Encoding UTF8 -LiteralPath $ribbon)
    $groups = @($doc.SelectNodes("//*[local-name()='group']"))
    $actual = @($groups | ForEach-Object {
        [string]$_.label + ':' + @($_.SelectNodes("./*[local-name()='button']")).Count
    })
    $expected = @('插入公式:4', '编号:4', '编辑与转换:4', '文档:2', '服务:1')
    if (($actual -join '|') -eq ($expected -join '|')) {
        Ok "ribbon groups: $($actual -join '，')"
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

# The installed code must report the same version the manifests declare and choose
# the Windows start-up steps; both travel in the code because the browser host gives
# the add-in no way to ask for either.
foreach ($stamped in @($mainjs, $jsmain)) {
    if (-not (Test-Path -LiteralPath $stamped)) { continue }
    $code = Get-Content -Raw -Encoding UTF8 -LiteralPath $stamped
    $marker = "var ADDIN_VERSION = '$Version';"
    if ($code.Contains($marker)) { Ok "version $Version stamped into $stamped" }
    else { Fail "version $Version not stamped into $stamped" }
    if ($code.Contains("var BRIDGE_PLATFORM = 'windows';")) { Ok "Windows bridge hint stamped into $stamped" }
    else { Fail "Windows bridge hint not stamped into $stamped" }
}

# The logon entry is what makes the bridge reachable after the next sign-in. Compare
# it with the executable install.ps1 resolves, so a stale or foreign value fails here.
$root = Split-Path -Parent (Split-Path -Parent $SourceDir)
$bridgeCandidates = @(
    (Join-Path $root 'mathtype-rs.exe'),
    (Join-Path $root 'target\release\mathtype-rs.exe')
)
$bridge = @($bridgeCandidates | Where-Object { Test-Path -LiteralPath $_ }) | Select-Object -First 1
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
if (-not $bridge) {
    Fail 'mathtype-rs.exe not found: build it before running verify.ps1'
} elseif ($logon -and $logon.MathTypeRsBridge -eq ('"' + $bridge + '" --serve 8760')) {
    Ok "logon entry starts $bridge"
} else {
    Fail "logon entry MathTypeRsBridge is missing or wrong: $($logon.MathTypeRsBridge)"
}

$node = Get-Command node -ErrorAction SilentlyContinue
if ($node) {
    & $node.Source --check $mainjs
    if ($LASTEXITCODE -eq 0) { Ok 'main.js passes node --check' }
    else { Fail 'main.js fails node --check' }
    & $node.Source --test (Join-Path $SourceDir 'main.test.js')
    if ($LASTEXITCODE -eq 0) { Ok 'main.js behaviour tests pass' }
    else { Fail 'main.js behaviour tests fail' }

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
$baseListen = CountLike $lines 'listening on'
# The add-in probes /health?src=wps-addin, so the marker is unambiguous and other
# clients hitting the bridge cannot produce a false pass.
$baseHealth = CountLike $lines 'src=wps-addin'
Write-Host "[verify] bridge log baseline: listen=$baseListen health=$baseHealth"

$exe = Get-ChildItem -Path (Join-Path $env:LOCALAPPDATA 'Kingsoft\WPS Office') -Recurse -Filter 'wps.exe' -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $exe) { Fail 'could not find wps.exe under %LOCALAPPDATA%\Kingsoft\WPS Office' }
$started = $false
if ($exe) {
    Start-Process -FilePath $exe.FullName | Out-Null
    $started = $true
    Ok "started WPS via $($exe.FullName) (plain process, no COM)"
}

$matched = $null
if ($started) {
    $iters = [Math]::Ceiling($LaunchTimeout / 2)
    for ($i = 0; $i -lt $iters; $i++) {
        Start-Sleep -Seconds 2
        $lines = @(Get-Content -LiteralPath $BridgeLog -ErrorAction SilentlyContinue)
        $l = CountLike $lines 'listening on'
        $h = CountLike $lines 'src=wps-addin'
        if ($l -gt $baseListen) { $baseListen = $l; $baseHealth = $h }  # log rotated; rebaseline
        if ($h -gt $baseHealth) {
            $matched = ($lines | Where-Object { $_ -match 'src=wps-addin' } | Select-Object -Last 1)
            break
        }
    }
    if ($matched) {
        Ok "add-in health probe seen in bridge log: $matched"
        Write-Host "       matched line: $matched" -ForegroundColor Yellow
    } else {
        Fail ("no new '/health?src=wps-addin' line in $BridgeLog within $LaunchTimeout s: WPS did not execute the add-in. " +
              "On WPS personal builds the add-in must be confirmed in the WPS UI before it loads (and local jsplugins loading is restricted from 12.1.0.16910); " +
              "confirm the add-in in WPS once, then re-run.")
    }
}

Write-Host '=== 4. close WPS and uninstall ===' -ForegroundColor Cyan
Get-Process -Name wps -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 2

& (Join-Path $SourceDir 'uninstall.ps1') -AddinName $AddinName -Version $Version

if (Test-Path -LiteralPath $TargetDir) { Fail "add-in directory still present after uninstall: $TargetDir" }
else { Ok 'add-in directory removed' }

$logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
if ($logon) { Fail "logon entry MathTypeRsBridge still present after uninstall: $($logon.MathTypeRsBridge)" }
else { Ok 'logon entry removed' }

Write-Host ''
if ($script:Failures.Count -eq 0) {
    Write-Host 'PASS' -ForegroundColor Green
    exit 0
} else {
    Write-Host 'FAIL' -ForegroundColor Red
    Write-Host "blocked at: $($script:Failures[0])"
    exit 1
}
