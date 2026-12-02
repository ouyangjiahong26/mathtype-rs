# Windows 检查作业：先合入 MR 目标分支，再跑只在 Windows 上编译的加载项。
# win-ci-vm 是 shell 执行器（Windows PowerShell 5.1）。不设 $ErrorActionPreference='Stop'：
# 原生命令后显式检查 $LASTEXITCODE，同 package-windows.ps1。

# 脚本在仓库的 ci/ 下，上一级就是仓库根。
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# MR 管线与其他作业一样先合入目标分支，Windows 检查的才是合并结果。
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

cargo clippy -p mathtype-word-addin --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

cargo test -p mathtype-word-addin
exit $LASTEXITCODE
