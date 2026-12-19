#Requires -Version 5.1
<#
.SYNOPSIS
    Install the MathTypeRs WPS 文字 add-in for local (no server) deployment.

.DESCRIPTION
    Copies the add-in into the per-user WPS add-in directory and registers it in
    the local add-in manifests that WPS reads on start-up:

      * <jsaddons>\MathTypeRs_<version>\  - the versioned add-in directory
      * <jsaddons>\MathTypeRs_\       - the "<name>_" directory WPS resolves for name "MathTypeRs"
      * <jsaddons>\jsplugins.xml      - local deployment list (name/version/url)
      * <jsaddons>\publish.xml        - manifest used by newer WPS builds

    <version> comes from the workspace version in the repository's Cargo.toml, or
    from the VERSION marker shipped next to this script in a release package. Pass
    -Version to override both.

    Each add-in directory contains ribbon.xml (the ribbon.<language>.xml resource
    picked at install time, copied under the fixed name WPS loads), main.js,
    dialog.html, images/ and js/main.js, plus an index.html that loads js/main.js
    (WPS generates the same index.html when it loads an add-in that has none).
    dialog.html is the form the ribbon commands show in a modal web dialog. The
    images/ directory holds the ribbon button icons that ribbon.xml asks for
    through getImage.

    The language of the user-facing text is chosen once at install time from the
    system UI language: a zh prefix (simplified and traditional alike) installs
    the Chinese ribbon and messages, everything else the English ones. There is
    no in-app switch.

    Existing entries for other add-ins are preserved; only the entry for this
    add-in is added or replaced. A manifest that exists but cannot be parsed is
    never overwritten — the script stops and asks you to fix or move it, so the
    other add-ins it lists are not lost.

    The script also registers a logon entry that starts the conversion bridge for
    the current user: a Run value named MathTypeRsBridge under
    HKCU\Software\Microsoft\Windows\CurrentVersion\Run. The bridge is started
    with `--serve 0`, so the system assigns a temporary port and each user gets
    an independent bridge. WPS's embedded browser cannot start processes, so the
    bridge has to run before the add-in needs it. The entry needs no
    administrator rights and uninstall.ps1 removes it again.

    The bridge executable is looked up like install-linux.sh does: next to the
    apps/ directory in a release package, then target\release in a checkout.
    Pass -Binary to name it explicitly. The install stops when it is missing,
    because the logon entry would otherwise point nowhere.
#>
[CmdletBinding()]
param(
    [string]$AddinName = 'MathTypeRs',
    [string]$Version   = '',
    [string]$AddinType = 'wps',
    [string]$Binary    = ''
)

$ErrorActionPreference = 'Stop'

$SourceDir   = $PSScriptRoot
. (Join-Path $SourceDir 'version.ps1')
$Version     = Get-AddinVersion -Explicit $Version -ScriptRoot $SourceDir
$ImagesDir   = Join-Path $SourceDir 'images'
$RealName    = "${AddinName}_$Version"
$LinkName    = "${AddinName}_"
$JsAddonsDir = Join-Path $env:APPDATA 'kingsoft\wps\jsaddons'

if (-not (Test-Path -LiteralPath $ImagesDir)) { throw "missing add-in directory: $ImagesDir" }

# The same language rule verify.ps1 applies: the system UI language decides between
# the zh-CN and en-US resources. Get-UICulture answers the user interface language,
# whose zh prefix covers every Chinese variant.
function Get-AddinLanguage {
    $name = ''
    try { $name = (Get-UICulture).Name } catch { $name = '' }
    if ($name -and $name.ToLower().StartsWith('zh')) { return 'zh-CN' }
    return 'en-US'
}
$Language     = Get-AddinLanguage
$RibbonSource = Join-Path $SourceDir ('ribbon.' + $Language + '.xml')
if (-not (Test-Path -LiteralPath $RibbonSource)) { throw "missing ribbon resource: $RibbonSource" }

# The logon entry starts this executable, so it has to be there before anything
# is written. A release package puts it next to apps/, a checkout under
# target\release; -Binary overrides both.
$RootDir = Split-Path -Parent (Split-Path -Parent $SourceDir)
if (-not $Binary) {
    foreach ($candidate in @((Join-Path $RootDir 'mathtype-rs.exe'), (Join-Path $RootDir 'target\release\mathtype-rs.exe'))) {
        if (Test-Path -LiteralPath $candidate) { $Binary = $candidate; break }
    }
    if (-not $Binary) {
        throw "mathtype-rs.exe not found: looked for $RootDir\mathtype-rs.exe and $RootDir\target\release\mathtype-rs.exe. Pass -Binary PATH."
    }
}
if (-not (Test-Path -LiteralPath $Binary)) { throw "mathtype-rs.exe not found: $Binary" }
# Resolve-Path expands an 8.3 short path (RUNNER~1) to the long form and adds the
# provider prefix (Microsoft.PowerShell.Core\FileSystem::). Strip the prefix so the
# value written to the registry is the plain path a logon entry expects.
$Binary = (Resolve-Path -LiteralPath $Binary).Path -replace '^[A-Za-z0-9.]+\\[A-Za-z0-9.]+::', ''

$RunKey        = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$RunEntryName  = 'MathTypeRsBridge'
$RunEntryValue = '"' + $Binary + '" --serve 0'
if (-not $env:APPDATA) { throw 'APPDATA is not set: the add-in cannot find the bridge discovery file' }
$DataDir       = Join-Path $env:APPDATA 'mathtype-rs'

$IndexHtml = "<!DOCTYPE html>`n<html>`n<meta charset='utf-8'>`n" +
             "<script type='text/javascript' src='js/main.js'></script>`n</html>"

# --- helpers -----------------------------------------------------------------
function Test-ReparsePoint([string]$p) {
    $item = Get-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue
    return $item -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)
}

function Remove-AnyDir([string]$p) {
    if (-not (Test-Path -LiteralPath $p)) { return }
    if (Test-ReparsePoint $p) { [IO.Directory]::Delete($p, $false) }
    else { Remove-Item -LiteralPath $p -Recurse -Force }
}

# Stamp a copied main.js with the resolved version. The installed add-in cannot read
# the repository or the manifests at run time, so the version travels in the code.
function Set-AddinVersion([string]$Path, [string]$Value) {
    $placeholder = '__MATHTYPE_RS_VERSION__'
    $text = [IO.File]::ReadAllText($Path)
    if (-not $text.Contains($placeholder)) { throw "main.js has no version placeholder: $Path" }
    [IO.File]::WriteAllText($Path, $text.Replace($placeholder, $Value), (New-Object System.Text.UTF8Encoding($false)))
}

# The installed copy cannot tell which platform it runs on, so the platform that
# chooses the bridge start-up steps travels in the code as well.
function Set-AddinPlatform([string]$Path, [string]$Value) {
    $placeholder = "'__MATHTYPE_RS_BRIDGE_PLATFORM__'"
    $text = [IO.File]::ReadAllText($Path)
    if (-not $text.Contains($placeholder)) { throw "main.js has no platform placeholder: $Path" }
    [IO.File]::WriteAllText($Path, $text.Replace($placeholder, "'$Value'"), (New-Object System.Text.UTF8Encoding($false)))
}

# The bridge publishes its port and bearer token in the user data directory. The
# installed add-in cannot derive that directory portably, so the installer stamps
# the exact path the bridge uses on this platform.
function Set-AddinDataDir([string]$Path, [string]$Value) {
    $placeholder = "var BRIDGE_DATA_DIR = '__MATHTYPE_RS_DATA_DIR__';"
    $text = [IO.File]::ReadAllText($Path)
    if (-not $text.Contains($placeholder)) { throw "main.js has no data directory placeholder: $Path" }
    $literal = ConvertTo-Json -InputObject $Value -Compress
    [IO.File]::WriteAllText($Path, $text.Replace($placeholder, "var BRIDGE_DATA_DIR = $literal;"), (New-Object System.Text.UTF8Encoding($false)))
}

# The installed copy cannot read the system language at run time, so the language
# the messages and the ribbon were written for travels in the code as well.
function Set-AddinLanguage([string]$Path, [string]$Value) {
    $placeholder = "'__MATHTYPE_RS_LANGUAGE__'"
    $text = [IO.File]::ReadAllText($Path)
    if (-not $text.Contains($placeholder)) { throw "main.js has no language placeholder: $Path" }
    [IO.File]::WriteAllText($Path, $text.Replace($placeholder, "'$Value'"), (New-Object System.Text.UTF8Encoding($false)))
}

# --- 1. copy the add-in files ------------------------------------------------
foreach ($dirName in @($RealName, $LinkName)) {
    $dir = Join-Path $JsAddonsDir $dirName
    Remove-AnyDir $dir
    New-Item -ItemType Directory -Force -Path (Join-Path $dir 'js') | Out-Null
    # WPS only loads the ribbon under the fixed name ribbon.xml, so the language
    # resource chosen above is copied under that name.
    Copy-Item -LiteralPath $RibbonSource -Destination (Join-Path $dir 'ribbon.xml') -Force
    foreach ($f in @('main.js', 'dialog.html')) {
        $src = Join-Path $SourceDir $f
        if (-not (Test-Path -LiteralPath $src)) { throw "missing add-in file: $src" }
        Copy-Item -LiteralPath $src -Destination (Join-Path $dir $f) -Force
    }
    # WPS's generated index.html loads js/main.js.
    Copy-Item -LiteralPath (Join-Path $SourceDir 'main.js') -Destination (Join-Path $dir 'js\main.js') -Force
    # Both copies are entry points (WPS loads main.js directly or index.html -> js/main.js),
    # so both carry the version the check-service dialog reports, the platform
    # whose start-up steps the unreachable dialog shows, and the language the
    # messages were written for.
    foreach ($copy in @((Join-Path $dir 'main.js'), (Join-Path $dir 'js\main.js'))) {
        Set-AddinVersion $copy $Version
        Set-AddinPlatform $copy 'windows'
        Set-AddinDataDir $copy $DataDir
        Set-AddinLanguage $copy $Language
    }
    Copy-Item -LiteralPath $ImagesDir -Destination $dir -Recurse -Force
    [IO.File]::WriteAllText((Join-Path $dir 'index.html'), $IndexHtml)
    Write-Host "[install] copied add-in into $dir"
}

# --- 2. jsplugins.xml / publish.xml ------------------------------------------
function Get-OrCreatePluginXml([string]$Path) {
    if (Test-Path -LiteralPath $Path) {
        try {
            $doc = New-Object System.Xml.XmlDocument
            $doc.Load($Path)
        } catch {
            # The file exists but cannot be read. Rebuilding it would silently throw away the
            # entries of every other add-in it lists, so stop and say so instead.
            throw "refusing to overwrite the manifest ${Path}: it is not valid XML ($($_.Exception.Message)). Fix or move the file, then run this script again."
        }
        if (-not ($doc.DocumentElement -and $doc.DocumentElement.Name -eq 'jsplugins')) {
            $rootName = if ($doc.DocumentElement) { $doc.DocumentElement.Name } else { '<none>' }
            throw "refusing to overwrite the manifest ${Path}: its root element is '$rootName', not 'jsplugins'. Fix or move the file, then run this script again."
        }
        return $doc
    }
    $doc = New-Object System.Xml.XmlDocument
    $decl = $doc.CreateXmlDeclaration('1.0', 'UTF-8', $null)
    $null = $doc.AppendChild($decl)
    $root = $doc.CreateElement('jsplugins')
    $null = $doc.AppendChild($root)
    return $doc
}

function Set-PluginEntry([string]$Path, [hashtable]$Attrs) {
    $doc = Get-OrCreatePluginXml $Path
    $root = $doc.DocumentElement
    $before = @($root.SelectNodes("jsplugin[@name='$AddinName']")).Count
    foreach ($n in @($root.SelectNodes("jsplugin[@name='$AddinName']"))) {
        $null = $root.RemoveChild($n)
    }
    $el = $doc.CreateElement('jsplugin')
    foreach ($k in $Attrs.Keys) { $el.SetAttribute($k, [string]$Attrs[$k]) }
    $null = $root.AppendChild($el)
    $doc.Save($Path)
    # Self-check: the other add-ins' entries have to still be there after this write.
    Write-Host "[install] registered '$AddinName' in $Path (replaced $before own entry(ies); the file now lists $(@($root.SelectNodes('jsplugin')).Count) add-in entry(ies))"
}

Set-PluginEntry (Join-Path $JsAddonsDir 'jsplugins.xml') @{
    type    = $AddinType
    enable  = 'true'
    name    = $AddinName
    version = $Version
    url     = $RealName
}

Set-PluginEntry (Join-Path $JsAddonsDir 'publish.xml') @{
    enable  = 'enable_dev'
    name    = $AddinName
    version = $Version
    url     = $RealName
    type    = $AddinType
}

# --- 3. start the bridge at logon --------------------------------------------
# A user-level Run value is enough: no service, no elevation, and the logon
# entry points at the executable the browser host cannot start by itself.
New-Item -Path $RunKey -Force | Out-Null
Set-ItemProperty -Path $RunKey -Name $RunEntryName -Value $RunEntryValue
Write-Host "[install] registered logon start '$RunEntryName' -> $RunEntryValue"
Write-Host '[install] done'
