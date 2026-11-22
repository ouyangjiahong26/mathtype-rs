# 加载项版本的唯一解析入口。install.ps1、uninstall.ps1、verify.ps1 点源引用本文件。
#
# 版本只有一个来源：仓库根 Cargo.toml 的 [workspace.package] version。发布包不带
# Cargo.toml，打包脚本把同一个值写进与脚本同目录的 VERSION。显式 -Version 优先于两者。

# 输出 Cargo.toml 中 [workspace.package] 的 version，文件不存在或没有该字段时输出 $null。
function Read-WorkspaceVersion([string]$CargoToml) {
    if (-not (Test-Path -LiteralPath $CargoToml)) { return $null }
    $inSection = $false
    foreach ($line in Get-Content -LiteralPath $CargoToml) {
        if ($line -match '^\[') {
            $inSection = $line -match '^\[workspace\.package\]'
            continue
        }
        if ($inSection -and $line -match '^\s*version\s*=\s*"([^"]+)"') { return $Matches[1] }
    }
    return $null
}

# 解析加载项版本：显式 -Version、仓库根 Cargo.toml、同目录 VERSION 标记。
# 三处都取不到，或取到的值不是合法的版本字符串时报错，不回退到任何内置版本。
function Get-AddinVersion([string]$Explicit, [string]$ScriptRoot) {
    if ($Explicit) {
        $version = $Explicit
    } else {
        $repoRoot = Split-Path -Parent (Split-Path -Parent $ScriptRoot)
        $cargoToml = Join-Path $repoRoot 'Cargo.toml'
        $version = Read-WorkspaceVersion $cargoToml
        if (-not $version) {
            $marker = Join-Path $ScriptRoot 'VERSION'
            if (Test-Path -LiteralPath $marker) {
                $version = (Get-Content -Raw -LiteralPath $marker).Trim()
            }
            if (-not $version) {
                throw "无法确定加载项版本：$cargoToml 没有 [workspace.package] version，$marker 也不存在或为空。请显式传入 -Version。"
            }
        }
    }
    if ($version -notmatch '^[0-9A-Za-z][0-9A-Za-z.+_-]*$') {
        throw "加载项版本格式无效：$version"
    }
    return $version
}
