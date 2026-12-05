# ADR 0019：ARM64 发布包在目标架构上原生构建，Windows 的进程内组件保持 x64

日期：2026-12-05 · 状态：已接受

## 背景

发布产物此前只有 Windows x64 与 Linux amd64。Linux ARM64 用户没有可安装的包。Windows ARM64 用户可以装 x64 包装在 Prism 模拟下运行，但编辑器、转换桥与命令行都不是原生代码，安装包也没有按 ARM64 声明架构。

Windows 上的宿主集成决定了包内组件的架构。ARM64 Windows 上的 Microsoft 365 与 WPS 采用 ARM64EC 进程。ARM64EC 进程可以加载 x64 与 ARM64EC 二进制，不能加载纯 ARM64 二进制。Word 加载项是进程内 COM 组件，必须能被 ARM64EC 的 Word 加载。OLE 对象服务器是进程外组件，通过 COM 与宿主通信，宿主架构不限制它。

GitHub 托管的 `ubuntu-24.04-arm` 与 `windows-11-arm` 已是稳定标签，可以在目标架构上原生构建并运行安装冒烟。Rust 的 `aarch64-pc-windows-msvc` 是 Tier 1 目标，`x86_64-pc-windows-msvc` 可以在 ARM64 主机上交叉编译。

## 决策

1. Linux 增加 `linux-arm64` 的 tar.gz 与 deb，在 `ubuntu-24.04-arm` 上沿用同一个 Debian 12 容器构建。`package-linux.sh` 按 `uname -m` 决定产物名与 deb 的 `Architecture`，并用 `readelf` 核对可执行文件的机器类型。
2. Windows 增加 `windows-arm64` 的 zip 与安装包，在 `windows-11-arm` 上原生构建。编辑器与转换桥用 `aarch64-pc-windows-msvc`，Word 加载项与 OLE 对象服务器用 `x86_64-pc-windows-msvc` 交叉编译。
3. Windows 安装包按架构声明能力。ARM64 包用 `ArchitecturesAllowed=arm64 and x64compatible` 与 `ArchitecturesInstallIn64BitMode=arm64`，要求 Windows 11 ARM64 且具备 x64 模拟能力。x64 包保持 `x64compatible`，仍可装在 ARM64 Windows 上走模拟。
4. `package-windows.ps1` 读取每个 PE 头的机器类型。ARM64 包的编辑器必须是 `0xAA64`，Word 加载项与 OLE 对象服务器必须是 `0x8664`，安装后的副本再核对一次。打包脚本用 Inno Setup 的 `Architecture` 预处理变量选择输出名与架构声明。
5. 发布链路按八个产物收口。`publish.sh` 生成八行 `SHA256SUMS` 并校验 GitHub Release 的九个附件。Windows 冒烟证据检查器增加 `--arch`，`smoke-windows.ps1` 记录机器架构并校验产物名。发布审批要求 x64 与 arm64 各一份证据。
6. CI 增加 `build-linux-arm64` 与 `build-windows-arm64`。两者与现有打包作业一样准备内嵌字体、清理工作区缓存、上传构件。`build-windows-arm64` 在打包前运行 `ci/check-windows.ps1`。两个作业加入 `report-checks` 的提交状态，规则集同步为九个必需检查。
7. 编辑器在 Windows ARM64 上仍用 OpenGL。设备驱动不提供 OpenGL 3.3 时，由用户安装微软的 OpenGL/OpenCL/Vulkan 兼容包，不在本次切换渲染后端。

## 备选方案

- 把 Word 加载项也编成纯 ARM64。否决：ARM64EC 的 Office 无法加载纯 ARM64 的进程内 DLL，Word 功能区会直接失效。
- 把 Word 加载项与 OLE 对象服务器编成 ARM64EC。可行，但引入一个新的 Rust 目标与一套未在本仓库验证过的依赖组合。本次先用 Office 官方兼容路径 x64，等加载项性能成为实际问题再评估。
- Windows 只发 x64 包，靠模拟覆盖 ARM64。否决：编辑器与转换桥无法获得原生效能，也没有可验证的 ARM64 安装路径，不能满足 ARM 支持的目标。
- 全部在 x64 运行器上交叉编译。否决：`--version`、`--font-report` 与安装冒烟都要运行目标二进制，x64 主机不能执行 ARM64 程序。原生 ARM 运行器已经可用，交叉编译只保留 Windows 包内 x64 组件的部分。

## 后果

- Windows ARM64 包是混合架构包。改动打包脚本或安装包时，PE 断言与注释要一起维护，不能把加载项或对象服务器改成纯 ARM64。
- 发布门禁从一次 Windows 宿主冒烟变成 x64 与 arm64 各一次。缺少 ARM64 证据时不得批准发布。
- 线上规则集在包含两个 ARM64 作业的改动合入 `main` 后，要按 `docs/agents/issue-tracker.md` 的命令把必需检查从七个更新为九个。
- Windows ARM64 的图形能力依赖设备驱动或微软兼容包。发布说明与 README 要写明这一点，不能承诺所有 ARM64 设备开箱可用。
- 两个 ARM64 作业增加 CI 运行时间。仓库是公开仓库，标准 ARM64 运行器不另计费。
