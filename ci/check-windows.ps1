# Windows 检查作业：编译并测试仅在 Windows 平台生效的 Word 加载项。
#
# Windows PowerShell 5.1 重定向标准错误流时，原生命令输出的提示在 Stop 模式下会触发终止错误，
# 因此不设 ErrorActionPreference 为 Stop，改为每次调用原生命令后显式检查退出码。

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

cargo clippy -p mathtype-word-addin --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

cargo test -p mathtype-word-addin --no-fail-fast
exit $LASTEXITCODE
