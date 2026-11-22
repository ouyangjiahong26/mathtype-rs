# 构建 Windows x64 发布包。产物 release-out\mathtype-rs-<版本>-windows-x64.zip
# 只含五项：可执行文件、两份代码许可、Latin Modern Math 许可、字体 NOTICE。
#
# win-ci-vm 是 shell 执行器（Windows PowerShell 5.1）。不设 $ErrorActionPreference='Stop'：
# runner 重定向 stderr 时，原生命令的告警会被包装成 ErrorRecord，Stop 会让第一条告警终止脚本。
# 每个原生命令后显式检查 $LASTEXITCODE。

$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $root

# MR 管线与其他作业一样先合入目标分支，Windows 构建检查的才是合并结果。
if ($env:CI_MERGE_REQUEST_TARGET_BRANCH_NAME) {
    $target = $env:CI_MERGE_REQUEST_TARGET_BRANCH_NAME
    git fetch --no-tags origin $target
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
    git -c user.name=ci -c user.email=ci@example.invalid merge --no-edit "origin/$target"
    if ($LASTEXITCODE -ne 0) {
        Write-Host "合入 $target 失败，先在本地解决冲突"
        git status --short
        exit 1
    }
}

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

$out = 'release-out'
$stage = Join-Path $out 'windows-stage'
if (Test-Path $out) {
    Remove-Item -Recurse -Force $out
}
New-Item -ItemType Directory -Force -Path $stage | Out-Null

# 静态链接 MSVC 运行库，压缩包不依赖目标机另装 VC++ 运行库。
$env:RUSTFLAGS = '-C target-feature=+crt-static'

cargo build --release --locked -p mathtype-rs --bin mathtype-rs
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$exe = Join-Path $root 'target\release\mathtype-rs.exe'
if (-not (Test-Path $exe)) {
    Write-Error "未找到构建产物 $exe"
    exit 1
}

$expected = "mathtype-rs $version"
$actual = (& $exe --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}
if ($actual -ne $expected) {
    Write-Error "可执行文件 --version 输出为“$actual”，预期“$expected”"
    exit 1
}

Copy-Item $exe (Join-Path $stage 'mathtype-rs.exe')
Copy-Item 'LICENSE-MIT', 'LICENSE-APACHE' $stage
Copy-Item 'crates\mt-render\assets\fonts\LM-MATH-LICENSE.txt' $stage
Copy-Item 'assets\fonts\mathtype\NOTICE' $stage

$name = "mathtype-rs-$version-windows-x64"
$archive = Join-Path $out "$name.zip"
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive -CompressionLevel Optimal
if (-not (Test-Path $archive)) {
    Write-Error "未生成 $archive"
    exit 1
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::OpenRead((Resolve-Path $archive).Path)
$entries = @($zip.Entries | ForEach-Object { $_.FullName }) | Sort-Object
$zip.Dispose()
$expectedEntries = @(
    'LICENSE-APACHE'
    'LICENSE-MIT'
    'LM-MATH-LICENSE.txt'
    'NOTICE'
    'mathtype-rs.exe'
) | Sort-Object
$differences = Compare-Object $entries $expectedEntries
if ($differences) {
    Write-Error "压缩包成员与预期不符：`n$($differences | Out-String)"
    exit 1
}

$tmp = Join-Path $env:TEMP ("mathtype-rs-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    Expand-Archive -LiteralPath $archive -DestinationPath $tmp -Force
    $actual = (& (Join-Path $tmp 'mathtype-rs.exe') --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
    if ($actual -ne $expected) {
        Write-Error "压缩包内的可执行文件 --version 输出为“$actual”，预期“$expected”"
        exit 1
    }
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

Remove-Item -Recurse -Force $stage
Write-Host "已生成 $archive"
