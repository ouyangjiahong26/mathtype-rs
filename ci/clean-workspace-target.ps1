# 清理 target 目录中工作区各包的编译产物，只保留第三方依赖（#197、#204）。
#
# Windows PowerShell 5.1 重定向标准错误流时，原生命令输出的提示在 Stop 模式下会触发终止错误，
# 因此不设 ErrorActionPreference 为 Stop，改为每次调用原生命令后显式检查退出码。
#
# ARM64 打包作业在同一个 target 目录里同时构建宿主目标与 x86_64。清理默认目标后，
# 按 MATHTYPE_RS_CLEAN_TARGETS 列出的三元组逐个清理，避免旧 rlib 被复用。

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$lines = @(cargo tree --workspace --depth 0 --prefix none)
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$pkgArgs = @()
foreach ($line in $lines) {
    if ($line -match '^\s*(\S+)') {
        $pkgArgs += '-p'
        $pkgArgs += $Matches[1]
    }
}

if ($pkgArgs.Count -eq 0) {
    Write-Error '错误：cargo tree 未列出任何工作区包，清理终止'
    exit 1
}

$targets = @()
if ($env:MATHTYPE_RS_CLEAN_TARGETS) {
    $targets = @($env:MATHTYPE_RS_CLEAN_TARGETS -split ',' |
        ForEach-Object { $_.Trim() } |
        Where-Object { $_ })
}

# 宿主目标的产物在 target\debug 与 target\release，先按默认目标清理。
cargo clean @pkgArgs
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}
cargo clean --release @pkgArgs
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

# 显式 --target 构建的产物在 target\<三元组> 下，逐个清理。
foreach ($target in $targets) {
    cargo clean @pkgArgs --target $target
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
    cargo clean --release @pkgArgs --target $target
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
}
