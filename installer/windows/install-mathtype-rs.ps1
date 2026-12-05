<#
.SYNOPSIS
    Installs mathtype-rs on Windows from a GitHub Release.

.DESCRIPTION
    Downloads the release installer and its SHA256SUMS, checks the installer against the
    published hash, then runs the installer. Files fetched by PowerShell carry no mark of the
    web, so SmartScreen does not prompt the way it does after a browser download.

    Without parameters the script installs the latest release for the current user. Run it
    from a PowerShell prompt:

        irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex

    Invoke-Expression takes no arguments, so parameters go through the scriptblock form:

        & ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine

    The project site publishes this file under a .txt name. GitHub Pages returns unknown
    extensions as application/octet-stream, which Invoke-RestMethod hands back as a byte array.

.PARAMETER Version
    Release to install, with or without the leading v. Defaults to the latest release.

.PARAMETER Scope
    Lite (the default) installs for the current user without administrator rights and leaves
    OLE unregistered, so embedded equations in Word documents stay unavailable. Machine is the
    full install for all users and asks for administrator permission.

.PARAMETER Architecture
    x64 or arm64. Defaults to the ARM64 installer on Windows 11 ARM64 when the release has one,
    and to x64 otherwise. The ARM64 package needs Windows 11 ARM64 with x64 emulation.

.PARAMETER Sha256
    Expected SHA256 of the installer. Defaults to the value published in SHA256SUMS.

.PARAMETER Quiet
    Passes /VERYSILENT to the installer and prints only the result line.

.EXAMPLE
    PS> & ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
#>
param(
    [string] $Version,

    [ValidateSet('Lite', 'Machine')]
    [string] $Scope = 'Lite',

    [string] $Architecture,

    [string] $Sha256,

    [switch] $Quiet
)

# The inner scriptblock keeps the body's assignments and functions out of the caller's session
# when the text arrives through Invoke-Expression. The parameter variables are the exception.
# Invoke-Expression binds them in the caller's scope and overwrites variables of the same name.
# Nothing below calls exit on that path, because exit would close the caller's PowerShell. Run
# as a file, the script reports the failure on one line and sets the exit code.
#
# Under Invoke-Expression the parameter block runs in the caller's scope, where a validation
# attribute cannot be attached to a parameter that stayed empty. Parameters without a default
# are therefore checked in the body instead.
try {
    & {
        param($Version, $Scope, $Architecture, $Sha256, $Quiet)

        $ErrorActionPreference = 'Stop'
        $ProgressPreference = 'SilentlyContinue'
        if ($Architecture -and $Architecture -notin @('x64', 'arm64')) {
            throw "Not an architecture: $Architecture. Use x64 or arm64."
        }
        $repository = 'ouyangjiahong26/mathtype-rs'
        $latest = [Uri]"https://github.com/$repository/releases/latest"
        $windows11Build = 22000

        # Windows PowerShell 5.1 does not always negotiate TLS 1.2 on its own, and GitHub
        # requires it.
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

        function Write-Step([string] $Message) {
            if (-not $Quiet) { Write-Host $Message }
        }

        function Get-LatestTag {
            # The redirect target carries the tag, so no API call is needed and the anonymous
            # rate limit does not apply.
            $request = [Net.HttpWebRequest]::Create($latest)
            $request.AllowAutoRedirect = $false
            $request.Method = 'HEAD'
            $request.UserAgent = 'mathtype-rs-install'
            $response = $request.GetResponse()
            try {
                $status = [int]$response.StatusCode
                if ($status -ne 301 -and $status -ne 302) {
                    throw "Expected $latest to redirect to the latest release, got HTTP $status."
                }
                $location = [Uri]::new([string]$response.Headers['Location'])
            } finally {
                $response.Close()
            }
            $segments = $location.Segments
            $tag = $segments[-1].TrimEnd('/')
            if ($segments[-2] -ne 'tag/' -or $tag -notmatch '^v\d+\.\d+\.\d+') {
                throw "Could not read the release tag from $location."
            }
            return $tag
        }

        function Get-OsArchitecture {
            # PROCESSOR_ARCHITECTURE follows the emulation view of the calling process, so the
            # architecture is read from the hardware instead.
            $systemType = (Get-CimInstance -ClassName Win32_ComputerSystem -ErrorAction SilentlyContinue).SystemType
            if ($systemType -match 'ARM64') { return 'arm64' }
            if ($systemType -match 'x64') { return 'x64' }
            if ($env:PROCESSOR_ARCHITEW6432 -eq 'ARM64' -or $env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { return 'arm64' }
            return 'x64'
        }

        function Test-IsElevated {
            return ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
        }

        function Save-ReleaseFile([string] $RelativePath, [string] $Destination) {
            # Relative to releases/latest, "download/<tag>/<file>" is the asset of that release.
            $url = [Uri]::new($latest, $RelativePath)
            Invoke-WebRequest -Uri $url.AbsoluteUri -OutFile $Destination -UseBasicParsing
        }

        if ($Version) {
            $tag = 'v' + $Version.TrimStart('v')
            if ($tag -notmatch '^v\d+\.\d+\.\d+([-+][0-9A-Za-z.\-+]*)?$') {
                throw "Not a release version: $Version"
            }
        } else {
            $tag = Get-LatestTag
        }
        $version = $tag.TrimStart('v')

        $tempRoot = [IO.Path]::GetTempPath()
        $work = Join-Path $tempRoot ('mathtype-rs-setup-' + [guid]::NewGuid().ToString('N'))
        # The installer log stays behind after a failed setup, so it lives outside $work.
        $log = Join-Path $tempRoot 'mathtype-rs-setup.log'

        try {
            New-Item -ItemType Directory -Path $work | Out-Null

            $sumsPath = Join-Path $work 'SHA256SUMS'
            Write-Step "Downloading SHA256SUMS for $tag."
            Save-ReleaseFile "download/$tag/SHA256SUMS" $sumsPath

            $hashes = @{}
            foreach ($line in (Get-Content -LiteralPath $sumsPath)) {
                if ($line -match '^\s*([0-9A-Fa-f]{64})\s+\*?(\S+)\s*$') {
                    $hashes[$Matches[2]] = $Matches[1].ToUpperInvariant()
                }
            }

            $arch = $Architecture
            if (-not $arch) {
                $arch = 'x64'
                # The ARM64 package needs Windows 11 ARM64 with x64 emulation, and a release
                # without one lists no ARM64 installer in SHA256SUMS.
                $onWindows11 = [Environment]::OSVersion.Version.Build -ge $windows11Build
                $hasArm64 = $hashes.ContainsKey("mathtype-rs-$version-windows-arm64-setup.exe")
                if ((Get-OsArchitecture) -eq 'arm64' -and $onWindows11 -and $hasArm64) {
                    $arch = 'arm64'
                }
            }

            $fileName = "mathtype-rs-$version-windows-$arch-setup.exe"
            $expected = if ($Sha256) { $Sha256.Trim().ToUpperInvariant() } else { $hashes[$fileName] }
            if (-not $expected) {
                throw "SHA256SUMS has no entry for $fileName. Pass -Sha256 or another -Architecture."
            }

            $setup = Join-Path $work $fileName
            Write-Step "Downloading $fileName."
            Save-ReleaseFile "download/$tag/$fileName" $setup

            $actual = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash
            if ($actual -ne $expected) {
                throw "SHA256 mismatch for ${fileName}: expected $expected, got $actual. Nothing was run."
            }
            Write-Step 'SHA256 verified, matches SHA256SUMS.'

            # SmartScreen keys on the mark of the web. Drop the zone identifier in case the
            # download path added one.
            Unblock-File -LiteralPath $setup

            $forAllUsers = $Scope -eq 'Machine'
            if ($forAllUsers -and -not (Test-IsElevated)) {
                Write-Step 'Windows will ask for administrator permission to install for all users.'
            }

            $installerMode = if ($Quiet) { '/VERYSILENT' } else { '/SILENT' }
            $scopeSwitch = if ($forAllUsers) { '/ALLUSERS' } else { '/CURRENTUSER' }
            $arguments = @($installerMode, '/SUPPRESSMSGBOXES', '/NORESTART', $scopeSwitch, "/LOG=`"$log`"")

            $target = if ($forAllUsers) { 'all users' } else { 'the current user' }
            Write-Step "Installing mathtype-rs $version for $target ($arch)."
            $process = Start-Process -FilePath $setup -ArgumentList $arguments -PassThru -Wait
            if ($process.ExitCode -ne 0) {
                throw "Setup exited with code $($process.ExitCode). The installer log is at $log."
            }
        } finally {
            if (Test-Path -LiteralPath $work) {
                Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
            }
        }

        Write-Host "mathtype-rs $version installed for $target ($arch). Start it from the Start menu."
    } $Version $Scope $Architecture $Sha256 $Quiet
} catch {
    $message = "Install failed: $($_.Exception.Message)"
    if ($MyInvocation.MyCommand.Path) {
        [Console]::Error.WriteLine($message)
        exit 1
    }
    Write-Error $message
}
