# 当前 Windows 的真实架构，取值 x64 或 arm64。
#
# Windows PowerShell 5.1 在 ARM64 Windows 上是 ARM64X 二进制，PROCESSOR_ARCHITECTURE
# 跟随父进程选择视图。父进程是 x64 或 x86 时，它报告 AMD64，PROCESSOR_ARCHITEW6432
# 也不可靠。Win32_ComputerSystem.SystemType 描述实际的操作系统，返回
# "ARM64-based PC" 或 "x64-based PC"，不受调用进程的模拟位数影响。
function Get-WindowsArchitecture {
    try {
        $systemType = (Get-CimInstance -ClassName Win32_ComputerSystem -ErrorAction Stop).SystemType
        if ($systemType -match 'ARM64') { return 'arm64' }
        if ($systemType -match 'x64') { return 'x64' }
    } catch {
        # CIM 不可用时退回环境变量，至少能处理原生 ARM64 进程。
    }
    if ($env:PROCESSOR_ARCHITEW6432 -eq 'ARM64' -or $env:PROCESSOR_ARCHITECTURE -eq 'ARM64') {
        return 'arm64'
    }
    return 'x64'
}
