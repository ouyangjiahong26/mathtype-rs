# Windows 与 LibreOffice 发布冒烟检查单

本检查单是标签发布的放行记录模板。每个 `vMAJOR.MINOR.PATCH` 标签在批准 `release` 环境前，由操作者在干净的 Windows 虚拟机上按本单执行。x64 与 arm64 各执行一次，各自使用对应架构的安装包与 zip，二者都必须来自该标签的同一次 CI 运行，不能用本地重新构建的产物顶替。ARM64 检查在 Windows 11 ARM64 虚拟机上执行，Word 与 WPS 也用 ARM64EC 版本。

## 发布信息

| 项目 | 值 |
| --- | --- |
| 版本 | `<版本>` |
| 架构 | `<x64 或 arm64>` |
| 标签 | `v<版本>` |
| 源码提交 | `<40 位提交 SHA>` |
| CI 运行 | `<https://github.com/ouyangjiahong26/mathtype-rs/actions/runs/编号>` |
| 安装包 | `mathtype-rs-<版本>-windows-<架构>-setup.exe` |
| 安装包 SHA256 | `<64 位十六进制>` |
| 免安装包 | `mathtype-rs-<版本>-windows-<架构>.zip` |
| 免安装包 SHA256 | `<64 位十六进制>` |
| 证据目录 | `D:\mathtype-evidence\v<版本>-<架构>` |
| 操作者 | `<姓名>` |
| 执行日期 | `<YYYY-MM-DD>` |

## 虚拟机与宿主

| 项目 | 值 |
| --- | --- |
| 虚拟机管理程序 | `<Hyper-V、VMware 或 VirtualBox>` |
| 干净快照 | `<快照名>` |
| Windows 版本与内部版本 | `<Windows 11 23H2，22631.x>` |
| 系统架构 | `<x64 或 arm64>` |
| 账户 | `<管理员账户>` |
| Microsoft Word 版本 | `<16.0.x>` |
| WPS 版本 | `<12.1.x>` |
| LibreOffice 版本 | `<24.2.x 或 未安装>` |
| 网络 | `<离线或可访问 GitHub>` |

## 前提

- 虚拟机从干净快照启动，未安装 mathtype-rs。
- Word、WPS、编辑器、OLE 对象服务器没有运行。
- PowerShell 以管理员身份启动，完整模式需要机器级 OLE 注册。
- 已从该标签的同一次 CI 运行下载该架构的两个 Windows 产物到 `release-out`。
- 已检出标签 `v<版本>` 的源码，`-RepoRoot` 指向该检出。
- 证据目录不存在或为空，每次执行使用新目录，x64 与 arm64 不共用目录。失败后先恢复快照，不要复用旧证据目录。

## 执行

1. 只读预检，不写证据，不安装任何东西。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File ci\smoke-windows.ps1 -Architecture <架构> -PlanOnly
```

2. 正式执行。脚本在 WPS 阶段暂停，等人工完成首次启用与插入编辑。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File ci\smoke-windows.ps1 `
  -Setup release-out\mathtype-rs-<版本>-windows-<架构>-setup.exe `
  -Zip release-out\mathtype-rs-<版本>-windows-<架构>.zip `
  -Architecture <架构> `
  -RepoRoot <源码目录> `
  -EvidenceRoot D:\mathtype-evidence\v<版本>-<架构> `
  -Tag v<版本> `
  -CiRunUrl <CI 运行 URL>
```

3. 在 Linux 或装有 python3 的机器上校验证据。

```bash
bash ci/release/check-smoke-evidence.sh --self-test
bash ci/release/check-smoke-evidence.sh --arch <架构> \
  --evidence <证据目录> \
  --release-out <下载产物的 release-out 目录>
```

`--self-test` 在临时目录运行正反样例，不需要真实证据。正式校验要求 `manifest.json` 的 `overall` 为 `PASS`，机器架构与 `--arch` 一致，六个阶段全部 `PASS`，日志与截图的 SHA256 匹配，安装包与 zip 的 SHA256 与 `release-out` 同名文件一致。

## 阶段结果

| 阶段 | 结果 | 证据 |
| --- | --- | --- |
| install-full | `<PASS 或 FAIL>` | `logs/install-full.log`、`logs/setup-install.log` |
| word-smoke | `<PASS 或 FAIL>` | `logs/word-smoke.log` |
| ole-smoke | `<PASS 或 FAIL>` | `logs/ole-smoke.log`、`screenshots/ole-wps-window.png` |
| wps-smoke | `<PASS 或 FAIL>`，人工 | `logs/wps-smoke.log`、`logs/bridge.log`、`screenshots/wps-first-enable.png` |
| uninstall-reinstall | `<PASS 或 FAIL>` | `logs/uninstall-reinstall.log`、`logs/setup-uninstall.log`、`logs/setup-reinstall.log` |
| portable-zip | `<PASS 或 FAIL>` | `logs/portable-zip.log`、`logs/install-log-portable.txt` |

## 三份宿主验收输出

- Word：`logs/word-smoke.log` 含 `PASS` 汇总行，覆盖插入内联公式、双击编辑路径、复制粘贴、保存关闭重开。转录结束标记不算结论。
- OLE：`logs/ole-smoke.log` 含 `PASS` 汇总行，覆盖插入对象、`DoVerb(-2)` 打开编辑器、写入回对象、保存重开。
- WPS：`logs/wps-smoke.log` 含 `PASS` 汇总行，覆盖首次启用后的健康探针与截图。

三份输出都来自安装目录里的产物。任何一份失败时记录失败项原文，不删日志。

## WPS 首次启用与插入编辑

- 首次启用：在 WPS 界面确认 `MathTypeRs` 加载项，首次加载时若弹出“MathType 加载项必须在 VBA 环境中运行，请先安装 VBA”提示，按 [WPS 加载项安装文档](../wps-addin-install.md) 的“WPS 首次加载提示需要 VBA 环境”一节处理，确认后功能区出现 MathTypeRs 组。
- 插入与编辑：用功能区插入内联公式，双击公式打开 mathtype-rs 编辑器，修改后保存并关闭，文档里的公式随之更新。
- 截图：`screenshots/wps-first-enable.png`，SHA256 `<64 位十六进制>`。
- 人工确认人：`<姓名>`，确认时间 `<YYYY-MM-DD HH:MM>`。

## 卸载重装与免安装解压

- 卸载后安装目录、Word 加载项注册、机器级 OLE 类、WPS 加载项目录、`install.json`、转换桥自启动项、卸载条目都已删除。
- 重装后完整模式的机器级 OLE 与服务端路径恢复，`install-log.txt` 记录 `install scope: Machine`。
- 免安装包解压后 `mathtype-rs.exe --version` 输出为 `mathtype-rs <版本>`，`install.ps1` 把 Word 加载项、WPS 加载项注册到解压目录，`install.ps1 -Uninstall` 清理干净。

## Authenticode 签名与 SmartScreen

- 签名状态：`<未签名>` 或 `<证书主题、颁发者、指纹>`。
- 未签名时记录打开安装包时的 SmartScreen 提示，以及选择“更多信息”和“仍要运行”的过程。签名不列入版本的退出条件（#134），未签名时只记录状态。
- 用一行命令安装再装一次：`irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex`。记录运行安装包时是否出现 SmartScreen 提示。出现时按缺陷处理，并改掉站点上“可以避开”的说法。
- 已签名时用 `Get-AuthenticodeSignature` 读回 `Status=Valid` 与签名者。
- 用 `SHA256SUMS` 校验该架构下载的两个 Windows 产物，另一架构的两个文件由另一份检查单记录。

## LibreOffice 安装后 .oxt 冒烟

这一项不在 `smoke-windows.ps1` 与 Linux CI 的 UNO 测试内。脚本用 `MATHTYPE_RS_TEST_SKIP_HOSTS=libreoffice` 固定宿主，避免虚拟机已装的 LibreOffice 改变其他阶段的结果。虚拟机上装有 LibreOffice 时，在完整模式安装后单独执行：

1. 打开 LibreOffice Writer。
2. 在“工具 > 扩展管理器”确认 `mathtype-rs 公式` 扩展已安装并启用。
3. 用 MathTypeRs 工具条插入公式，双击公式打开编辑器，修改后保存。
4. 关闭 Writer 再打开文档，公式仍在。
5. 记录 LibreOffice 版本、结果与截图 `screenshots/libreoffice-oxt.png`，截图 SHA256 `<64 位十六进制>`。

虚拟机未安装 LibreOffice 时本项记“未执行”，发布不得放行。Linux CI 的 UNO 测试只覆盖源码树里的扩展，不等于 Windows 安装后的验收。

## 放行

- x64 与 arm64 两份 `manifest.json` 的 `overall` 均为 `PASS`，两次 `check-smoke-evidence.sh --arch` 正式校验通过。
- 上面六个阶段全部 `PASS`，三份宿主输出、WPS 截图齐全。
- 签名与 LibreOffice 两项已记录，未完成项不得留空。
- 两份证据目录、各自 `manifest.json` 的摘要与 `check-smoke-evidence.sh` 的输出附在 `release` 环境的审批说明里，供审批人核对同一次 CI 运行的产物。
- 审批人 `<姓名>`，审批日期 `<YYYY-MM-DD>`。
- 审批动作：`release` 环境已配置必需审批人（仓库所有者）。审批前作业不会创建或更新 Release，审批说明按上一条附上证据。
- 遗留问题：`<无或具体条目>`。
