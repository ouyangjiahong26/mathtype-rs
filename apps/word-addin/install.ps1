<#
.SYNOPSIS
    Registers the MathType Rs Word add-in for the current user.

.DESCRIPTION
    Everything is written under HKCU, so no administrator rights are needed:
      HKCU\Software\Classes\<ProgID>\CLSID
      HKCU\Software\Classes\CLSID\<CLSID>\InprocServer32
      HKCU\Software\Microsoft\Office\Word\Addins\<ProgID>

    The class id must match CLSID_ADDIN in src/lib.rs.

.PARAMETER Configuration
    Which build of the add-in to register; release by default.

.PARAMETER Library
    Path to the built add-in DLL. Release packages name it mathtype-rs-word-addin.dll,
    a checkout names it target\<Configuration>\mathtype_word_addin.dll. When omitted,
    the package layout is tried first, then the checkout layout.

.PARAMETER ImagesSource
    Directory holding the shared ribbon PNGs. Defaults to the apps/wps-addin/images
    directory of the same layout.
#>
[CmdletBinding()]
param(
    [ValidateSet('debug', 'release')]
    [string] $Configuration = 'release',

    [string] $Library = '',

    [string] $ImagesSource = ''
)

$ErrorActionPreference = 'Stop'

$progId = 'MathTypeRs.Addin'
$classId = '{8F6C2B41-5A7D-4E93-B0C1-2D4E6F8A9B3C}'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)

if (-not $Library) {
    foreach ($candidate in @(
            (Join-Path $root 'mathtype-rs-word-addin.dll'),
            (Join-Path $root "target\$Configuration\mathtype_word_addin.dll"))) {
        if (Test-Path -LiteralPath $candidate) { $Library = $candidate; break }
    }
}
if (-not $Library) {
    throw "the add-in has not been built: looked for $root\mathtype-rs-word-addin.dll and $root\target\$Configuration\mathtype_word_addin.dll"
}
if (-not (Test-Path -LiteralPath $Library)) {
    throw "the add-in has not been built: $Library"
}
$library = (Resolve-Path -LiteralPath $Library).Path

if (-not $ImagesSource) {
    $ImagesSource = Join-Path $root 'apps\wps-addin\images'
}
if (-not (Test-Path -LiteralPath $ImagesSource)) {
    throw "the ribbon images are missing: $ImagesSource"
}

# The ProgID, and the class id it stands for.
$progIdKey = "HKCU:\Software\Classes\$progId"
New-Item -Path $progIdKey -Force | Out-Null
Set-ItemProperty -Path $progIdKey -Name '(default)' -Value 'MathType Rs equation add-in for Word'
New-Item -Path "$progIdKey\CLSID" -Force | Out-Null
Set-ItemProperty -Path "$progIdKey\CLSID" -Name '(default)' -Value $classId

# The class itself: an in-process server that can be used from any apartment.
$classKey = "HKCU:\Software\Classes\CLSID\$classId"
New-Item -Path $classKey -Force | Out-Null
Set-ItemProperty -Path $classKey -Name '(default)' -Value $progId
Set-ItemProperty -Path $classKey -Name 'ProgID' -Value $progId
New-Item -Path "$classKey\InprocServer32" -Force | Out-Null
Set-ItemProperty -Path "$classKey\InprocServer32" -Name '(default)' -Value $library
Set-ItemProperty -Path "$classKey\InprocServer32" -Name 'ThreadingModel' -Value 'Both'

# Word's own list of add-ins; load behaviour 3 means "load at startup and connect".
$addinKey = "HKCU:\Software\Microsoft\Office\Word\Addins\$progId"
New-Item -Path $addinKey -Force | Out-Null
Set-ItemProperty -Path $addinKey -Name 'FriendlyName' -Value 'MathType Rs'
Set-ItemProperty -Path $addinKey -Name 'Description' -Value 'Converts between LaTeX and Word equations with the MathType Rs core.'
Set-ItemProperty -Path $addinKey -Name 'LoadBehavior' -Value 3 -Type DWord

# Word keeps a list of add-ins that made it crash and refuses to load those again. An entry that
# names this add-in is a leftover from an earlier failed load, so it is cleared.
$resiliency = 'HKCU:\Software\Microsoft\Office\16.0\Word\Resiliency\DisabledItems'
if (Test-Path -LiteralPath $resiliency) {
    $key = Get-Item -LiteralPath $resiliency
    foreach ($name in $key.GetValueNames()) {
        $value = $key.GetValue($name)
        if ($value -isnot [byte[]]) { continue }
        $text = [Text.Encoding]::Unicode.GetString($value)
        if ($text.Contains($progId) -or $text.Contains($classId)) {
            Remove-ItemProperty -LiteralPath $resiliency -Name $name
            Write-Host "cleared a disabled add-in entry: $name"
        }
    }
}

# The ribbon icons. Office's `getImage` hands out an IPictureDisp, whose loader reads BMP but
# not PNG, so each icon of the shared set (apps/wps-addin/images, the same PNGs the WPS and
# LibreOffice add-ins use) becomes a 32-bit BMP next to the DLL. Word blends the BMP's alpha
# channel, so the PNG's transparent and antialiased pixels stay transparent; the colour stored
# under a transparent pixel is not used and no colour key is involved. The add-in loads them
# from there (src/icons.rs).
Add-Type -AssemblyName System.Drawing
$sourceDirectory = $ImagesSource
$images = Join-Path (Split-Path -Parent $library) 'images'
# A leftover ordinary file with the directory's name would block directory creation, so remove
# it first. The directory is then asked for explicitly.
if (Test-Path -LiteralPath $images -PathType Leaf) {
    Remove-Item -LiteralPath $images -Force
}
New-Item -ItemType Directory -Force -Path $images | Out-Null
foreach ($png in Get-ChildItem -LiteralPath $sourceDirectory -Filter '*.png' -File) {
    $bitmap = New-Object System.Drawing.Bitmap $png.FullName
    try {
        $bitmap.Save((Join-Path $images ($png.BaseName + '.bmp')), [System.Drawing.Imaging.ImageFormat]::Bmp)
    } finally { $bitmap.Dispose() }
}

Write-Host "registered $progId -> $classId"
Write-Host "server: $library"
Write-Host "icons: $images"
