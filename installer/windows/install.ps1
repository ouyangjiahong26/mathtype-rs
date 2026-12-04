<#
.SYNOPSIS
    Configures the mathtype-rs add-ins for the hosts installed on this machine.

.DESCRIPTION
    The Windows installer and the portable zip both run this script. It looks for
    Microsoft Word, WPS 文字 and LibreOffice, then runs the matching registration
    script for each host it finds:

      * Word is detected through the Office registry keys or winword.exe.
      * WPS is detected through its per-user or machine-wide installation directory.
      * LibreOffice is detected through soffice.exe, and its .oxt is installed with
        the unopkg tool that sits next to it.

    A host that is not installed is skipped and written to the log. Detecting no
    host is a valid outcome, not an error.

    -Scope Machine is the full install: the OLE object server is registered
    machine-wide, so Word can insert and open embedded equations. -Scope Lite
    (the default) installs only the per-user add-ins and leaves OLE alone; Word
    embedded equations are then unavailable and the add-in says why.

    The script is also the uninstall entry: pass -Uninstall to remove the Word,
    OLE and WPS registrations and the LibreOffice extension. Every uninstall step
    is idempotent, so a host that was skipped at install time is harmless here.
#>
[CmdletBinding()]
param(
    [switch] $Uninstall,

    [ValidateSet('Machine', 'Lite', 'User')]
    [string] $Scope = 'Lite'
)

$ErrorActionPreference = 'Stop'

# `User` is the old name for the per-user install; keep it as an alias for portable scripts.
if ($Scope -eq 'User') { $Scope = 'Lite' }

$root = $PSScriptRoot
$logPath = if ($Uninstall) {
    Join-Path $env:TEMP 'mathtype-rs-uninstall.log'
} else {
    Join-Path $root 'install-log.txt'
}

$editor = Join-Path $root 'mathtype-rs.exe'
$wordAddin = Join-Path $root 'mathtype-rs-word-addin.dll'
$oleServer = Join-Path $root 'mathtype-rs-ole-server.exe'
$wpsAddin = Join-Path $root 'apps\wps-addin'
$wordScripts = Join-Path $root 'apps\word-addin'
$oleScripts = Join-Path $root 'apps\ole-server'
$oxt = Join-Path $root 'apps\libreoffice-addin\mathtype-rs-libreoffice-addin.oxt'

function Write-Log([string] $Message) {
    $line = '{0} {1}' -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $Message
    Write-Host $line
    Add-Content -LiteralPath $logPath -Value $line -Encoding UTF8
}

function Write-InstallConfig {
    if (-not $env:APPDATA) {
        Write-Log 'skipped install config: APPDATA is not set'
        return
    }
    $directory = Join-Path $env:APPDATA 'mathtype-rs'
    New-Item -ItemType Directory -Force -Path $directory | Out-Null
    $path = Join-Path $directory 'install.json'
    $json = [ordered]@{ editor = $editor } | ConvertTo-Json -Compress
    $utf8 = New-Object System.Text.UTF8Encoding -ArgumentList $false
    [IO.File]::WriteAllText($path, $json, $utf8)
    Write-Log "wrote install config $path"
}

function Remove-InstallConfig {
    if (-not $env:APPDATA) { return }
    foreach ($name in @('install.json', 'bridge.json')) {
        $path = Join-Path $env:APPDATA "mathtype-rs\$name"
        Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    }
}

function Test-WordInstalled {
    foreach ($hive in @(
            'HKCU:\Software\Microsoft\Office',
            'HKLM:\SOFTWARE\Microsoft\Office',
            'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Office')) {
        if (-not (Test-Path -LiteralPath $hive)) { continue }
        if (Test-Path -LiteralPath (Join-Path $hive 'Word')) { return $true }
        foreach ($version in @(Get-ChildItem -LiteralPath $hive -ErrorAction SilentlyContinue)) {
            if (Test-Path -LiteralPath (Join-Path $hive ($version.PSChildName + '\Word'))) {
                return $true
            }
        }
    }
    foreach ($appPath in @(
            'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\WINWORD.EXE',
            'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths\WINWORD.EXE')) {
        if (Test-Path -LiteralPath $appPath) { return $true }
    }
    return [bool](Get-Command winword.exe -ErrorAction SilentlyContinue)
}

function Test-WpsInstalled {
    $candidates = @()
    if ($env:APPDATA) { $candidates += (Join-Path $env:APPDATA 'kingsoft\wps') }
    if ($env:LOCALAPPDATA) { $candidates += (Join-Path $env:LOCALAPPDATA 'Kingsoft') }
    foreach ($base in @($env:ProgramFiles, ${env:ProgramFiles(x86)})) {
        if ($base) { $candidates += (Join-Path $base 'Kingsoft\WPS Office') }
    }
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate) { return $true }
    }
    foreach ($key in @(
            'HKCU:\Software\Kingsoft\WPS Office',
            'HKLM:\SOFTWARE\Kingsoft\WPS Office',
            'HKLM:\SOFTWARE\WOW6432Node\Kingsoft\WPS Office')) {
        if (Test-Path -LiteralPath $key) { return $true }
    }
    return $false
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

function Find-Unopkg([string] $Soffice) {
    $directory = Split-Path -Parent $Soffice
    foreach ($name in @('unopkg.com', 'unopkg.exe')) {
        $candidate = Join-Path $directory $name
        if (Test-Path -LiteralPath $candidate) { return $candidate }
    }
    $command = Get-Command unopkg.com -ErrorAction SilentlyContinue
    if (-not $command) { $command = Get-Command unopkg.exe -ErrorAction SilentlyContinue }
    if ($command) { return $command.Source }
    return $null
}

function Invoke-Step([string] $Description, [scriptblock] $Action) {
    Write-Log "running: $Description"
    try {
        & $Action
    } catch {
        Write-Log "step failed: ${Description}: $($_.Exception.Message)"
        throw
    }
}

function Stop-Bridge {
    # 安装目录里的可执行文件被常驻的转换桥占用时，卸载器删不掉它。桥由 WPS 的
    # 登录自启动项拉起，命令行带 --serve 与端口，只停这一类进程，不动编辑器。
    try {
        $bridges = @(Get-CimInstance Win32_Process -Filter "Name='mathtype-rs.exe'" -ErrorAction SilentlyContinue |
            Where-Object { $_.CommandLine -and $_.CommandLine -match '--serve(?:[ =]\d+)?(?:\s|$)' })
        foreach ($bridge in $bridges) {
            Stop-Process -Id $bridge.ProcessId -Force -ErrorAction SilentlyContinue
        }
        if ($bridges.Count -gt 0) {
            Write-Log "stopped $($bridges.Count) running bridge process(es)"
        }
    } catch {
        Write-Log "could not inspect running bridge processes: $($_.Exception.Message)"
    }
}

function Uninstall-Addons {
    $failures = @()

    Stop-Bridge

    if (Test-Path -LiteralPath (Join-Path $wpsAddin 'uninstall.ps1')) {
        try { Invoke-Step 'remove WPS add-in' { & (Join-Path $wpsAddin 'uninstall.ps1') } }
        catch { $failures += "WPS: $($_.Exception.Message)" }
    }

    if (Test-Path -LiteralPath (Join-Path $wordScripts 'uninstall.ps1')) {
        try { Invoke-Step 'remove Word add-in' { & (Join-Path $wordScripts 'uninstall.ps1') } }
        catch { $failures += "Word: $($_.Exception.Message)" }
    }

    if (Test-Path -LiteralPath (Join-Path $oleScripts 'uninstall.ps1')) {
        $oleScopes = if ($Scope -eq 'Machine') { @('Machine', 'User') } else { @('User') }
        foreach ($oleScope in $oleScopes) {
            try {
                Invoke-Step "remove OLE object server ($oleScope)" {
                    & (Join-Path $oleScripts 'uninstall.ps1') -Scope $oleScope
                }
            } catch { $failures += "OLE ($oleScope): $($_.Exception.Message)" }
        }
    }

    # The Windows host smoke skips LibreOffice so a VM that has it cannot change the scripted
    # result. Honour the same switch here; removing an extension that was never installed makes
    # unopkg exit non-zero and would fail an otherwise clean uninstall.
    $skipHosts = @()
    if ($env:MATHTYPE_RS_TEST_SKIP_HOSTS) {
        $skipHosts = @($env:MATHTYPE_RS_TEST_SKIP_HOSTS -split ',' | ForEach-Object { $_.Trim().ToLowerInvariant() })
    }
    $soffice = Find-Soffice
    if ($soffice -and -not ($skipHosts -contains 'libreoffice')) {
        $unopkg = Find-Unopkg $soffice
        if ($unopkg) {
            try {
                Invoke-Step 'remove LibreOffice extension' { & $unopkg remove org.cislunarspace.mathtyper.addin }
                if ($LASTEXITCODE -ne 0) {
                    $failures += "LibreOffice: unopkg remove exit $LASTEXITCODE"
                }
            } catch { $failures += "LibreOffice: $($_.Exception.Message)" }
        }
    } elseif ($skipHosts -contains 'libreoffice') {
        Write-Log 'skipped LibreOffice extension removal: MATHTYPE_RS_TEST_SKIP_HOSTS'
    }

    if ($failures.Count -gt 0) {
        throw ('uninstall finished with errors: ' + ($failures -join '; '))
    }
}

if ($Uninstall) {
    try { Uninstall-Addons } finally { Remove-InstallConfig }
    exit 0
}

if (-not (Test-Path -LiteralPath $editor)) { throw "missing editor: $editor" }
if (-not (Test-Path -LiteralPath $wordAddin)) { throw "missing Word add-in: $wordAddin" }
if (-not (Test-Path -LiteralPath $oleServer)) { throw "missing OLE server: $oleServer" }
if (-not (Test-Path -LiteralPath (Join-Path $wpsAddin 'install.ps1'))) { throw "missing WPS add-in: $wpsAddin" }
if (-not (Test-Path -LiteralPath $oxt)) { throw "missing LibreOffice extension: $oxt" }

Set-Content -LiteralPath $logPath -Value '' -Encoding UTF8
$editorVersion = (& $editor --version | Out-String).Trim() -replace '^mathtype-rs ', ''
Write-Log "mathtype-rs $editorVersion at $root"
Write-Log "install scope: $Scope"

$word = Test-WordInstalled
$wps = Test-WpsInstalled
$soffice = Find-Soffice

# 冒烟测试用这个变量跳过一个宿主，避免运行器上预装的 LibreOffice 让结果
# 不可重复。正常安装不设它，按实际检测结果走。
$skipHosts = $env:MATHTYPE_RS_TEST_SKIP_HOSTS
if ($skipHosts) {
    $names = @($skipHosts -split ',' | ForEach-Object { $_.Trim().ToLowerInvariant() })
    if ($names -contains 'word') { $word = $false }
    if ($names -contains 'wps') { $wps = $false }
    if ($names -contains 'libreoffice') { $soffice = $null }
    Write-Log "host detection skipped by MATHTYPE_RS_TEST_SKIP_HOSTS=$skipHosts"
}
Write-Log ('detected Word={0} WPS={1} LibreOffice={2}' -f $word, $wps, [bool]$soffice)

try {
    if ($word) {
        Invoke-Step 'register Word add-in' {
            & (Join-Path $wordScripts 'install.ps1') -Library $wordAddin -ImagesSource (Join-Path $wpsAddin 'images')
        }
        if ($Scope -eq 'Machine') {
            Invoke-Step 'register OLE object server machine-wide' {
                & (Join-Path $oleScripts 'install.ps1') -Server $oleServer -Editor $editor -Scope Machine
            }
            $oleClassId = (& $oleServer --registration | Where-Object { $_ -like 'clsid=*' }) -replace '^clsid=', ''
            if (-not $oleClassId) { throw 'the OLE server did not report its CLSID' }
            if (-not (Test-Path -LiteralPath "HKLM:\Software\Classes\CLSID\$oleClassId")) {
                throw "OLE registration did not create HKLM:\Software\Classes\CLSID\$oleClassId"
            }
        } else {
            Write-Log 'skipped OLE object server: lite install, Word embedded equations are unavailable'
        }
    } else {
        Write-Log 'skipped Word add-in: Word not detected'
    }

    if ($wps) {
        Invoke-Step 'install WPS add-in' { & (Join-Path $wpsAddin 'install.ps1') -Binary $editor }
    } else {
        Write-Log 'skipped WPS add-in: WPS not detected'
    }

    if ($soffice) {
        $unopkg = Find-Unopkg $soffice
        if (-not $unopkg) { throw "LibreOffice is installed but unopkg was not found next to $soffice" }
        Invoke-Step 'install LibreOffice extension' { & $unopkg add -f $oxt }
        if ($LASTEXITCODE -ne 0) {
            throw "unopkg add failed with exit code $LASTEXITCODE. Close LibreOffice and run this script again."
        }
    } else {
        Write-Log 'skipped LibreOffice extension: LibreOffice not detected'
    }
} catch {
    # 任一步失败时把已经写入的注册清掉，避免留下指向即将被删除的文件的键。
    Write-Log "configuration failed: $($_.Exception.Message)"
    # 安装失败会触发 Inno 回滚并删除安装目录，日志跟着消失。把异常另存到
    # %TEMP%，CI 的冒烟测试才能在安装目录被清掉后读到原因。
    try {
        [IO.File]::WriteAllText(
            (Join-Path $env:TEMP 'mathtype-rs-install-error.txt'),
            $_.Exception.Message)
    } catch {
        Write-Log "could not write the error file: $($_.Exception.Message)"
    }
    try {
        Uninstall-Addons
    } catch {
        Write-Log "rollback failed: $($_.Exception.Message)"
    }
    throw
}

Write-InstallConfig
Write-Log 'configuration finished'
