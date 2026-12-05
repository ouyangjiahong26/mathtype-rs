#Requires -Version 5.1
<#
.SYNOPSIS
    Release gate for the Windows install-to-edit smoke test.

.DESCRIPTION
    Runs the exact release artifacts on a clean, elevated Windows VM and writes evidence a
    second machine can check:

      1. install-full         standard full-mode install, then registration and version checks
      2. word-smoke           apps\word-addin\verify.ps1 -Installed against the installation
      3. ole-smoke            apps\ole-server\verify.ps1 -Installed against the installation
      4. wps-smoke            apps\wps-addin\verify.ps1 -Installed -ManualConfirm with the
                              installed editor running the conversion bridge
      5. uninstall-reinstall  uninstall, check every registration is gone, install again
      6. portable-zip         remove the installed copy, extract the zip, run its install.ps1,
                              check the portable registration, then uninstall it

    Nothing is built here. The setup.exe and zip are the files the tag CI run uploaded; their
    SHA256 goes into manifest.json and the Linux checker compares it with release-out again.

    Preflight refuses to run unless the shell is elevated, Word and WPS are installed, no
    mathtype-rs installation exists, and no Word, WPS, editor or object server process is
    running. A failed preflight still writes manifest.json, with the reason, so the evidence
    directory says why the gate did not run.

    The scripted stages skip LibreOffice with MATHTYPE_RS_TEST_SKIP_HOSTS, so a LibreOffice
    install on the VM cannot change their result. The .oxt post-install check is manual and is
    described in docs/releases/RELEASE_CHECKLIST.md and ci/README.md; this script never claims
    to cover it.

    WPS personal builds require a first-run confirmation in the WPS UI and give no automation
    surface. The wps-smoke stage therefore pauses with -ManualConfirm, asks the operator to
    confirm the add-in, insert an equation and edit it, then waits for the add-in's health probe
    and captures the WPS window. The stage is recorded with manual=true.

    PowerShell limits this script: 5.1 has no ternary operator, Join-Path takes two parts, and
    native command stderr becomes an error record under Stop, so native calls are bounded.

.PARAMETER Setup
    Path to mathtype-rs-<version>-windows-<architecture>-setup.exe from the tag CI run.

.PARAMETER Zip
    Path to mathtype-rs-<version>-windows-<architecture>.zip from the same run.

.PARAMETER Architecture
    x64 or arm64. Defaults to the architecture of this machine. The setup and zip
    names and the evidence manifest must carry the same architecture.

.PARAMETER RepoRoot
    Checkout of the tagged source, used for the three verify.ps1 scripts and the source commit.
    Defaults to the parent of this script's directory.

.PARAMETER EvidenceRoot
    New or empty directory for manifest.json, logs\ and screenshots\.

.PARAMETER Tag
    Release tag, for example v1.1.0.

.PARAMETER CiRunUrl
    URL of the tag CI run that produced the artifacts. The MATHTYPE_SMOKE_CI_RUN_URL
    environment variable fills the default.

.PARAMETER SourceCommit
    Commit SHA the artifacts were built from. Defaults to git rev-parse HEAD in -RepoRoot.

.PARAMETER Operator
    Person running the gate. Defaults to the current user name.

.PARAMETER InstallDir
    Full-mode installation directory. Defaults to %ProgramFiles%\mathtype-rs after the install
    stage and is read back from %APPDATA%\mathtype-rs\install.json when that file exists.

.PARAMETER PlanOnly
    Print the stages and the prerequisites without installing anything or writing evidence.
#>
[CmdletBinding()]
param(
    [string] $Setup = '',
    [string] $Zip = '',
    [string] $RepoRoot = '',
    [string] $EvidenceRoot = '',
    [string] $Tag = '',
    [string] $CiRunUrl = $env:MATHTYPE_SMOKE_CI_RUN_URL,
    [string] $SourceCommit = '',
    [string] $Operator = $env:USERNAME,
    [string] $InstallDir = '',
    [ValidateSet('x64', 'arm64')]
    [string] $Architecture = '',
    [switch] $PlanOnly
)

$ErrorActionPreference = 'Stop'

$hostArch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
if (-not $Architecture) { $Architecture = $hostArch }
$script:architecture = $Architecture
$script:hostArchitecture = $hostArch

if (-not $RepoRoot) { $RepoRoot = Split-Path -Parent $PSScriptRoot }
if ($RepoRoot) { $RepoRoot = [IO.Path]::GetFullPath($RepoRoot) }

$wordAddinKey = 'HKCU:\Software\Microsoft\Office\Word\Addins\MathTypeRs.Addin'
$wordClassId  = '{8F6C2B41-5A7D-4E93-B0C1-2D4E6F8A9B3C}'
$oleClassId   = '{7C3E9A54-1B62-4E7D-9F03-5A8C2D6E1B47}'
$runKey       = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$uninstallKeyHkcu = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7E2C4B19-8A63-4D52-9C41-3F86B0D5E7A2}_is1'
$uninstallKeyHklm = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7E2C4B19-8A63-4D52-9C41-3F86B0D5E7A2}_is1'
$requiredStages = @('install-full', 'word-smoke', 'ole-smoke', 'wps-smoke', 'uninstall-reinstall', 'portable-zip')

$script:stages = New-Object System.Collections.Generic.List[object]
$script:stageFailed = $false
$script:currentStage = $null
$script:installDir = $InstallDir
$script:version = ''
$script:preflightFailures = New-Object System.Collections.Generic.List[string]
$script:setupSha = ''
$script:zipSha = ''
$script:setupBytes = 0
$script:zipBytes = 0
$script:wordVersion = ''
$script:wpsVersion = ''
$script:libreOfficeVersion = ''
$script:osCaption = ''
$script:osVersion = ''
$script:isAdmin = $false
$script:bridgeProcess = $null
$script:startedAt = (Get-Date).ToString('o')
$savedSkipHosts = $env:MATHTYPE_RS_TEST_SKIP_HOSTS

# The scripted gate excludes LibreOffice so a VM that happens to have it cannot change the
# result. The .oxt check is a separate manual item in the release checklist.
$env:MATHTYPE_RS_TEST_SKIP_HOSTS = 'libreoffice'

function Restore-SkipHosts {
    if ($null -eq $savedSkipHosts) {
        Remove-Item Env:MATHTYPE_RS_TEST_SKIP_HOSTS -ErrorAction SilentlyContinue
    } else {
        $env:MATHTYPE_RS_TEST_SKIP_HOSTS = $savedSkipHosts
    }
}

function Get-Sha256([string] $Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Add-PreflightCheck([string] $Name, [bool] $Ok, [string] $Detail = '') {
    if ($Ok) {
        Write-Host "[ok]   $Name"
    } else {
        $script:preflightFailures.Add("$Name -- $Detail") | Out-Null
        Write-Host "[FAIL] $Name -- $Detail"
    }
}

function Get-EvidenceRelative([string] $Path) {
    $full = [IO.Path]::GetFullPath($Path)
    $root = [IO.Path]::GetFullPath($EvidenceRoot).TrimEnd('\') + '\'
    if (-not $full.StartsWith($root, [StringComparison]::OrdinalIgnoreCase)) {
        throw "the file is outside the evidence root: $Path"
    }
    return $full.Substring($root.Length).Replace('\', '/')
}

function Add-Check([string] $Name, [bool] $Ok, [string] $Detail = '') {
    if ($null -eq $script:currentStage) { throw 'no stage is active' }
    $script:currentStage.checks.Add([ordered]@{ name = $Name; ok = $Ok; detail = $Detail }) | Out-Null
    if ($Ok) {
        Write-Host "[ok]   $Name"
    } else {
        $script:stageFailed = $true
        Write-Host "[FAIL] $Name -- $Detail"
    }
}

function Add-StageExtraLog([string] $Path, [string] $Name = '') {
    if (-not (Test-Path -LiteralPath $Path)) { return }
    $leaf = if ($Name) { $Name } else { Split-Path -Leaf $Path }
    $relative = "logs/$leaf"
    $destination = Join-Path $EvidenceRoot $relative
    if ([IO.Path]::GetFullPath($Path) -ne [IO.Path]::GetFullPath($destination)) {
        Copy-Item -LiteralPath $Path -Destination $destination -Force
    }
    # A host can still hold the log briefly after its process exits. Retry within the same
    # 60-second budget the uninstall stage uses for the installation directory to disappear,
    # and keep the last real error so a lock is distinguishable from a missing file.
    $sha = $null
    $lastError = $null
    $deadline = (Get-Date).AddSeconds(60)
    while ($null -eq $sha -and (Get-Date) -lt $deadline) {
        try { $sha = Get-Sha256 $destination } catch {
            $lastError = $_.Exception.Message
            Start-Sleep -Milliseconds 250
        }
    }
    if ($null -eq $sha) { throw "cannot hash the stage log: $destination ($lastError)" }
    $script:currentStage.extra_logs.Add([ordered]@{
        file = $relative
        sha256 = $sha
    }) | Out-Null
}

function Add-StageScreenshot([string] $Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return }
    $script:currentStage.screenshots.Add([ordered]@{
        file = Get-EvidenceRelative $Path
        sha256 = Get-Sha256 $Path
    }) | Out-Null
}

function Invoke-Stage([string] $Name, [string] $Title, [bool] $Manual, [scriptblock] $Body) {
    $script:stageFailed = $false
    $stage = [ordered]@{
        name = $Name
        title = $Title
        manual = $Manual
        status = 'FAIL'
        started_at = (Get-Date).ToString('o')
        finished_at = $null
        log = "logs/$Name.log"
        log_sha256 = ''
        checks = New-Object System.Collections.Generic.List[object]
        extra_logs = New-Object System.Collections.Generic.List[object]
        screenshots = New-Object System.Collections.Generic.List[object]
        detail = ''
    }
    $script:currentStage = $stage
    $logPath = Join-Path $EvidenceRoot "logs\$Name.log"
    Start-Transcript -Path $logPath -Force | Out-Null
    try {
        & $Body
        if (-not $script:stageFailed) { $stage.status = 'PASS' }
    } catch {
        $stage.status = 'FAIL'
        $stage.detail = $_.Exception.Message
        Write-Host ("[FAIL] the stage stopped: " + $_.Exception.Message)
    } finally {
        try { Stop-Transcript | Out-Null } catch { }
        $stage.finished_at = (Get-Date).ToString('o')
        if (Test-Path -LiteralPath $logPath) { $stage.log_sha256 = Get-Sha256 $logPath }
        $script:stages.Add($stage) | Out-Null
        $script:currentStage = $null
    }
    if ($stage.status -eq 'PASS') { Write-Host "[PASS] $Name" } else { Write-Host "[FAIL] $Name" }
}

function Test-WordInstalled {
    foreach ($hive in @(
            'HKCU:\Software\Microsoft\Office',
            'HKLM:\SOFTWARE\Microsoft\Office',
            'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Office')) {
        if (-not (Test-Path -LiteralPath $hive)) { continue }
        if (Test-Path -LiteralPath (Join-Path $hive 'Word')) { return $true }
        foreach ($entry in @(Get-ChildItem -LiteralPath $hive -ErrorAction SilentlyContinue)) {
            if (Test-Path -LiteralPath (Join-Path $hive ($entry.PSChildName + '\Word'))) { return $true }
        }
    }
    foreach ($appPath in @(
            'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\WINWORD.EXE',
            'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths\WINWORD.EXE')) {
        if (Test-Path -LiteralPath $appPath) { return $true }
    }
    return [bool](Get-Command winword.exe -ErrorAction SilentlyContinue)
}

function Get-WordVersion {
    $clickToRun = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration' -ErrorAction SilentlyContinue
    if ($null -ne $clickToRun -and $clickToRun.VersionToReport) { return [string]$clickToRun.VersionToReport }
    foreach ($appPath in @(
            'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\WINWORD.EXE',
            'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths\WINWORD.EXE')) {
        if (-not (Test-Path -LiteralPath $appPath)) { continue }
        $value = (Get-ItemProperty -LiteralPath $appPath -ErrorAction SilentlyContinue).'(default)'
        if ($value -and (Test-Path -LiteralPath $value)) {
            return [string](Get-Item -LiteralPath $value).VersionInfo.ProductVersion
        }
    }
    $command = Get-Command winword.exe -ErrorAction SilentlyContinue
    if ($command) { return [string](Get-Item -LiteralPath $command.Source).VersionInfo.ProductVersion }
    return ''
}

function Find-WpsExecutable {
    $candidates = @()
    if ($env:APPDATA) { $candidates += (Join-Path $env:APPDATA 'kingsoft\wps') }
    if ($env:LOCALAPPDATA) { $candidates += (Join-Path $env:LOCALAPPDATA 'Kingsoft\WPS Office') }
    foreach ($base in @($env:ProgramFiles, ${env:ProgramFiles(x86)})) {
        if ($base) { $candidates += (Join-Path $base 'Kingsoft\WPS Office') }
    }
    foreach ($candidate in $candidates) {
        if (-not (Test-Path -LiteralPath $candidate)) { continue }
        $found = Get-ChildItem -Path $candidate -Recurse -Filter 'wps.exe' -File -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($found) { return $found.FullName }
    }
    $command = Get-Command wps.exe -ErrorAction SilentlyContinue
    if ($command) { return $command.Source }
    return $null
}

function Find-Soffice {
    $bases = @($env:ProgramFiles, ${env:ProgramFiles(x86)})
    if ($env:LOCALAPPDATA) { $bases += (Join-Path $env:LOCALAPPDATA 'Programs') }
    foreach ($base in $bases) {
        if (-not $base) { continue }
        $candidate = Join-Path $base 'LibreOffice\program\soffice.exe'
        if (Test-Path -LiteralPath $candidate) { return $candidate }
    }
    $command = Get-Command soffice.exe -ErrorAction SilentlyContinue
    if ($command) { return $command.Source }
    return $null
}

function Get-InstallSignals {
    $signals = @()
    $config = Join-Path $env:APPDATA 'mathtype-rs\install.json'
    if (Test-Path -LiteralPath $config) { $signals += "install.json: $config" }
    if (Test-Path -LiteralPath $wordAddinKey) { $signals += "Word add-in: $wordAddinKey" }
    if (Test-Path -LiteralPath "HKLM:\Software\Classes\CLSID\$oleClassId") {
        $signals += "machine-wide OLE class: $oleClassId"
    }
    if (Test-Path -LiteralPath "HKCU:\Software\Classes\CLSID\$oleClassId") {
        $signals += "per-user OLE class: $oleClassId"
    }
    if (Test-Path -LiteralPath $uninstallKeyHkcu) { $signals += "uninstall entry: $uninstallKeyHkcu" }
    if (Test-Path -LiteralPath $uninstallKeyHklm) { $signals += "uninstall entry: $uninstallKeyHklm" }
    $logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
    if ($logon) { $signals += "bridge logon entry: $($logon.MathTypeRsBridge)" }
    $jsAddons = Join-Path $env:APPDATA 'kingsoft\wps\jsaddons'
    if (Test-Path -LiteralPath $jsAddons) {
        foreach ($entry in @(Get-ChildItem -LiteralPath $jsAddons -Filter 'MathTypeRs_*' -Force -ErrorAction SilentlyContinue)) {
            $signals += "WPS add-in: $($entry.FullName)"
        }
    }
    foreach ($directory in @(
            (Join-Path $env:ProgramFiles 'mathtype-rs'),
            (Join-Path $env:LOCALAPPDATA 'Programs\mathtype-rs'))) {
        if (Test-Path -LiteralPath $directory) { $signals += "installation directory: $directory" }
    }
    return $signals
}

function Get-InstalledDirectory {
    $config = Join-Path $env:APPDATA 'mathtype-rs\install.json'
    if (Test-Path -LiteralPath $config) {
        try {
            $json = Get-Content -Raw -LiteralPath $config | ConvertFrom-Json
            if ($json.editor) {
                $directory = Split-Path -Parent ([string]$json.editor)
                if ($directory) { return $directory }
            }
        } catch {
            Write-Host "[warn] could not read $config : $($_.Exception.Message)"
        }
    }
    if ($script:installDir) { return $script:installDir }
    return (Join-Path $env:ProgramFiles 'mathtype-rs')
}

function Invoke-SetupProcess([string] $File, [string[]] $Arguments, [int] $TimeoutSeconds) {
    $process = Start-Process -FilePath $File -ArgumentList $Arguments -PassThru
    if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
        try { $process.Kill() } catch { }
        return -1
    }
    return $process.ExitCode
}

function Wait-PathGone([string] $Path, [int] $TimeoutSeconds) {
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        if (-not (Test-Path -LiteralPath $Path)) { return $true }
        Start-Sleep -Milliseconds 500
    }
    return -not (Test-Path -LiteralPath $Path)
}

function Invoke-Uninstall([string] $Directory, [string] $LogPath) {
    $uninstaller = Join-Path $Directory 'unins000.exe'
    if (-not (Test-Path -LiteralPath $uninstaller)) { return -1 }
    return (Invoke-SetupProcess $uninstaller @(
            '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$LogPath`""
        ) 600)
}

function Get-ExeVersion([string] $Path) {
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $text = (& $Path --version 2>&1 | ForEach-Object { "$_" } | Out-String).Trim()
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    return [pscustomobject]@{ Text = $text; ExitCode = $code }
}

function Assert-FullInstall([string] $Directory) {
    $exe = Join-Path $Directory 'mathtype-rs.exe'
    Add-Check 'the installation holds the editor' (Test-Path -LiteralPath $exe) $exe
    if (-not (Test-Path -LiteralPath $exe)) { return }
    $observed = Get-ExeVersion $exe
    Add-Check 'the installed editor reports the release version' `
        ($observed.ExitCode -eq 0 -and $observed.Text -eq "mathtype-rs $($script:version)") `
        $observed.Text
    foreach ($relative in @(
            'mathtype-rs-word-addin.dll',
            'mathtype-rs-ole-server.exe',
            'install.ps1',
            'apps\libreoffice-addin\mathtype-rs-libreoffice-addin.oxt')) {
        $path = Join-Path $Directory $relative
        Add-Check "the installation holds $relative" (Test-Path -LiteralPath $path) $path
    }

    $configPath = Join-Path $env:APPDATA 'mathtype-rs\install.json'
    if (Test-Path -LiteralPath $configPath) {
        $config = Get-Content -Raw -LiteralPath $configPath | ConvertFrom-Json
        Add-Check 'install.json points at the installed editor' ([string]$config.editor -eq $exe) ([string]$config.editor)
    } else {
        Add-Check 'install.json points at the installed editor' $false $configPath
    }

    Add-Check 'the Word add-in is registered' (Test-Path -LiteralPath $wordAddinKey) $wordAddinKey
    Add-Check 'the machine-wide OLE class is registered' `
        (Test-Path -LiteralPath "HKLM:\Software\Classes\CLSID\$oleClassId") $oleClassId
    Add-Check 'the per-user OLE class is not registered' `
        (-not (Test-Path -LiteralPath "HKCU:\Software\Classes\CLSID\$oleClassId")) $oleClassId
    $localServerKey = "HKLM:\Software\Classes\CLSID\$oleClassId\LocalServer32"
    $localServer = if (Test-Path -LiteralPath $localServerKey) {
        (Get-ItemProperty -LiteralPath $localServerKey).'(default)'
    } else { '' }
    $expectedServer = '"' + (Join-Path $Directory 'mathtype-rs-ole-server.exe') + '" -Embedding'
    Add-Check 'the OLE class starts the installed server' ($localServer -eq $expectedServer) $localServer

    $wpsDir = Join-Path $env:APPDATA "kingsoft\wps\jsaddons\MathTypeRs_$($script:version)"
    Add-Check 'the WPS add-in is installed' (Test-Path -LiteralPath $wpsDir) $wpsDir
    $logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
    $expectedRun = '"' + $exe + '" --serve 0'
    Add-Check 'the bridge logon entry starts the installed editor' `
        ($null -ne $logon -and $logon.MathTypeRsBridge -eq $expectedRun) `
        $(if ($logon) { $logon.MathTypeRsBridge } else { '' })
    Add-Check 'the machine-wide uninstall entry exists' `
        (Test-Path -LiteralPath $uninstallKeyHklm) $uninstallKeyHklm
    Add-Check 'the per-user uninstall entry is absent' `
        (-not (Test-Path -LiteralPath $uninstallKeyHkcu)) $uninstallKeyHkcu

    $installLog = Join-Path $Directory 'install-log.txt'
    if (Test-Path -LiteralPath $installLog) {
        $log = Get-Content -Raw -LiteralPath $installLog
        Add-Check 'the install log records a full-mode configuration' ($log -match 'install scope: Machine') 'install-log.txt'
        Add-Check 'the install log records Word and WPS detection' `
            ($log -match 'detected Word=True WPS=True') 'install-log.txt'
        Add-Check 'the install log finished without a failure' `
            ($log -match 'configuration finished' -and $log -notmatch 'configuration failed') 'install-log.txt'
    } else {
        Add-Check 'the installation holds install-log.txt' $false $installLog
    }
}

function Assert-Uninstalled {
    Add-Check 'the Word add-in registration is gone' (-not (Test-Path -LiteralPath $wordAddinKey)) $wordAddinKey
    Add-Check 'the machine-wide OLE class is gone' `
        (-not (Test-Path -LiteralPath "HKLM:\Software\Classes\CLSID\$oleClassId")) $oleClassId
    Add-Check 'the per-user OLE class is gone' `
        (-not (Test-Path -LiteralPath "HKCU:\Software\Classes\CLSID\$oleClassId")) $oleClassId
    $wpsDir = Join-Path $env:APPDATA "kingsoft\wps\jsaddons\MathTypeRs_$($script:version)"
    Add-Check 'the WPS add-in directory is gone' (-not (Test-Path -LiteralPath $wpsDir)) $wpsDir
    $configPath = Join-Path $env:APPDATA 'mathtype-rs\install.json'
    Add-Check 'install.json is gone' (-not (Test-Path -LiteralPath $configPath)) $configPath
    $logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
    Add-Check 'the bridge logon entry is gone' ($null -eq $logon) ''
    Add-Check 'the machine-wide uninstall entry is gone' `
        (-not (Test-Path -LiteralPath $uninstallKeyHklm)) $uninstallKeyHklm
    Add-Check 'the per-user uninstall entry is gone' `
        (-not (Test-Path -LiteralPath $uninstallKeyHkcu)) $uninstallKeyHkcu
}

function Write-Manifest([string] $Overall) {
    $preflightLog = Join-Path $EvidenceRoot 'logs\preflight.log'
    $preflightStatus = if ($script:preflightFailures.Count -eq 0) { 'PASS' } else { 'FAIL' }
    $preflightHash = if (Test-Path -LiteralPath $preflightLog) { Get-Sha256 $preflightLog } else { '' }
    $preflight = [ordered]@{
        status = $preflightStatus
        log = 'logs/preflight.log'
        log_sha256 = $preflightHash
        failures = $script:preflightFailures.ToArray()
    }
    $setupFile = if ($Setup) { Split-Path -Leaf $Setup } else { '' }
    $zipFile = if ($Zip) { Split-Path -Leaf $Zip } else { '' }
    $architecture = $script:architecture
    $manifest = [ordered]@{
        schema = 1
        version = $script:version
        tag = $Tag
        source_commit = $SourceCommit
        ci_run_url = $CiRunUrl
        operator = $Operator
        artifacts = [ordered]@{
            setup = [ordered]@{
                file = $setupFile
                sha256 = $script:setupSha
                bytes = $script:setupBytes
            }
            zip = [ordered]@{
                file = $zipFile
                sha256 = $script:zipSha
                bytes = $script:zipBytes
            }
        }
        machine = [ordered]@{
            name = $env:COMPUTERNAME
            os = $script:osCaption
            version = $script:osVersion
            architecture = $architecture
            is_admin = $script:isAdmin
        }
        hosts = [ordered]@{
            word = $script:wordVersion
            wps = $script:wpsVersion
            libreoffice = $script:libreOfficeVersion
        }
        preflight = $preflight
        stages = $script:stages.ToArray()
        started_at = $script:startedAt
        finished_at = (Get-Date).ToString('o')
        overall = $Overall
    }
    $json = $manifest | ConvertTo-Json -Depth 10
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    [IO.File]::WriteAllText((Join-Path $EvidenceRoot 'manifest.json'), $json, $utf8)
}

# ---------------------------------------------------------------------------------------------
if ($PlanOnly) {
    Write-Host 'Windows install-to-edit smoke plan'
    Write-Host ''
    Write-Host 'Stages, in order:'
    foreach ($name in $requiredStages) { Write-Host "  - $name" }
    Write-Host ''
    Write-Host 'Required: elevated shell, 64-bit Windows, Microsoft Word, WPS Office,'
    Write-Host 'a clean VM snapshot with no existing mathtype-rs installation, and the'
    Write-Host 'setup.exe and zip from one tag CI run.'
    Write-Host "Architecture: $Architecture (this machine: $hostArch)"
    Write-Host 'LibreOffice is not part of the scripted stages; its .oxt post-install'
    Write-Host 'check is a manual item in docs/releases/RELEASE_CHECKLIST.md.'
    Write-Host ''
    Write-Host "Setup : $Setup"
    if ($Setup -and (Test-Path -LiteralPath $Setup)) { Write-Host ("        SHA256 " + (Get-Sha256 $Setup)) }
    Write-Host "Zip   : $Zip"
    if ($Zip -and (Test-Path -LiteralPath $Zip)) { Write-Host ("        SHA256 " + (Get-Sha256 $Zip)) }
    Write-Host "Tag   : $Tag"
    Write-Host "Run   : $CiRunUrl"
    Write-Host "Evidence root: $EvidenceRoot"
    Write-Host ''
    Write-Host 'No file was written.'
    exit 0
}

# Evidence is written even when preflight fails, so the failure has a reason on disk.
if (-not $EvidenceRoot) {
    Write-Host '[FAIL] -EvidenceRoot is required' -ForegroundColor Red
    exit 1
}
$EvidenceRoot = [IO.Path]::GetFullPath($EvidenceRoot)
if (Test-Path -LiteralPath $EvidenceRoot) {
    if (-not (Test-Path -LiteralPath $EvidenceRoot -PathType Container)) {
        Write-Host "[FAIL] the evidence root is a file: $EvidenceRoot" -ForegroundColor Red
        exit 1
    }
    if (@(Get-ChildItem -LiteralPath $EvidenceRoot -Force).Count -gt 0) {
        Write-Host "[FAIL] the evidence directory is not empty: $EvidenceRoot" -ForegroundColor Red
        Write-Host 'Restore the clean VM snapshot and use a new evidence directory.' -ForegroundColor Red
        exit 1
    }
} else {
    New-Item -ItemType Directory -Force -Path $EvidenceRoot | Out-Null
}
foreach ($sub in @('logs', 'screenshots', 'work')) {
    New-Item -ItemType Directory -Force -Path (Join-Path $EvidenceRoot $sub) | Out-Null
}

# ---------------------------------------------------------------------------------------------
$preflightLog = Join-Path $EvidenceRoot 'logs\preflight.log'
Start-Transcript -Path $preflightLog -Force | Out-Null
try {
    try {
    Write-Host 'Preflight'

    $onWindows = [Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT
    Add-PreflightCheck 'running on Windows' $onWindows ([Environment]::OSVersion.Platform.ToString())
    Add-PreflightCheck '64-bit operating system' ([Environment]::Is64BitOperatingSystem) ''
    Add-PreflightCheck 'the requested architecture matches this machine' `
        ($script:architecture -eq $script:hostArchitecture) `
        "$($script:architecture) requested on $($script:hostArchitecture)"
    Add-PreflightCheck 'Windows PowerShell 5.1 or newer' `
        ($PSVersionTable.PSVersion -ge [Version]'5.1') $PSVersionTable.PSVersion.ToString()

    try {
        $principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
        $script:isAdmin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    } catch {
        $script:isAdmin = $false
    }
    Add-PreflightCheck 'elevated administrator shell' $script:isAdmin 'full mode registers OLE machine-wide'

    try {
        $os = Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue
    } catch {
        $os = $null
    }
    $script:osCaption = if ($os) { [string]$os.Caption } else { '' }
    $script:osVersion = if ($os) { [string]$os.Version + ' build ' + [string]$os.BuildNumber } else { '' }
    Add-PreflightCheck 'the Windows version was read' ([bool]$script:osCaption -and [bool]$script:osVersion) $script:osVersion

    if ($Tag -match '^v(\d+\.\d+\.\d+)$') {
        $script:version = $Matches[1]
        Add-PreflightCheck 'the tag is vMAJOR.MINOR.PATCH' $true $Tag
    } else {
        Add-PreflightCheck 'the tag is vMAJOR.MINOR.PATCH' $false $Tag
    }

    $expectedSetup = if ($script:version) { "mathtype-rs-$($script:version)-windows-$($script:architecture)-setup.exe" } else { '' }
    $expectedZip = if ($script:version) { "mathtype-rs-$($script:version)-windows-$($script:architecture).zip" } else { '' }
    $setupLeaf = if ($Setup) { Split-Path -Leaf $Setup } else { '' }
    $zipLeaf = if ($Zip) { Split-Path -Leaf $Zip } else { '' }
    $setupExists = if ($Setup) { Test-Path -LiteralPath $Setup } else { $false }
    $zipExists = if ($Zip) { Test-Path -LiteralPath $Zip } else { $false }
    Add-PreflightCheck 'the setup artifact exists' $setupExists $Setup
    Add-PreflightCheck 'the setup artifact name carries the tag version' `
        ($setupExists -and $setupLeaf -eq $expectedSetup) $setupLeaf
    Add-PreflightCheck 'the zip artifact exists' $zipExists $Zip
    Add-PreflightCheck 'the zip artifact name carries the tag version' `
        ($zipExists -and $zipLeaf -eq $expectedZip) $zipLeaf
    if ($setupExists) {
        $script:setupSha = Get-Sha256 $Setup
        $script:setupBytes = (Get-Item -LiteralPath $Setup).Length
    }
    if ($zipExists) {
        $script:zipSha = Get-Sha256 $Zip
        $script:zipBytes = (Get-Item -LiteralPath $Zip).Length
    }

    Add-PreflightCheck 'the source checkout exists' ([bool]$RepoRoot -and (Test-Path -LiteralPath $RepoRoot)) $RepoRoot
    foreach ($scriptRelative in @(
            'apps\word-addin\verify.ps1',
            'apps\ole-server\verify.ps1',
            'apps\wps-addin\verify.ps1')) {
        $scriptPath = Join-Path $RepoRoot $scriptRelative
        Add-PreflightCheck "the source checkout holds $scriptRelative" (Test-Path -LiteralPath $scriptPath) $scriptPath
    }
    if (-not $SourceCommit) {
        try { $SourceCommit = (& git -C $RepoRoot rev-parse HEAD 2>$null | Out-String).Trim() } catch { }
    }
    Add-PreflightCheck 'the source commit is a 40-character SHA' ($SourceCommit -match '^[0-9a-fA-F]{40}$') $SourceCommit
    Add-PreflightCheck 'the CI run URL names a GitHub Actions run' `
        ($CiRunUrl -match '^https://github\.com/[^/]+/[^/]+/actions/runs/\d+([/?#].*)?$') $CiRunUrl
    Add-PreflightCheck 'an operator is recorded' ([bool]$Operator) $Operator

    try {
        $installed = @(Get-InstallSignals)
    } catch {
        $installed = @("could not inspect the installation state: $($_.Exception.Message)")
    }
    Add-PreflightCheck 'no existing mathtype-rs installation' ($installed.Count -eq 0) ($installed -join '; ')

    $processes = @()
    foreach ($name in @('WINWORD', 'wps', 'mathtype-rs', 'mathtype-ole-server')) {
        $processes += @(Get-Process -Name $name -ErrorAction SilentlyContinue |
            ForEach-Object { "$name pid $($_.Id)" })
    }
    Add-PreflightCheck 'Word, WPS, editor and object server are not running' `
        ($processes.Count -eq 0) ($processes -join ', ')

    try {
        $wordInstalled = Test-WordInstalled
    } catch {
        $wordInstalled = $false
    }
    Add-PreflightCheck 'Microsoft Word is installed' $wordInstalled ''
    if ($wordInstalled) {
        try { $script:wordVersion = Get-WordVersion } catch { $script:wordVersion = '' }
    }
    Add-PreflightCheck 'the Word version was read' ([bool]$script:wordVersion) $script:wordVersion

    $wpsExe = Find-WpsExecutable
    Add-PreflightCheck 'WPS Office is installed' ($null -ne $wpsExe) ''
    if ($wpsExe) { $script:wpsVersion = [string](Get-Item -LiteralPath $wpsExe).VersionInfo.ProductVersion }
    Add-PreflightCheck 'the WPS version was read' ([bool]$script:wpsVersion) $script:wpsVersion

    $soffice = Find-Soffice
    if ($soffice) {
        $script:libreOfficeVersion = [string](Get-Item -LiteralPath $soffice).VersionInfo.ProductVersion
        Write-Host "[note] LibreOffice $($script:libreOfficeVersion) is installed; its .oxt check is manual (see RELEASE_CHECKLIST.md)"
    } else {
        Write-Host '[note] LibreOffice was not found; the manual .oxt check still has to be done on a VM that has it'
    }

    $listeners = @()
    try { $listeners = @(Get-NetTCPConnection -LocalPort 8760 -State Listen -ErrorAction SilentlyContinue) } catch { }
    Add-PreflightCheck 'port 8760 is free' ($listeners.Count -eq 0) 'a conversion bridge is already listening'
    } catch {
        $message = "preflight stopped early: $($_.Exception.Message)"
        $script:preflightFailures.Add($message) | Out-Null
        Write-Host "[FAIL] $message" -ForegroundColor Red
    }
} finally {
    Stop-Transcript | Out-Null
}

if ($script:preflightFailures.Count -gt 0) {
    Write-Host ''
    Write-Host 'Preflight failed; no stage ran.' -ForegroundColor Red
    foreach ($failure in $script:preflightFailures) { Write-Host "  - $failure" -ForegroundColor Red }
    Write-Manifest 'FAIL'
    Restore-SkipHosts
    Write-Host "evidence written to $EvidenceRoot" -ForegroundColor Yellow
    exit 1
}

Write-Host ''
Write-Host 'Preflight passed.' -ForegroundColor Green

# ---------------------------------------------------------------------------------------------
Invoke-Stage 'install-full' 'Standard full-mode installation' $false {
    $setupLog = Join-Path $EvidenceRoot 'logs\setup-install.log'
    $code = Invoke-SetupProcess $Setup @(
        '/ALLUSERS', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$setupLog`""
    ) 600
    Add-Check 'the installer exited with code 0' ($code -eq 0) "exit code $code"
    Add-StageExtraLog $setupLog
    $script:installDir = Get-InstalledDirectory
    Add-Check 'the installer wrote an installation directory' `
        ([bool]$script:installDir -and (Test-Path -LiteralPath $script:installDir)) $script:installDir
    if ($script:installDir -and (Test-Path -LiteralPath $script:installDir)) {
        Add-StageExtraLog (Join-Path $script:installDir 'install-log.txt') 'install-log-full.txt'
        Assert-FullInstall $script:installDir
    }
}

Invoke-Stage 'word-smoke' 'Word installed-mode smoke' $false {
    $verify = Join-Path $RepoRoot 'apps\word-addin\verify.ps1'
    Add-Check 'the Word acceptance script exists' (Test-Path -LiteralPath $verify) $verify
    if (Test-Path -LiteralPath $verify) {
        & $verify -Installed -InstallDir $script:installDir
        $code = $LASTEXITCODE
        Add-Check 'the Word acceptance script exited with code 0' ($code -eq 0) "exit code $code"
    }
}

Invoke-Stage 'ole-smoke' 'OLE installed-mode smoke' $false {
    $verify = Join-Path $RepoRoot 'apps\ole-server\verify.ps1'
    $shot = Join-Path $EvidenceRoot 'screenshots\ole-wps-window.png'
    Add-Check 'the OLE acceptance script exists' (Test-Path -LiteralPath $verify) $verify
    if (Test-Path -LiteralPath $verify) {
        & $verify -Installed -InstallDir $script:installDir -Scope Machine -ScreenshotPath $shot
        $code = $LASTEXITCODE
        if (Test-Path -LiteralPath $shot) { Add-StageScreenshot $shot }
        Add-Check 'the OLE acceptance script exited with code 0' ($code -eq 0) "exit code $code"
    }
}

Invoke-Stage 'wps-smoke' 'WPS first-enable and edit smoke' $true {
    $verify = Join-Path $RepoRoot 'apps\wps-addin\verify.ps1'
    $shot = Join-Path $EvidenceRoot 'screenshots\wps-first-enable.png'
    $bridgeLog = Join-Path $EvidenceRoot 'logs\bridge.log'
    $bridgeErrorLog = Join-Path $EvidenceRoot 'logs\bridge.err.log'
    $bridgeExe = Join-Path $script:installDir 'mathtype-rs.exe'
    Add-Check 'the WPS acceptance script exists' (Test-Path -LiteralPath $verify) $verify
    Add-Check 'the installed editor is available for the bridge' (Test-Path -LiteralPath $bridgeExe) $bridgeExe
    if ((Test-Path -LiteralPath $verify) -and (Test-Path -LiteralPath $bridgeExe)) {
        # The bridge prints its start line and every request to stdout; WPS verify watches that
        # log for the add-in health probe.
        $script:bridgeProcess = Start-Process -FilePath $bridgeExe -ArgumentList @('--serve', '8760') `
            -RedirectStandardOutput $bridgeLog -RedirectStandardError $bridgeErrorLog `
            -PassThru -WindowStyle Hidden
        $ready = $false
        $deadline = (Get-Date).AddSeconds(30)
        while ((Get-Date) -lt $deadline) {
            if (Test-Path -LiteralPath $bridgeLog) {
                $text = Get-Content -Raw -LiteralPath $bridgeLog -ErrorAction SilentlyContinue
                if ($text -match 'listening on') { $ready = $true; break }
            }
            Start-Sleep -Milliseconds 200
        }
        Add-Check 'the conversion bridge started on port 8760' $ready $bridgeLog

        & $verify -Installed -InstallDir $script:installDir -BridgeLog $bridgeLog `
            -ManualConfirm -ScreenshotPath $shot
        $code = $LASTEXITCODE
        if (Test-Path -LiteralPath $shot) { Add-StageScreenshot $shot }
        Add-Check 'the WPS acceptance script exited with code 0' ($code -eq 0) "exit code $code"
        Add-Check 'the WPS screenshot was captured' (Test-Path -LiteralPath $shot) $shot
        $script:currentStage.manual_confirmed_by = $Operator
        $script:currentStage.manual_confirmed_at = (Get-Date).ToString('o')
        # The manual edit opens the installed editor. Do not leave it running into the uninstall
        # stage, where it would keep the installed executable locked. The bridge is a separate
        # process and is stopped before its log is hashed.
        Get-Process -Name mathtype-rs -ErrorAction SilentlyContinue |
            Where-Object { $null -eq $script:bridgeProcess -or $_.Id -ne $script:bridgeProcess.Id } |
            Stop-Process -Force -ErrorAction SilentlyContinue
        if ($null -ne $script:bridgeProcess -and -not $script:bridgeProcess.HasExited) {
            Stop-Process -Id $script:bridgeProcess.Id -Force -ErrorAction SilentlyContinue
            $script:bridgeProcess.WaitForExit(10000) | Out-Null
        }
        $script:bridgeProcess = $null
        Add-StageExtraLog $bridgeLog
        Add-StageExtraLog $bridgeErrorLog
    }
}

Invoke-Stage 'uninstall-reinstall' 'Uninstall and reinstall' $false {
    $directory = $script:installDir
    Add-Check 'there is an installation to uninstall' `
        ([bool]$directory -and (Test-Path -LiteralPath $directory)) $directory
    if ($directory -and (Test-Path -LiteralPath $directory)) {
        $uninstallLog = Join-Path $EvidenceRoot 'logs\setup-uninstall.log'
        $code = Invoke-Uninstall $directory $uninstallLog
        Add-Check 'the uninstaller exited with code 0' ($code -eq 0) "exit code $code"
        Add-Check 'the installation directory is gone' (Wait-PathGone $directory 60) $directory
        Assert-Uninstalled
        # Hash after the uninstaller's child has finished so the log handle is released.
        Add-StageExtraLog $uninstallLog
    }

    $reinstallLog = Join-Path $EvidenceRoot 'logs\setup-reinstall.log'
    $code = Invoke-SetupProcess $Setup @(
        '/ALLUSERS', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$reinstallLog`""
    ) 600
    Add-Check 'the installer exited with code 0 on reinstall' ($code -eq 0) "exit code $code"
    Add-StageExtraLog $reinstallLog
    $script:installDir = Get-InstalledDirectory
    Add-Check 'the reinstall wrote an installation directory' `
        ([bool]$script:installDir -and (Test-Path -LiteralPath $script:installDir)) $script:installDir
    if ($script:installDir -and (Test-Path -LiteralPath $script:installDir)) {
        Add-StageExtraLog (Join-Path $script:installDir 'install-log.txt') 'install-log-reinstall.txt'
        Assert-FullInstall $script:installDir
    }
}

Invoke-Stage 'portable-zip' 'Portable zip extraction and install' $false {
    # Remove the installer-based copy first so the portable registration is unambiguous.
    $directory = $script:installDir
    if ($directory -and (Test-Path -LiteralPath $directory)) {
        $uninstallLog = Join-Path $EvidenceRoot 'logs\setup-uninstall-before-portable.log'
        $code = Invoke-Uninstall $directory $uninstallLog
        Add-Check 'the installer-based copy was removed before the zip smoke' `
            ($code -eq 0 -and (Wait-PathGone $directory 60)) "exit code $code"
        Assert-Uninstalled
        Add-StageExtraLog $uninstallLog
    }

    $work = Join-Path $EvidenceRoot 'work\portable'
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $work | Out-Null
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    Expand-Archive -LiteralPath $Zip -DestinationPath $work -Force

    $exe = Join-Path $work 'mathtype-rs.exe'
    Add-Check 'the zip holds the editor' (Test-Path -LiteralPath $exe) $exe
    if (Test-Path -LiteralPath $exe) {
        $observed = Get-ExeVersion $exe
        Add-Check 'the extracted editor reports the release version' `
            ($observed.ExitCode -eq 0 -and $observed.Text -eq "mathtype-rs $($script:version)") `
            $observed.Text
    }

    $installScript = Join-Path $work 'install.ps1'
    Add-Check 'the zip holds install.ps1' (Test-Path -LiteralPath $installScript) $installScript
    if (Test-Path -LiteralPath $installScript) {
        & $installScript
        $code = $LASTEXITCODE
        Add-Check 'install.ps1 configured the portable copy' ($code -eq 0) "exit code $code"

        $configPath = Join-Path $env:APPDATA 'mathtype-rs\install.json'
        if (Test-Path -LiteralPath $configPath) {
            $config = Get-Content -Raw -LiteralPath $configPath | ConvertFrom-Json
            Add-Check 'the portable install.json points at the extracted editor' `
                ([string]$config.editor -eq $exe) ([string]$config.editor)
        } else {
            Add-Check 'the portable install.json points at the extracted editor' $false $configPath
        }

        $wordDll = Join-Path $work 'mathtype-rs-word-addin.dll'
        $inprocKey = "HKCU:\Software\Classes\CLSID\$wordClassId\InprocServer32"
        $inproc = if (Test-Path -LiteralPath $inprocKey) {
            (Get-ItemProperty -LiteralPath $inprocKey).'(default)'
        } else { '' }
        Add-Check 'the portable Word add-in points at the extracted DLL' ($inproc -eq $wordDll) $inproc

        $wpsDir = Join-Path $env:APPDATA "kingsoft\wps\jsaddons\MathTypeRs_$($script:version)"
        Add-Check 'the portable WPS add-in is installed' (Test-Path -LiteralPath $wpsDir) $wpsDir
        $logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
        $expectedRun = '"' + $exe + '" --serve 0'
        Add-Check 'the portable logon entry starts the extracted editor' `
            ($null -ne $logon -and $logon.MathTypeRsBridge -eq $expectedRun) `
            $(if ($logon) { $logon.MathTypeRsBridge } else { '' })
        Add-StageExtraLog (Join-Path $work 'install-log.txt') 'install-log-portable.txt'

        & $installScript -Uninstall
        $code = $LASTEXITCODE
        Add-Check 'install.ps1 -Uninstall exited with code 0' ($code -eq 0) "exit code $code"
        Assert-Uninstalled
    }
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}

# ---------------------------------------------------------------------------------------------
$failedStages = @($script:stages | Where-Object { $_.status -ne 'PASS' })
$overall = if ($script:preflightFailures.Count -eq 0 -and
    $script:stages.Count -eq $requiredStages.Count -and $failedStages.Count -eq 0) { 'PASS' } else { 'FAIL' }
Write-Manifest $overall

Restore-SkipHosts
if ($null -ne $script:bridgeProcess -and -not $script:bridgeProcess.HasExited) {
    Stop-Process -Id $script:bridgeProcess.Id -Force -ErrorAction SilentlyContinue
}

Write-Host ''
Write-Host "Evidence: $EvidenceRoot"
Write-Host "Overall: $overall"
if ($overall -ne 'PASS') {
    foreach ($stage in $failedStages) { Write-Host "  failed stage: $($stage.name)" -ForegroundColor Red }
    exit 1
}
exit 0
