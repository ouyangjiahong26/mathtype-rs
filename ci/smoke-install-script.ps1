<#
.SYNOPSIS
    Smoke-tests installer/windows/install-mathtype-rs.ps1 against the public latest release.

.DESCRIPTION
    The script is the one-command install path for Windows users, so the smoke runs it the two
    ways users run it. The published text goes through [scriptblock]::Create, and the file goes
    through powershell -File. Both download the latest GitHub Release, so the smoke needs network
    access and a published release.

    Stages:
      1. A wrong -Sha256 is rejected before anything runs, as a file and through
         [scriptblock]::Create, and nothing gets installed. A marker written after the
         scriptblock call proves the failing script returned. Calling exit there would close
         the user's PowerShell under Invoke-Expression.
      2. The scriptblock form with -Quiet installs the latest release for the current user and
         returns to the caller, checked by the same marker.
      3. The installed editor reports the version the script printed, and the uninstall entry
         agrees.
      4. The registered uninstaller removes the install directory, the uninstall entry and both
         shortcuts.

    A machine that already has mathtype-rs fails the smoke with the uninstall entries and
    directory that were found, because the smoke never replaces an existing installation and a
    runner should not have one before this step. -SkipIfInstalled skips instead, for a developer
    machine. LibreOffice is skipped through MATHTYPE_RS_TEST_SKIP_HOSTS for the same reason as in
    ci/release/package-windows.ps1.

    Windows PowerShell 5.1 turns a native command's stderr into a terminating error under Stop.
    This script leaves ErrorActionPreference alone and runs children with redirected output.

.PARAMETER SkipIfInstalled
    Skips instead of failing when mathtype-rs is already installed on this machine.
#>
[CmdletBinding()]
param(
    [switch] $SkipIfInstalled
)

$root = Split-Path -Parent $PSScriptRoot
$script = Join-Path $root 'installer\windows\install-mathtype-rs.ps1'
if (-not (Test-Path -LiteralPath $script)) { throw "Missing install script: $script" }

$powerShell = Join-Path $env:WINDIR 'System32\WindowsPowerShell\v1.0\powershell.exe'
$appId = '{7E2C4B19-8A63-4D52-9C41-3F86B0D5E7A2}_is1'
$uninstallKeys = @(
    "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$appId",
    "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$appId",
    "HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\$appId"
)
$installRoot = Join-Path $env:LOCALAPPDATA 'Programs\mathtype-rs'
$editor = Join-Path $installRoot 'mathtype-rs.exe'
$shortcuts = @(
    (Join-Path ([Environment]::GetFolderPath('Desktop')) 'mathtype-rs.lnk'),
    (Join-Path ([Environment]::GetFolderPath('Programs')) 'mathtype-rs.lnk')
)
$work = Join-Path $env:TEMP ('mathtype-rs-install-smoke-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null

function Assert-NotInstalled([string] $Stage) {
    foreach ($key in $uninstallKeys) {
        if (Test-Path -LiteralPath $key) { throw "$Stage left the uninstall entry behind: $key" }
    }
    if (Test-Path -LiteralPath $installRoot) { throw "$Stage left $installRoot behind" }
    foreach ($shortcut in $shortcuts) {
        if (Test-Path -LiteralPath $shortcut) { throw "$Stage left $shortcut behind" }
    }
}

function Get-InstallLeftovers {
    # The uninstall entries and the install directory are what an installation leaves behind.
    $found = @($uninstallKeys | Where-Object { Test-Path -LiteralPath $_ })
    if (Test-Path -LiteralPath $installRoot) { $found += $installRoot }
    return $found
}

function Invoke-ChildPowerShell([string[]] $Arguments, [string] $Label) {
    $stdout = Join-Path $work "$Label.out.txt"
    $stderr = Join-Path $work "$Label.err.txt"
    $process = Start-Process -FilePath $powerShell -ArgumentList $Arguments `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru -Wait
    # A child that printed nothing leaves an empty file, and Get-Content -Raw returns no string
    # for one. ReadAllText returns an empty string instead.
    return [pscustomobject]@{
        ExitCode = $process.ExitCode
        Output = ([IO.File]::ReadAllText($stdout) -replace '\s+', ' ').Trim()
        Error = ([IO.File]::ReadAllText($stderr) -replace '\s+', ' ').Trim()
    }
}

function Invoke-ScriptblockForm([string] $Arguments, [string] $Label) {
    # The text is read the way irm returns the published copy. The marker is written after the
    # call, so it exists only if the script returned instead of exiting the host.
    $marker = Join-Path $work "$Label.returned.txt"
    $child = @"
`$text = [IO.File]::ReadAllText('$script', [Text.Encoding]::UTF8)
& ([scriptblock]::Create(`$text)) $Arguments
Set-Content -LiteralPath '$marker' -Value 'returned'
"@
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($child))
    $childArguments = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', $encoded)
    $result = Invoke-ChildPowerShell $childArguments $Label
    $returned = Test-Path -LiteralPath $marker
    Add-Member -InputObject $result -NotePropertyName Returned -NotePropertyValue $returned
    return $result
}

function Remove-Installation([string] $Stage) {
    if (-not (Test-Path -LiteralPath $installRoot)) { return }
    $uninstaller = Join-Path $installRoot 'unins000.exe'
    if (-not (Test-Path -LiteralPath $uninstaller)) { throw "${Stage}: no uninstaller in $installRoot" }
    $process = Start-Process -FilePath $uninstaller `
        -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru
    if (-not $process.WaitForExit(300000)) {
        try { $process.Kill() } catch { }
        throw "${Stage}: the uninstaller did not exit in 300 seconds"
    }
    if ($process.ExitCode -ne 0) { throw "${Stage}: the uninstaller exited with code $($process.ExitCode)" }
    # The uninstaller removes the directory after it exits, so poll instead of trusting the exit.
    for ($i = 0; $i -lt 60 -and (Test-Path -LiteralPath $installRoot); $i++) {
        Start-Sleep -Milliseconds 500
    }
}

$leftovers = @(Get-InstallLeftovers)
if ($leftovers.Count -gt 0) {
    $found = $leftovers -join ', '
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    if (-not $SkipIfInstalled) {
        throw "mathtype-rs is already installed on this machine ($found). The smoke does not replace an existing installation, and a runner should not have one before this step. Pass -SkipIfInstalled to skip."
    }
    Write-Host "skipping: mathtype-rs is already installed on this machine ($found)"
    exit 0
}
foreach ($shortcut in $shortcuts) {
    if (Test-Path -LiteralPath $shortcut) { throw "A mathtype-rs shortcut is already present: $shortcut" }
}

$savedSkipHosts = $env:MATHTYPE_RS_TEST_SKIP_HOSTS
$env:MATHTYPE_RS_TEST_SKIP_HOSTS = 'libreoffice'
try {
    # 1. A wrong hash stops the script before the installer runs, in both invocation styles.
    $wrongHash = '0' * 64
    $rejectedFile = Invoke-ChildPowerShell @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$script`"",
        '-Quiet', '-Sha256', $wrongHash
    ) 'rejected-hash-file'
    if ($rejectedFile.ExitCode -eq 0) { throw 'A wrong -Sha256 was accepted when run as a file.' }
    if ($rejectedFile.Error -notmatch 'SHA256 mismatch') {
        throw "Expected a SHA256 mismatch from the file form, got exit code $($rejectedFile.ExitCode): $($rejectedFile.Error)"
    }

    $rejectedScriptblock = Invoke-ScriptblockForm "-Quiet -Sha256 $wrongHash" 'rejected-hash-scriptblock'
    if (-not $rejectedScriptblock.Returned) {
        throw "The failing scriptblock form did not return to the caller (exit code $($rejectedScriptblock.ExitCode)): $($rejectedScriptblock.Error)"
    }
    if ($rejectedScriptblock.Error -notmatch 'SHA256 mismatch') {
        throw "Expected a SHA256 mismatch from the scriptblock form: $($rejectedScriptblock.Output) $($rejectedScriptblock.Error)"
    }
    Assert-NotInstalled 'A rejected hash'

    # 2. The scriptblock form installs the latest release and returns to the caller.
    $installed = Invoke-ScriptblockForm '-Quiet' 'scriptblock-install'
    if (-not $installed.Returned) {
        throw "The script did not return to the caller (exit code $($installed.ExitCode)): $($installed.Error)"
    }
    if ($installed.Output -notmatch 'mathtype-rs (\d+\.\d+\.\d+) installed for the current user \((x64|arm64)\)') {
        throw "The script did not report an install (exit code $($installed.ExitCode)): $($installed.Output) $($installed.Error)"
    }
    $version = $Matches[1]
    Write-Host "installed $version ($($Matches[2])) through the scriptblock form"

    # 3. The installed files agree with what the script reported.
    if (-not (Test-Path -LiteralPath $editor)) { throw "The editor is missing: $editor" }
    $reported = (& $editor --version | Out-String).Trim()
    if ($reported -ne "mathtype-rs $version") {
        throw "The installed editor reports '$reported', expected 'mathtype-rs $version'"
    }
    $entry = Get-ItemProperty -LiteralPath $uninstallKeys[0]
    if ($entry.DisplayVersion -ne $version) {
        throw "The uninstall entry records version $($entry.DisplayVersion), expected $version"
    }
    $log = Get-Content -Raw -LiteralPath (Join-Path $installRoot 'install-log.txt')
    if ($log -notmatch 'configuration finished') { throw "The host configuration did not finish: $log" }

    # 4. The registered uninstaller takes everything with it.
    Remove-Installation 'Uninstall'
    Assert-NotInstalled 'The uninstall'
} finally {
    $env:MATHTYPE_RS_TEST_SKIP_HOSTS = $savedSkipHosts
    if (Test-Path -LiteralPath $installRoot) {
        try { Remove-Installation 'Cleanup' } catch { Write-Host "cleanup failed: $($_.Exception.Message)" }
    }
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host "PASS: install script smoke against $version"
