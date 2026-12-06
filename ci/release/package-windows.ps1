<#
.SYNOPSIS
    构建 Windows x64 或 ARM64 发布产物：免安装 zip 与 Inno Setup 安装包。

.DESCRIPTION
    产物都有两个，架构由 -Architecture 选择：
      release-out\mathtype-rs-<版本>-windows-x64.zip
      release-out\mathtype-rs-<版本>-windows-x64-setup.exe
      release-out\mathtype-rs-<版本>-windows-arm64.zip
      release-out\mathtype-rs-<版本>-windows-arm64-setup.exe

    两个产物包含同一套组件：
      mathtype-rs.exe                 编辑器与命令行
      mathtype-rs-word-addin.dll      Word COM 加载项
      mathtype-rs-ole-server.exe      OLE 对象服务器
      apps\wps-addin                  WPS 加载项
      apps\word-addin                 加载项注册脚本
      apps\ole-server                 对象服务器注册脚本
      apps\libreoffice-addin\mathtype-rs-libreoffice-addin.oxt
      install.ps1                     宿主检测与注册入口
      许可文件

    ARM64 包只把编辑器与转换桥编译为原生 ARM64。Word 加载项与 OLE 对象服务器
    保持 x64：ARM64 Windows 上的 Office 与 WPS 是 ARM64EC 进程，进程内 COM
    组件只能是 x64 或 ARM64EC，纯 ARM64 DLL 无法加载。x64 的 OLE 对象服务器
    通过进程外 COM 被 ARM64EC 宿主调用。脚本断言每个 PE 文件的机器类型。

    构建完成后对安装包跑一次静默安装与卸载冒烟测试。Windows 运行器上没有
    Word 与 WPS，测试用注册表键与目录模拟两个宿主存在，LibreOffice 不存在，
    安装日志必须如实写出检测结果。桌面与开始菜单快捷方式建在运行器的真实目录上，
    测试前后按原样保存与恢复。

    配置签名证书时，对 stage 下的 mathtype-rs.exe、mathtype-rs-word-addin.dll、
    mathtype-rs-ole-server.exe 与 ISCC 生成的安装包做 Authenticode 签名，并在签名后
    立即用 signtool verify 校验。没有证书时跳过签名并继续。仓库变量
    SIGN_WINDOWS=required 时，缺证书让标签构建在创建 release-out 前失败。signtool
    输出与 Get-AuthenticodeSignature 摘要写到 RUNNER_TEMP\mathtype-rs-signatures\。

    每个原生命令后显式检查 $LASTEXITCODE。不设 $ErrorActionPreference='Stop'：
    runner 重定向 stderr 时，原生命令的告警会被包装成 ErrorRecord，Stop 会让
    第一条告警终止脚本。
#>
[CmdletBinding()]
param(
    [ValidateSet('x64', 'arm64')]
    [string] $Architecture = 'x64'
)

$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $root
. (Join-Path (Split-Path -Parent $PSScriptRoot) 'windows-arch.ps1')

$version = $null
$inSection = $false
foreach ($line in Get-Content -LiteralPath 'Cargo.toml') {
    if ($line -match '^\[') {
        $inSection = $line -match '^\[workspace\.package\]'
        continue
    }
    if ($inSection -and $line -match '^\s*version\s*=\s*"([^"]+)"') {
        $version = $Matches[1]
        break
    }
}
if (-not $version) {
    Write-Error 'Cargo.toml 缺少 [workspace.package] version'
    exit 1
}

$isArm64 = $Architecture -eq 'arm64'
$platformArch = $Architecture
$script:platformArch = $platformArch
$script:version = $version
# ARM64 编辑器不能在 x64 Windows 上运行，--version 与安装冒烟都要原生执行。
# 架构探测见 ci/windows-arch.ps1，不能依赖 PROCESSOR_ARCHITECTURE。
$hostArch = Get-WindowsArchitecture
if ($isArm64 -and $hostArch -ne 'arm64') {
    Write-Error 'ARM64 包必须在 ARM64 Windows 上构建并运行安装冒烟'
    exit 1
}
# 编辑器跟随包架构。Word 加载项与 OLE 对象服务器固定在 x64。ARM64 运行器上
# 两者用 x86_64-pc-windows-msvc 交叉编译，x64 运行器上就是宿主目标。
$editorArgs = if ($isArm64) { @('--target', 'aarch64-pc-windows-msvc') } else { @() }
$x64Args = if ($isArm64) { @('--target', 'x86_64-pc-windows-msvc') } else { @() }
$editorOutDir = if ($isArm64) { 'target\aarch64-pc-windows-msvc\release' } else { 'target\release' }
$x64OutDir = if ($isArm64) { 'target\x86_64-pc-windows-msvc\release' } else { 'target\release' }

# --- Authenticode signing ------------------------------------------------------
# Sign when the PFX and its password are present. When MATHTYPE_RS_REQUIRE_SIGNING is
# set, missing secrets fail before release-out is created. Other builds skip signing,
# keep packaging, and record the reason in the signature report.
$runnerTemp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
$signatureDir = Join-Path $runnerTemp 'mathtype-rs-signatures'
if (Test-Path -LiteralPath $signatureDir) {
    Remove-Item -Recurse -Force $signatureDir
}
New-Item -ItemType Directory -Force -Path $signatureDir | Out-Null

$script:signingStatus = 'skipped'
$script:signingReason = '尚未开始打包'
$script:signtool = $null

$requireSigning = $env:MATHTYPE_RS_REQUIRE_SIGNING -match '^(1|true|yes)$'
$pfxB64 = $env:MATHTYPE_RS_SIGN_PFX_B64
if ($pfxB64) { $pfxB64 = $pfxB64 -replace '\s', '' }
$pfxPassword = $env:MATHTYPE_RS_SIGN_PFX_PASSWORD
$hasSigningSecrets = -not [string]::IsNullOrWhiteSpace($pfxB64) -and -not [string]::IsNullOrEmpty($pfxPassword)
$timestampUrl = if ($env:MATHTYPE_RS_SIGN_TIMESTAMP_URL) { $env:MATHTYPE_RS_SIGN_TIMESTAMP_URL } else { 'http://timestamp.digicert.com' }

function Add-SignatureLog([string] $Name, [string[]] $Lines) {
    if ($null -eq $Lines -or $Lines.Count -eq 0) { return }
    Add-Content -LiteralPath (Join-Path $signatureDir $Name) -Value $Lines -Encoding UTF8
}

function Get-AuthenticodeSummary([string] $Label, [string[]] $Files) {
    $lines = New-Object System.Collections.Generic.List[string]
    foreach ($file in $Files) {
        $signature = Get-AuthenticodeSignature -LiteralPath $file
        $signer = '无'
        $timeStamper = '无'
        if ($signature.SignerCertificate) { $signer = $signature.SignerCertificate.Subject }
        if ($signature.TimeStamperCertificate) { $timeStamper = $signature.TimeStamperCertificate.Subject }
        $lines.Add("[$Label] $file")
        $lines.Add("  Status: $($signature.Status)")
        $lines.Add("  StatusMessage: $($signature.StatusMessage)")
        $lines.Add("  Signer: $signer")
        $lines.Add("  TimeStamper: $timeStamper")
    }
    return $lines
}

function Write-SigningSummary {
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("状态：$script:signingStatus")
    $lines.Add("原因：$script:signingReason")
    $lines.Add("时间戳服务：$timestampUrl")
    $lines.Add('签名目标：mathtype-rs.exe、mathtype-rs-word-addin.dll、mathtype-rs-ole-server.exe、安装包')
    if ($script:signingStatus -eq 'signed') {
        $lines.Add('校验：signtool sign 与 signtool verify /pa /all /v 的完整输出见本目录日志')
    } elseif ($script:signingStatus -eq 'skipped') {
        $lines.Add('说明：本次构建未签名，SmartScreen 会提示未知发布者。发布说明按未签名写法给出绕过步骤。')
    }
    Set-Content -LiteralPath (Join-Path $signatureDir 'summary.txt') -Value $lines -Encoding UTF8
}

function Set-SignedOutput {
    if (-not $env:GITHUB_OUTPUT) { return }
    if ($script:signingStatus -eq 'signed') {
        Add-Content -LiteralPath $env:GITHUB_OUTPUT -Value 'signed=true' -Encoding ASCII
    } else {
        Add-Content -LiteralPath $env:GITHUB_OUTPUT -Value 'signed=false' -Encoding ASCII
    }
}

function Resolve-SignTool {
    $command = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($command) { return $command.Source }

    $roots = New-Object System.Collections.Generic.List[string]
    if (${env:ProgramFiles(x86)}) {
        $roots.Add((Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'))
    }
    if ($env:ProgramFiles) {
        $roots.Add((Join-Path $env:ProgramFiles 'Windows Kits\10\bin'))
    }
    $candidates = New-Object System.Collections.Generic.List[object]
    foreach ($root in $roots) {
        if (-not (Test-Path -LiteralPath $root)) { continue }
        foreach ($versionDir in @(Get-ChildItem -LiteralPath $root -Directory)) {
            # ARM64 运行器上 Windows SDK 通常只装 x64 的 signtool，靠系统模拟运行。
            foreach ($toolArch in @('x64', 'arm64')) {
                $candidate = Join-Path $versionDir.FullName "$toolArch\signtool.exe"
                if (-not (Test-Path -LiteralPath $candidate)) { continue }
                $version = [version]'0.0.0.0'
                try { $version = [version]$versionDir.Name } catch { }
                $candidates.Add([pscustomobject]@{ Path = $candidate; Version = $version; Name = $versionDir.Name })
            }
        }
    }
    if ($candidates.Count -eq 0) { return $null }
    return ($candidates | Sort-Object -Property Version, Name -Descending | Select-Object -First 1).Path
}

function Invoke-SignBatch([string] $Label, [string[]] $Files) {
    $signLog = New-Object System.Collections.Generic.List[string]
    $verifyLog = New-Object System.Collections.Generic.List[string]
    $failed = New-Object System.Collections.Generic.List[string]
    $verifyFailed = New-Object System.Collections.Generic.List[string]
    $errorMessage = $null
    $pfx = Join-Path $runnerTemp ('mathtype-rs-sign-' + [guid]::NewGuid().ToString('N') + '.pfx')
    $thumbprint = $null
    try {
        $bytes = [Convert]::FromBase64String($pfxB64)
        [IO.File]::WriteAllBytes($pfx, $bytes)
        $secure = ConvertTo-SecureString -String $pfxPassword -AsPlainText -Force
        $certificate = @(Import-PfxCertificate -FilePath $pfx -CertStoreLocation 'Cert:\CurrentUser\My' -Password $secure -ErrorAction Stop) |
            Where-Object { $_.HasPrivateKey } | Select-Object -First 1
        if (-not $certificate) { throw 'PFX 中没有带私钥的证书' }
        $thumbprint = $certificate.Thumbprint
        $signLog.Add("[$Label] 证书：$($certificate.Subject)")
        $signLog.Add("[$Label] 时间戳：$timestampUrl")
        foreach ($file in $Files) {
            $output = & $script:signtool sign /sha1 $thumbprint /fd SHA256 /tr $timestampUrl /td SHA256 $file 2>&1
            $code = $LASTEXITCODE
            $signLog.Add('')
            $signLog.Add("[$Label] signtool sign $file（退出码 $code）")
            $text = ($output | Out-String).TrimEnd()
            if ($text) { $signLog.Add($text) }
            if ($code -ne 0) { $failed.Add($file) }
        }
        # Verify while the imported certificate is still present so chain building can
        # use it. The finally block removes the certificate after verification.
        foreach ($file in $Files) {
            $output = & $script:signtool verify /pa /all /v $file 2>&1
            $code = $LASTEXITCODE
            $verifyLog.Add('')
            $verifyLog.Add("[$Label] signtool verify /pa /all /v $file（退出码 $code）")
            $text = ($output | Out-String).TrimEnd()
            if ($text) { $verifyLog.Add($text) }
            if ($code -ne 0) { $verifyFailed.Add($file) }
        }
    }
    catch {
        $errorMessage = $_.Exception.Message
        $signLog.Add("[$Label] 签名失败：$errorMessage")
        $failed.Add($Label)
    }
    finally {
        # Always remove the temporary PFX and the imported certificate.
        if ($thumbprint) {
            Remove-Item -LiteralPath "Cert:\CurrentUser\My\$thumbprint" -Force -ErrorAction SilentlyContinue
        }
        Remove-Item -LiteralPath $pfx -Force -ErrorAction SilentlyContinue
    }
    return [pscustomobject]@{
        SignLog = $signLog
        VerifyLog = $verifyLog
        Failed = $failed
        VerifyFailed = $verifyFailed
        Error = $errorMessage
    }
}

function Invoke-VerifyBatch([string] $Label, [string[]] $Files) {
    $log = New-Object System.Collections.Generic.List[string]
    $failed = New-Object System.Collections.Generic.List[string]
    foreach ($file in $Files) {
        $output = & $script:signtool verify /pa /all /v $file 2>&1
        $code = $LASTEXITCODE
        $log.Add('')
        $log.Add("[$Label] signtool verify /pa /all /v $file（退出码 $code）")
        $text = ($output | Out-String).TrimEnd()
        if ($text) { $log.Add($text) }
        if ($code -ne 0) { $failed.Add($file) }
    }
    return [pscustomobject]@{ Log = $log; Failed = $failed }
}

function Assert-SignedCopies([string] $Label, [string[]] $Files) {
    $result = Invoke-VerifyBatch $Label $Files
    Add-SignatureLog 'signtool-verify.log' $result.Log
    Add-SignatureLog 'authenticode.txt' (Get-AuthenticodeSummary $Label $Files)
    if ($result.Failed.Count -gt 0) {
        throw "$Label 副本的签名校验失败：$($result.Failed -join '、')"
    }
}

Write-SigningSummary

if ($requireSigning -and -not $hasSigningSecrets) {
    $script:signingStatus = 'failed'
    $script:signingReason = '本次构建要求 Authenticode 签名，但没有配置 MATHTYPE_RS_SIGN_PFX_B64 与 MATHTYPE_RS_SIGN_PFX_PASSWORD'
    Write-SigningSummary
    Write-Error $script:signingReason
    exit 1
}

function Invoke-SetupProcess([string] $FilePath, [string[]] $Arguments, [string] $LogPath, [int] $TimeoutSeconds) {
    $process = Start-Process -FilePath $FilePath -PassThru -ArgumentList $Arguments
    if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
        try { $process.Kill() } catch { }
        throw "进程 $FilePath 在 $TimeoutSeconds 秒内没有结束，日志见 $LogPath"
    }
    if ($process.ExitCode -ne 0) {
        throw "进程 $FilePath 退出码 $($process.ExitCode)，日志见 $LogPath"
    }
}

function Assert-Shortcut([string] $Path, [string] $Label, [string] $Pattern, [string] $Marker) {
    if (-not (Test-Path -LiteralPath $Path)) { throw "$Label 不存在：$Path" }
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($Path)
    if ($shortcut.TargetPath -notmatch $Pattern) {
        throw "$Label 没有指向安装目录：$($shortcut.TargetPath)"
    }
    if ($shortcut.WorkingDirectory -notmatch ([regex]::Escape("$Marker\app") + '$')) {
        throw "$Label 的工作目录不是安装目录：$($shortcut.WorkingDirectory)"
    }
}

function Assert-InstallConfig([string] $Path, [string] $InstallDir, [string] $Label) {
    if (-not (Test-Path -LiteralPath $Path)) { throw "$Label 缺少安装路径配置：$Path" }
    $config = Get-Content -Raw -LiteralPath $Path | ConvertFrom-Json
    # 安装目录来自 8.3 短名时，安装进程写的是展开后的长路径。GUID 目录名唯一且没有
    # 短名形式，按它比较后缀，避开 RUNNER~1 与 runneradmin 的差异。
    $marker = Split-Path -Leaf (Split-Path -Parent $InstallDir)
    $pattern = [regex]::Escape("$marker\$(Split-Path -Leaf $InstallDir)\mathtype-rs.exe") + '$'
    if ($config.editor -notmatch $pattern) {
        throw "$Label 安装路径配置为 '$($config.editor)'，预期指向 $InstallDir 下的 mathtype-rs.exe"
    }
}

function Fail([string] $Message) {
    Write-Error $Message
    if ($script:stage -and (Test-Path -LiteralPath $script:stage)) {
        Remove-Item -Recurse -Force $script:stage -ErrorAction SilentlyContinue
    }
    if ($script:archive -and (Test-Path -LiteralPath $script:archive)) {
        Remove-Item -Force $script:archive -ErrorAction SilentlyContinue
    }
    if ($script:out -and $script:version) {
        $partialSetup = Join-Path $script:out "mathtype-rs-$($script:version)-windows-$($script:platformArch)-setup.exe"
        if (Test-Path -LiteralPath $partialSetup) {
            Remove-Item -Force $partialSetup -ErrorAction SilentlyContinue
        }
    }
    exit 1
}

$out = Join-Path $root 'release-out'
$stage = Join-Path $out 'windows-stage'
$script:out = $out
$script:stage = $stage
if (Test-Path $out) {
    Remove-Item -Recurse -Force $out
}
New-Item -ItemType Directory -Force -Path $stage | Out-Null

# 静态链接 MSVC 运行库，压缩包不依赖目标机另装 VC++ 运行库。
$env:RUSTFLAGS = '-C target-feature=+crt-static'

# 放入五个 Euclid 字母面时把字体编进三个会渲染公式的可执行文件。
# 若放入了任意字体文件，逐个核验五个文件齐全且非空，防止部分缺失时静默漏编或编译失败。
$fontDir = 'crates/mt-render/assets/fonts/mathtype'
$euclidFonts = @('eumat1.ttf', 'eumat1b.ttf', 'eumat2.ttf', 'eufrak.ttf', 'eufrakb.ttf')
$presentFonts = @($euclidFonts | Where-Object { Test-Path -LiteralPath (Join-Path $fontDir $_) })
$embedFonts = $presentFonts.Count -gt 0
if ($embedFonts) {
    foreach ($fontFile in $euclidFonts) {
        $fontPath = Join-Path $fontDir $fontFile
        if (-not (Test-Path -LiteralPath $fontPath) -or (Get-Item -LiteralPath $fontPath).Length -le 0) {
            Fail "$fontPath 缺失或为空文件"
        }
    }
    Write-Host '内嵌 Euclid 字母面'
} else {
    Write-Host "未放入 $fontDir/，按无内嵌字体构建"
}

$editorFeatures = @()
$addinFeatures = @()
if ($embedFonts) {
    $editorFeatures = @('--features', 'euclid-fonts')
    $addinFeatures = @('--features', 'mt-render/euclid-fonts')
}

cargo build --release --locked -p mathtype-rs --bin mathtype-rs @editorArgs @editorFeatures
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

cargo build --release --locked -p mathtype-word-addin @x64Args @addinFeatures
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

cargo build --release --locked -p mathtype-ole-server --bin mathtype-ole-server @x64Args @addinFeatures
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$exe = Join-Path $root "$editorOutDir\mathtype-rs.exe"
$wordLibrary = Join-Path $root "$x64OutDir\mathtype_word_addin.dll"
$oleServer = Join-Path $root "$x64OutDir\mathtype-ole-server.exe"
foreach ($built in @($exe, $wordLibrary, $oleServer)) {
    if (-not (Test-Path $built)) { Fail "未找到构建产物 $built" }
}

# PE 头偏移 0x3C 指向 PE 签名，签名的四个字节之后是机器类型。
function Get-PeMachine([string] $Path) {
    $bytes = [IO.File]::ReadAllBytes($Path)
    if ($bytes.Length -lt 0x40) { throw "PE 文件过短：$Path" }
    $peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
    if ($peOffset -lt 0 -or ($peOffset + 6) -gt $bytes.Length) { throw "PE 头偏移越界：$Path" }
    if ([BitConverter]::ToUInt32($bytes, $peOffset) -ne 0x00004550) {
        throw "缺少 PE 签名：$Path"
    }
    return [BitConverter]::ToUInt16($bytes, $peOffset + 4)
}

function Format-PeMachine([int] $Machine) {
    switch ($Machine) {
        0x8664 { return 'x64' }
        0xAA64 { return 'ARM64' }
        default { return ('0x{0:X4}' -f $Machine) }
    }
}

function Assert-PeMachine([string] $Path, [int] $Expected, [string] $Label) {
    $machine = Get-PeMachine $Path
    if ($machine -ne $Expected) {
        throw "$Label 的 PE 机器类型为 $(Format-PeMachine $machine)，预期 $(Format-PeMachine $Expected)：$Path"
    }
}

$editorMachine = if ($isArm64) { 0xAA64 } else { 0x8664 }
$editorLabel = if ($isArm64) { 'ARM64' } else { 'x64' }
Assert-PeMachine $exe $editorMachine "编辑器（$editorLabel）"
# ARM64 包里的 Word 加载项与 OLE 对象服务器仍是 x64：Office 与 WPS 在 ARM64
# Windows 上以 ARM64EC 进程加载进程内组件，纯 ARM64 DLL 无法加载。
Assert-PeMachine $wordLibrary 0x8664 'Word 加载项（x64）'
Assert-PeMachine $oleServer 0x8664 'OLE 对象服务器（x64）'

$expected = "mathtype-rs $version"
$actual = (& $exe --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if ($actual -ne $expected) {
    Fail "可执行文件 --version 输出为“$actual”，预期“$expected”"
}

if ($embedFonts) {
    $report = (& $exe --font-report | Out-String) -split "\r?\n"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $expectedFaces = @('Euclid Math One', 'Euclid Math One Bold', 'Euclid Math Two', 'Euclid Fraktur', 'Euclid Fraktur Bold')
    $unverified = @()
    foreach ($face in $expectedFaces) {
        $inside = $false
        $found = $false
        $embedded = $false
        $genuine = $false
        foreach ($line in $report) {
            if ($line -match '^\S') {
                $inside = $line.Trim() -eq $face
                if ($inside) { $found = $true }
                continue
            }
            if (-not $inside) { continue }
            $trimmed = $line.Trim()
            if ($trimmed -eq 'source: embedded in the executable') { $embedded = $true }
            if ($trimmed -eq 'status: the face MathType draws this slot with') { $genuine = $true }
        }
        if (-not ($found -and $embedded -and $genuine)) { $unverified += $face }
    }
    if ($unverified.Count -gt 0) {
        Fail "发布构建内嵌的字母面缺少或不是 MathType 的字面：$($unverified -join '、')"
    }
}

$appsStage = Join-Path $stage 'apps'
$oxtStage = Join-Path $appsStage 'libreoffice-addin'
New-Item -ItemType Directory -Force -Path $oxtStage | Out-Null
$oxt = Join-Path $oxtStage 'mathtype-rs-libreoffice-addin.oxt'
python apps\libreoffice-addin\build_oxt.py -o $oxt
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if (-not (Test-Path $oxt)) { Fail "未生成 LibreOffice 扩展 $oxt" }

Copy-Item $exe (Join-Path $stage 'mathtype-rs.exe')
Copy-Item $wordLibrary (Join-Path $stage 'mathtype-rs-word-addin.dll')
Copy-Item $oleServer (Join-Path $stage 'mathtype-rs-ole-server.exe')
Copy-Item 'LICENSE-MIT', 'LICENSE-APACHE' $stage
Copy-Item 'crates\mt-render\assets\fonts\LM-MATH-LICENSE.txt' $stage
Copy-Item 'crates\mt-render\assets\fonts\LPPL-1.3c.txt' $stage
Copy-Item 'assets\fonts\mathtype\NOTICE' $stage
Copy-Item 'installer\windows\install.ps1' $stage

# 加载项随包发布。VERSION 取同一个工作区版本，install.ps1 在没有仓库 Cargo.toml 时读它。
Copy-Item 'apps\wps-addin' $appsStage -Recurse
[IO.File]::WriteAllText((Join-Path $appsStage 'wps-addin\VERSION'), $version)

foreach ($addin in @('word-addin', 'ole-server')) {
    $destination = Join-Path $appsStage $addin
    New-Item -ItemType Directory -Force -Path $destination | Out-Null
    Copy-Item (Join-Path 'apps' "$addin\install.ps1") $destination
    Copy-Item (Join-Path 'apps' "$addin\uninstall.ps1") $destination
}

# Sign the staged binaries before Compress-Archive so the portable zip carries signed
# copies, then verify the signatures immediately.
$stageBinaries = @(
    (Join-Path $stage 'mathtype-rs.exe')
    (Join-Path $stage 'mathtype-rs-word-addin.dll')
    (Join-Path $stage 'mathtype-rs-ole-server.exe')
)

if ($hasSigningSecrets) {
    $script:signtool = Resolve-SignTool
    if (-not $script:signtool) {
        $script:signingStatus = 'failed'
        $script:signingReason = '要求 Authenticode 签名，但未找到 signtool.exe。请安装 Windows SDK。'
        Write-SigningSummary
        Fail $script:signingReason
    }
    $signResult = Invoke-SignBatch 'stage' $stageBinaries
    Add-SignatureLog 'signtool-sign.log' $signResult.SignLog
    Add-SignatureLog 'signtool-verify.log' $signResult.VerifyLog
    Add-SignatureLog 'authenticode.txt' (Get-AuthenticodeSummary 'stage' $stageBinaries)
    if ($signResult.Failed.Count -gt 0) {
        $script:signingStatus = 'failed'
        $script:signingReason = "stage 文件签名失败：$($signResult.Failed -join '、')"
        if ($signResult.Error) { $script:signingReason = "stage 文件签名失败：$($signResult.Error)" }
        Write-SigningSummary
        Fail $script:signingReason
    }
    if ($signResult.VerifyFailed.Count -gt 0) {
        $script:signingStatus = 'failed'
        $script:signingReason = "stage 文件签名校验失败：$($signResult.VerifyFailed -join '、')"
        Write-SigningSummary
        Fail $script:signingReason
    }
    $script:signingStatus = 'signed'
    $script:signingReason = 'MATHTYPE_RS_SIGN_PFX_B64 导入的证书签名，时间戳已写入'
    Write-SigningSummary
    Write-Host "已签名 $($stageBinaries.Count) 个 stage 文件"
} else {
    $script:signingStatus = 'skipped'
    $script:signingReason = '未配置 MATHTYPE_RS_SIGN_PFX_B64 与 MATHTYPE_RS_SIGN_PFX_PASSWORD'
    Write-SigningSummary
    Write-Host '本次构建不签名，Windows 产物按未签名发布'
}

$name = "mathtype-rs-$version-windows-$platformArch"
$archive = Join-Path $out "$name.zip"
$script:archive = $archive
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive -CompressionLevel Optimal
if (-not (Test-Path $archive)) { Fail "未生成 $archive" }

Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::OpenRead((Resolve-Path $archive).Path)
$entries = @($zip.Entries | ForEach-Object { $_.FullName -replace '\\', '/' } | ForEach-Object { $_.TrimEnd('/') })
$zip.Dispose()
$required = @(
    'LICENSE-APACHE'
    'LICENSE-MIT'
    'LM-MATH-LICENSE.txt'
    'LPPL-1.3c.txt'
    'NOTICE'
    'mathtype-rs.exe'
    'mathtype-rs-word-addin.dll'
    'mathtype-rs-ole-server.exe'
    'install.ps1'
    'apps/wps-addin/install.ps1'
    'apps/wps-addin/uninstall.ps1'
    'apps/wps-addin/verify.ps1'
    'apps/wps-addin/version.ps1'
    'apps/wps-addin/VERSION'
    'apps/wps-addin/main.js'
    'apps/wps-addin/ribbon.zh-CN.xml'
    'apps/wps-addin/ribbon.en-US.xml'
    'apps/wps-addin/images/check_bridge.png'
    'apps/word-addin/install.ps1'
    'apps/word-addin/uninstall.ps1'
    'apps/ole-server/install.ps1'
    'apps/ole-server/uninstall.ps1'
    'apps/libreoffice-addin/mathtype-rs-libreoffice-addin.oxt'
)
$missing = @($required | Where-Object { $entries -notcontains $_ })
$unexpected = @($entries | Where-Object {
        $required -notcontains $_ -and
        $_ -notmatch '^apps(/[^/]+(/.*)?)?$'
    })
if ($missing) {
    Fail "压缩包缺少成员：`n$($missing | Out-String)"
}
if ($unexpected) {
    Fail "压缩包含预期之外的成员：`n$($unexpected | Out-String)"
}

# 安装包：Inno Setup 6。工作流先装好，本地跑时给出明确提示。
$isccCandidates = @()
if (${env:ProgramFiles(x86)}) {
    $isccCandidates += (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe')
}
if ($env:ProgramFiles) {
    $isccCandidates += (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
}
$iscc = $isccCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $iscc) {
    Fail "未找到 Inno Setup 6 的 ISCC.exe。安装 Inno Setup 6 后重跑，或运行 choco install innosetup -y。"
}

$setup = Join-Path $out "mathtype-rs-$version-windows-$platformArch-setup.exe"
& $iscc "/DVersion=$version" "/DArchitecture=$platformArch" "/DStageDir=$stage" "/DOutputDir=$out" 'installer\windows\mathtype-rs.iss'
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if (-not (Test-Path $setup)) { Fail "未生成安装包 $setup" }

# Sign the installer after ISCC builds it from the already signed stage, then verify.
if ($hasSigningSecrets) {
    $setupSignResult = Invoke-SignBatch 'setup' @($setup)
    Add-SignatureLog 'signtool-sign.log' $setupSignResult.SignLog
    Add-SignatureLog 'signtool-verify.log' $setupSignResult.VerifyLog
    Add-SignatureLog 'authenticode.txt' (Get-AuthenticodeSummary 'setup' @($setup))
    if ($setupSignResult.Failed.Count -gt 0) {
        $script:signingStatus = 'failed'
        $script:signingReason = "安装包签名失败：$($setupSignResult.Failed -join '、')"
        if ($setupSignResult.Error) { $script:signingReason = "安装包签名失败：$($setupSignResult.Error)" }
        Write-SigningSummary
        Fail $script:signingReason
    }
    if ($setupSignResult.VerifyFailed.Count -gt 0) {
        $script:signingStatus = 'failed'
        $script:signingReason = "安装包签名校验失败：$($setupSignResult.VerifyFailed -join '、')"
        Write-SigningSummary
        Fail $script:signingReason
    }
    $script:signingReason = '四个产物已签名并通过 signtool verify /pa /all /v'
    Write-SigningSummary
    Write-Host "已签名安装包 $setup"
}

# The installer is the last signed file; publish the job output only after it succeeds.
Set-SignedOutput

# --- 静默安装与卸载冒烟测试 -------------------------------------------------
$tmp = Join-Path $env:TEMP ('mathtype-rs-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$savedAppData = $env:APPDATA
$savedHosts = $env:MATHTYPE_RS_TEST_SKIP_HOSTS
$officeRoot = 'HKCU:\Software\Microsoft\Office'
$officeExisted = Test-Path -LiteralPath $officeRoot
$wordMarker = Join-Path $officeRoot '16.0\Word'
$wordMarkerExisted = Test-Path -LiteralPath $wordMarker
$installDir = Join-Path $tmp 'app'
$setupLog = Join-Path $tmp 'setup-install.log'
# 桌面快捷方式建在真实桌面上，{autodesktop} 不随 /DIR 与临时 APPDATA 改变，也可能
# 与开发机上已有的同名快捷方式撞名。先原样记下，测试结束再恢复。
$desktopShortcut = Join-Path ([Environment]::GetFolderPath('Desktop')) 'mathtype-rs.lnk'
$desktopShortcutBytes = if (Test-Path -LiteralPath $desktopShortcut) { [IO.File]::ReadAllBytes($desktopShortcut) } else { $null }
# 开始菜单快捷方式同样落在真实目录里，{autoprograms} 不受 /DIR 与临时 APPDATA 影响。
# 与桌面项一样先记下，测试结束再恢复。
$startMenuShortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'mathtype-rs.lnk'
$startMenuShortcutBytes = if (Test-Path -LiteralPath $startMenuShortcut) { [IO.File]::ReadAllBytes($startMenuShortcut) } else { $null }
# Inno Setup 按用户安装时在 HKCU 写卸载条目，AppId 来自 installer/windows/mathtype-rs.iss。
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7E2C4B19-8A63-4D52-9C41-3F86B0D5E7A2}_is1'
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$failed = $false

try {
    # 用临时 APPDATA 让 WPS 加载项装到测试目录，不碰 runner 的用户配置。
    $env:APPDATA = Join-Path $tmp 'appdata'
    New-Item -ItemType Directory -Force -Path (Join-Path $env:APPDATA 'kingsoft\wps') | Out-Null
    # 模拟一台装了 Word 的机器。Word 不在 runner 上，只验证注册步骤被走到。
    New-Item -Path $wordMarker -Force | Out-Null

    # 装到临时目录，避免本地开发机上覆盖同名安装。固定宿主为 Word 与 WPS，
    # 运行器上可能预装的 LibreOffice 不参与，结果可重复。
    $env:MATHTYPE_RS_TEST_SKIP_HOSTS = 'libreoffice'
    Invoke-SetupProcess $setup @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
        "/DIR=`"$installDir`"", "/LOG=`"$setupLog`""
    ) $setupLog 300

    foreach ($relative in @(
            'mathtype-rs.exe',
            'mathtype-rs-word-addin.dll',
            'mathtype-rs-ole-server.exe',
            'install.ps1',
            'apps\wps-addin\install.ps1',
            'apps\libreoffice-addin\mathtype-rs-libreoffice-addin.oxt'
        )) {
        $path = Join-Path $installDir $relative
        if (-not (Test-Path -LiteralPath $path)) { throw "安装目录缺少 $relative" }
    }

    # 安装包按架构选择文件，落地后的 PE 机器类型也要与 stage 一致。
    foreach ($check in @(
            @{ Name = 'mathtype-rs.exe'; Machine = $editorMachine },
            @{ Name = 'mathtype-rs-word-addin.dll'; Machine = 0x8664 },
            @{ Name = 'mathtype-rs-ole-server.exe'; Machine = 0x8664 }
        )) {
        $installedPath = Join-Path $installDir $check.Name
        $installedMachine = Get-PeMachine $installedPath
        if ($installedMachine -ne $check.Machine) {
            throw "$($check.Name) 安装后的 PE 机器类型为 $(Format-PeMachine $installedMachine)，预期 $(Format-PeMachine $check.Machine)"
        }
    }

    # Verify the installed copies again, so an installer that strips or rewrites the
    # signature while packing the stage contents fails the smoke test.
    if ($script:signingStatus -eq 'signed') {
        Assert-SignedCopies '安装后副本' @(
            (Join-Path $installDir 'mathtype-rs.exe')
            (Join-Path $installDir 'mathtype-rs-word-addin.dll')
            (Join-Path $installDir 'mathtype-rs-ole-server.exe')
        )
    }

    # 功能区图标由加载项的 install.ps1 从共用 PNG 存成 32 位 BMP。Word 只按 alpha 通道
    # 混合，不认透明色键，透明像素一旦被写成品红实心，整个图标就是一块色块。
    $iconDir = Join-Path $installDir 'images'
    $icons = @(Get-ChildItem -LiteralPath $iconDir -Filter '*.bmp' -File)
    if ($icons.Count -ne 19) { throw "安装目录的图标数量为 $($icons.Count)，预期 19" }
    foreach ($icon in $icons) {
        $bytes = [IO.File]::ReadAllBytes($icon.FullName)
        $bpp = [BitConverter]::ToInt16($bytes, 28)
        $compression = [BitConverter]::ToInt32($bytes, 30)
        if ($bpp -ne 32 -or $compression -ne 0) {
            throw "$($icon.Name) 的位深为 $bpp、压缩为 $compression，预期 32 位未压缩"
        }
        $pixels = [BitConverter]::ToInt32($bytes, 10)
        $transparent = 0
        for ($offset = $pixels; $offset + 3 -lt $bytes.Length; $offset += 4) {
            $alpha = $bytes[$offset + 3]
            if ($alpha -eq 0) { $transparent++ }
            elseif ($alpha -eq 255 -and $bytes[$offset] -eq 255 -and $bytes[$offset + 1] -eq 0 -and $bytes[$offset + 2] -eq 255) {
                throw "$($icon.Name) 在偏移 $offset 处有不透明的品红像素"
            }
        }
        if ($transparent -eq 0) { throw "$($icon.Name) 没有透明像素" }
    }

    $installed = Join-Path $installDir 'mathtype-rs.exe'
    $actual = (& $installed --version | Out-String).Trim()
    if ($actual -ne $expected) { throw "安装后的可执行文件 --version 输出为 '$actual'，预期 '$expected'" }

    $installConfig = Join-Path $env:APPDATA 'mathtype-rs\install.json'
    Assert-InstallConfig $installConfig $installDir '完整安装'

    $log = Get-Content -Raw -LiteralPath (Join-Path $installDir 'install-log.txt')
    if ($log -notmatch 'Word=True') { throw '安装日志没有记录检测到 Word' }
    if ($log -notmatch 'WPS=True') { throw '安装日志没有记录检测到 WPS' }
    if ($log -notmatch 'detected Word=') { throw '安装日志没有检测结果行' }
    if ($log -notmatch 'install scope: Lite') { throw '默认安装没有使用精简模式' }
    if ($log -notmatch 'skipped OLE object server') { throw '精简模式没有跳过 OLE 注册' }

    foreach ($key in @(
            'HKCU:\Software\Microsoft\Office\Word\Addins\MathTypeRs.Addin',
            'HKCU:\Software\Classes\CLSID\{8F6C2B41-5A7D-4E93-B0C1-2D4E6F8A9B3C}'
        )) {
        if (-not (Test-Path -LiteralPath $key)) { throw "静默安装后缺少注册表项 $key" }
    }
    foreach ($key in @(
            'HKCU:\Software\Classes\CLSID\{7C3E9A54-1B62-4E7D-9F03-5A8C2D6E1B47}',
            'HKLM:\Software\Classes\CLSID\{7C3E9A54-1B62-4E7D-9F03-5A8C2D6E1B47}'
        )) {
        if (Test-Path -LiteralPath $key) { throw "精简模式不应注册 OLE 对象服务器：$key" }
    }

    $wpsDir = Join-Path $env:APPDATA "kingsoft\wps\jsaddons\MathTypeRs_$version"
    if (-not (Test-Path -LiteralPath $wpsDir)) { throw "静默安装后缺少 WPS 加载项目录 $wpsDir" }
    foreach ($manifest in @('jsplugins.xml', 'publish.xml')) {
        $manifestPath = Join-Path $env:APPDATA "kingsoft\wps\jsaddons\$manifest"
        $doc = [xml](Get-Content -Raw -Encoding UTF8 -LiteralPath $manifestPath)
        $entry = @($doc.jsplugins.jsplugin | Where-Object { $_.name -eq 'MathTypeRs' })
        if ($entry.Count -ne 1 -or $entry[0].version -ne $version) {
            throw "$manifest 中没有唯一的 MathTypeRs 条目或版本不是 $version"
        }
    }
    $mainJs = Get-Content -Raw -LiteralPath (Join-Path $wpsDir 'js\main.js')
    if ($mainJs -notmatch [regex]::Escape("var ADDIN_VERSION = '$version';")) {
        throw '安装后的 main.js 没有写入版本'
    }

    $runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    $logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
    if (-not $logon) { throw '静默安装后缺少转换桥自启动项' }
    # 注册表里存的是解析后的长路径，安装目录可能来自 8.3 短名，GetFullPath 与
    # Resolve-Path 都不展开父目录的短名。GUID 目录名是唯一且没有短名形式，按它
    # 比较后缀，避开 RUNNER~1 与 runneradmin 的差异。
    $installMarker = Split-Path -Leaf (Split-Path -Parent $installDir)
    $installPattern = [regex]::Escape("$installMarker\app\mathtype-rs.exe")
    $runPattern = $installPattern + '" --serve 0$'
    if ($logon.MathTypeRsBridge -notmatch $runPattern) {
        throw "自启动项没有指向安装目录：$($logon.MathTypeRsBridge)"
    }

    # 桌面与开始菜单的快捷方式默认勾选，静默安装也照建，目标与工作目录都指向安装目录。
    Assert-Shortcut $desktopShortcut '桌面快捷方式' $installPattern $installMarker
    Assert-Shortcut $startMenuShortcut '开始菜单快捷方式' $installPattern $installMarker
    if (-not (Test-Path -LiteralPath $uninstallKey)) {
        throw "静默安装后没有卸载条目：$uninstallKey"
    }

    $uninstaller = Join-Path $installDir 'unins000.exe'
    if (-not (Test-Path -LiteralPath $uninstaller)) { throw '安装目录缺少 unins000.exe' }
    $uninstallLog = Join-Path $tmp 'setup-uninstall.log'
    Invoke-SetupProcess $uninstaller @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$uninstallLog`""
    ) $uninstallLog 300

    for ($i = 0; $i -lt 60; $i++) {
        if (-not (Test-Path -LiteralPath $installDir)) { break }
        Start-Sleep -Milliseconds 500
    }
    if (Test-Path -LiteralPath $installDir) { throw "卸载后安装目录仍存在：$installDir" }
    if (Test-Path -LiteralPath $installConfig) { throw "卸载后仍存在安装路径配置：$installConfig" }

    foreach ($key in @(
            'HKCU:\Software\Microsoft\Office\Word\Addins\MathTypeRs.Addin',
            'HKCU:\Software\Classes\CLSID\{8F6C2B41-5A7D-4E93-B0C1-2D4E6F8A9B3C}'
        )) {
        if (Test-Path -LiteralPath $key) { throw "卸载后仍存在注册表项 $key" }
    }
    if (Test-Path -LiteralPath 'HKCU:\Software\Classes\CLSID\{7C3E9A54-1B62-4E7D-9F03-5A8C2D6E1B47}') {
        throw '精简模式卸载后出现了 OLE 注册'
    }
    if (Test-Path -LiteralPath $wpsDir) { throw "卸载后仍存在 WPS 加载项目录 $wpsDir" }
    $logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
    if ($logon) { throw '卸载后仍存在转换桥自启动项' }
    if (Test-Path -LiteralPath $desktopShortcut) { throw "卸载后桌面仍存在快捷方式：$desktopShortcut" }
    if (Test-Path -LiteralPath $startMenuShortcut) { throw "卸载后开始菜单仍存在快捷方式：$startMenuShortcut" }
    if (Test-Path -LiteralPath $uninstallKey) { throw "卸载后仍存在卸载条目：$uninstallKey" }

    # 第二段：只装 WPS 的机器。固定跳过 Word 与 LibreOffice，安装不报错且只配置 WPS。
    # 不删 Word 键，避免在装有 Word 的开发机上清掉真实配置；跳过变量已足够。
    $env:MATHTYPE_RS_TEST_SKIP_HOSTS = 'word,libreoffice'
    $installDir2 = Join-Path $tmp 'app2'
    $setupLog2 = Join-Path $tmp 'setup-install-wps.log'
    Invoke-SetupProcess $setup @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
        "/DIR=`"$installDir2`"", "/LOG=`"$setupLog2`""
    ) $setupLog2 300
    $log2 = Get-Content -Raw -LiteralPath (Join-Path $installDir2 'install-log.txt')
    if ($log2 -notmatch 'Word=False') { throw '只装 WPS 的场景没有把 Word 判为不存在' }
    if ($log2 -notmatch 'skipped Word add-in') { throw '只装 WPS 的场景没有跳过 Word 加载项' }
    if (Test-Path -LiteralPath 'HKCU:\Software\Microsoft\Office\Word\Addins\MathTypeRs.Addin') {
        throw '只装 WPS 的场景仍写入了 Word 加载项注册'
    }
    $wpsDir2 = Join-Path $env:APPDATA "kingsoft\wps\jsaddons\MathTypeRs_$version"
    if (-not (Test-Path -LiteralPath $wpsDir2)) { throw '只装 WPS 的场景没有安装 WPS 加载项' }
    Assert-InstallConfig $installConfig $installDir2 '只装 WPS 的场景'
    $uninstaller2 = Join-Path $installDir2 'unins000.exe'
    Invoke-SetupProcess $uninstaller2 @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
        "/LOG=`"$(Join-Path $tmp 'setup-uninstall-wps.log')`""
    ) (Join-Path $tmp 'setup-uninstall-wps.log') 300
    for ($i = 0; $i -lt 60; $i++) {
        if (-not (Test-Path -LiteralPath $installDir2)) { break }
        Start-Sleep -Milliseconds 500
    }
    if (Test-Path -LiteralPath $installDir2) { throw '只装 WPS 的场景卸载后安装目录仍存在' }
    if (Test-Path -LiteralPath $installConfig) { throw '只装 WPS 的场景卸载后仍存在安装路径配置' }
    if (Test-Path -LiteralPath $wpsDir2) { throw '只装 WPS 的场景卸载后 WPS 目录仍存在' }
    if (Test-Path -LiteralPath $desktopShortcut) { throw '只装 WPS 的场景卸载后桌面仍存在快捷方式' }
    if (Test-Path -LiteralPath $startMenuShortcut) { throw '只装 WPS 的场景卸载后开始菜单仍存在快捷方式' }
    if (Test-Path -LiteralPath $uninstallKey) { throw '只装 WPS 的场景卸载后仍存在卸载条目' }

    # 第三段：只装 Word 的机器。跳过 WPS 与 LibreOffice，Word 注册与安装路径配置仍写入。
    $env:MATHTYPE_RS_TEST_SKIP_HOSTS = 'wps,libreoffice'
    $installDir3 = Join-Path $tmp 'app3'
    $setupLog3 = Join-Path $tmp 'setup-install-word.log'
    Invoke-SetupProcess $setup @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
        "/DIR=`"$installDir3`"", "/LOG=`"$setupLog3`""
    ) $setupLog3 300
    $log3 = Get-Content -Raw -LiteralPath (Join-Path $installDir3 'install-log.txt')
    if ($log3 -notmatch 'WPS=False') { throw '只装 Word 的场景没有把 WPS 判为不存在' }
    if ($log3 -notmatch 'skipped WPS add-in') { throw '只装 Word 的场景没有跳过 WPS 加载项' }
    if (-not (Test-Path -LiteralPath 'HKCU:\Software\Microsoft\Office\Word\Addins\MathTypeRs.Addin')) {
        throw '只装 Word 的场景没有安装 Word 加载项'
    }
    Assert-InstallConfig $installConfig $installDir3 '只装 Word 的场景'
    $uninstaller3 = Join-Path $installDir3 'unins000.exe'
    Invoke-SetupProcess $uninstaller3 @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
        "/LOG=`"$(Join-Path $tmp 'setup-uninstall-word.log')`""
    ) (Join-Path $tmp 'setup-uninstall-word.log') 300
    for ($i = 0; $i -lt 60; $i++) {
        if (-not (Test-Path -LiteralPath $installDir3)) { break }
        Start-Sleep -Milliseconds 500
    }
    if (Test-Path -LiteralPath $installDir3) { throw '只装 Word 的场景卸载后安装目录仍存在' }
    if (Test-Path -LiteralPath $installConfig) { throw '只装 Word 的场景卸载后仍存在安装路径配置' }
    if (Test-Path -LiteralPath 'HKCU:\Software\Microsoft\Office\Word\Addins\MathTypeRs.Addin') {
        throw '只装 Word 的场景卸载后仍存在 Word 加载项注册'
    }

    # 第四段：完整模式。提权安装到临时目录，OLE 用机器级注册。
    if ($isAdmin) {
        $env:MATHTYPE_RS_TEST_SKIP_HOSTS = 'wps,libreoffice'
        $installDir4 = Join-Path $tmp 'app4'
        $setupLog4 = Join-Path $tmp 'setup-install-full.log'
        Invoke-SetupProcess $setup @(
            '/ALLUSERS', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
            "/DIR=`"$installDir4`"", "/LOG=`"$setupLog4`""
        ) $setupLog4 300
        $log4 = Get-Content -Raw -LiteralPath (Join-Path $installDir4 'install-log.txt')
        if ($log4 -notmatch 'install scope: Machine') { throw '完整模式没有使用机器级作用域' }
        if ($log4 -notmatch 'register OLE object server machine-wide') {
            throw '完整模式没有注册机器级 OLE 对象服务器'
        }
        $oleKey = 'HKLM:\Software\Classes\CLSID\{7C3E9A54-1B62-4E7D-9F03-5A8C2D6E1B47}'
        if (-not (Test-Path -LiteralPath $oleKey)) { throw "完整模式缺少机器级 OLE 注册：$oleKey" }
        if (Test-Path -LiteralPath 'HKCU:\Software\Classes\CLSID\{7C3E9A54-1B62-4E7D-9F03-5A8C2D6E1B47}') {
            throw '完整模式仍写入了用户级 OLE 注册'
        }
        $uninstaller4 = Join-Path $installDir4 'unins000.exe'
        Invoke-SetupProcess $uninstaller4 @(
            '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
            "/LOG=`"$(Join-Path $tmp 'setup-uninstall-full.log')`""
        ) (Join-Path $tmp 'setup-uninstall-full.log') 300
        for ($i = 0; $i -lt 60; $i++) {
            if (-not (Test-Path -LiteralPath $installDir4)) { break }
            Start-Sleep -Milliseconds 500
        }
        if (Test-Path -LiteralPath $installDir4) { throw '完整模式卸载后安装目录仍存在' }
        if (Test-Path -LiteralPath $oleKey) { throw '完整模式卸载后仍存在机器级 OLE 注册' }
    } else {
        Write-Host 'skipping full-mode smoke: this account is not elevated'
    }
}
catch {
    $failed = $true
    Write-Error $_.Exception.Message
    $installLog = Join-Path $installDir 'install-log.txt'
    if (Test-Path -LiteralPath $installLog) {
        Write-Host '--- install-log.txt ---'
        Get-Content -Raw -LiteralPath $installLog | Write-Host
    }
    if (Test-Path -LiteralPath $setupLog) {
        Write-Host '--- setup log (tail) ---'
        Get-Content -LiteralPath $setupLog -Tail 40 | Write-Host
    }
    $errorFile = Join-Path $env:TEMP 'mathtype-rs-install-error.txt'
    if (Test-Path -LiteralPath $errorFile) {
        Write-Host '--- install error ---'
        Get-Content -Raw -LiteralPath $errorFile | Write-Host
    }
}
finally {
    Remove-Item -LiteralPath (Join-Path $env:TEMP 'mathtype-rs-install-error.txt') -Force -ErrorAction SilentlyContinue
    $env:APPDATA = $savedAppData
    $env:MATHTYPE_RS_TEST_SKIP_HOSTS = $savedHosts
    if ($null -ne $desktopShortcutBytes) {
        [IO.File]::WriteAllBytes($desktopShortcut, $desktopShortcutBytes)
    } else {
        Remove-Item -LiteralPath $desktopShortcut -Force -ErrorAction SilentlyContinue
    }
    if ($null -ne $startMenuShortcutBytes) {
        [IO.File]::WriteAllBytes($startMenuShortcut, $startMenuShortcutBytes)
    } else {
        Remove-Item -LiteralPath $startMenuShortcut -Force -ErrorAction SilentlyContinue
    }
    Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
    if (-not $wordMarkerExisted) {
        Remove-Item -Path $wordMarker -Recurse -Force -ErrorAction SilentlyContinue
    }
    if (-not $officeExisted) {
        Remove-Item -Path $officeRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

if ($failed) { exit 1 }

# 免安装包解压后必须能直接运行。
$tmp = Join-Path $env:TEMP ('mathtype-rs-zip-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    Expand-Archive -LiteralPath $archive -DestinationPath $tmp -Force
    # Verify the extracted copies, which must keep the signatures from the stage.
    if ($script:signingStatus -eq 'signed') {
        try {
            Assert-SignedCopies '解压副本' @(
                (Join-Path $tmp 'mathtype-rs.exe')
                (Join-Path $tmp 'mathtype-rs-word-addin.dll')
                (Join-Path $tmp 'mathtype-rs-ole-server.exe')
            )
        } catch {
            Fail $_.Exception.Message
        }
    }
    $actual = (& (Join-Path $tmp 'mathtype-rs.exe') --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) { throw "压缩包内的可执行文件无法运行，退出码 $LASTEXITCODE" }
    if ($actual -ne $expected) {
        Fail "压缩包内的可执行文件 --version 输出为“$actual”，预期“$expected”"
    }
    $marker = (Get-Content -Raw -LiteralPath (Join-Path $tmp 'apps\wps-addin\VERSION')).Trim()
    if ($marker -ne $version) {
        Fail "包内加载项版本标记为“$marker”，预期“$version”"
    }
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

Remove-Item -Recurse -Force $stage
Write-Host "已生成 $archive"
Write-Host "已生成 $setup"
