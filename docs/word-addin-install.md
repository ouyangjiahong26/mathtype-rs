# Word 加载项安装、验证、卸载

本文面向在 Windows 上使用 Word 的用户，说明如何安装、验证、卸载 `apps/word-addin` 提供的加载项。WPS 加载项的安装方式见 [wps-addin-install.md](wps-addin-install.md)，Linux 宿主见 [wps-addin-linux-install.md](wps-addin-linux-install.md)。

发布安装包会按用户完成下面的注册步骤。本文的手工步骤用于从源码检出安装与验证。

加载项本身是 Word 的 COM 加载项，公式命令在加载项进程内完成，公式编号设置经 `mathtype-rs number` 命令行把整篇文档的公式编号并另存为 `<名>-numbered.docx`。转换桥只用于“检查转换服务”报告状态，Word 的公式命令不依赖它。

内联公式与行间公式插入 MathType 嵌入公式对象，双击激活由 `apps/ole-server` 提供。右编号公式与左编号公式插入 Word 原生公式，编号由 `SEQ` 域生成，不是 MathType 嵌入对象。转为公式把选中的 LaTeX 转成 Word 原生公式，转为 LaTeX 把选中的 Word 原生公式换成 LaTeX 源码。编辑公式、复制公式与格式化公式处理 MathType 嵌入公式对象，批量转换把嵌入公式对象转换为 Office 原生公式并另存为副本。

## 前提

- Windows 上的 Word。
- 已构建加载项：

  ```powershell
  cargo build -p mathtype-word-addin --release
  ```

- 公式对象服务器已注册，双击公式对象要它。在管理员 PowerShell 里运行 `apps\ole-server\install.ps1`，细节见脚本开头的说明与 `apps\ole-server\verify.ps1`。

## 安装

在仓库根目录执行：

```powershell
powershell -ExecutionPolicy Bypass -File apps\word-addin\install.ps1
```

脚本全部写在当前用户下，不需要管理员权限：

- `HKCU\Software\Classes\MathTypeRs.Addin\CLSID`：ProgID 到类标识的映射。
- `HKCU\Software\Classes\CLSID\{8F6C2B41-5A7D-4E93-B0C1-2D4E6F8A9B3C}\InprocServer32`：加载项 DLL 的路径，`ThreadingModel` 为 `Both`。
- `HKCU\Software\Microsoft\Office\Word\Addins\MathTypeRs.Addin`：Word 的加载项清单，`LoadBehavior` 为 3，即启动 Word 时加载并连接。
- `target\release\images\`：把 `apps\wps-addin\images\` 下共用的 PNG 图标存成 32 位 BMP，保留 alpha 通道，透明与抗锯齿像素在功能区上不被填色，供 `getImage` 回调读取。
- 清掉 Word 禁用项列表里本加载项的旧记录，它只会在上一次加载失败后出现。

脚本默认注册 `release` 构建，注册 `debug` 构建时传 `-Configuration debug`。加载项 DLL 不在 `target\<配置>\` 下时脚本停止并提示先构建。

## 转换桥怎么起来

Word 加载项的公式命令在进程内完成，不依赖转换桥。“检查转换服务”报告两件事：公式对象服务器是否注册，转换桥是否在发现文件给出的端口应答。加载项读取 `%APPDATA%\mathtype-rs\bridge.json` 的 `port` 与 `token`，用 `Authorization: Bearer <令牌>` 探活并报出实际端口。文件不存在时退回 `127.0.0.1:8760` 的旧协议。

桥本身这样起来：

- Windows 上安装 WPS 加载项时，安装脚本写入登录自启动项 `MathTypeRsBridge`，位置是 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，登录后以 `--serve 0` 启动桥，见 [wps-addin-install.md](wps-addin-install.md) 的“转换桥怎么起来”一节。只装 Word 加载项时没有这条自启动项，需要时手工运行：

  ```powershell
  mathtype-rs --serve 0
  ```

- 确认桥在应答：点 Word 的“检查转换服务”，弹窗给出发现文件里的实际端口与结果。新桥的 `/health` 要求令牌，用浏览器直接打开只会得到 401，这是预期行为。
- 桥没有运行不影响插入、编辑与转换，只在需要它时重新启动即可。

## 验证

仓库自带 `apps\word-addin\verify.ps1`，一条命令完成构建、注册、驱动一个隐藏的 Word、逐条检查命令、注销。检查内容包括：

- `cargo build -p mathtype-word-addin --release` 成功且没有警告。
- Word 认到 `MathTypeRs.Addin`，`COMAddIns(...).Connect` 为 `true`，功能区标记可读。
- 选中 `\frac{a}{b}` 后“转为公式”在文档里留下一个公式，“转为 LaTeX”把公式换回文档文字。
- 智能切换与导出 PNG 可用。

功能区、对话框与状态栏提示跟随 Windows 显示语言：主语言是中文就显示中文，否则显示英文。加载项在 Word 连接它或向它要功能区标记时选定语言，先发生的那一处生效，之后不再变。格式化对话框里选中的内置样式预设按 id 交给编辑器，所以预设名在英文界面下也认得。

格式化公式的入口是模态对话框，脚本不驱动它。手工确认：打开含公式的文档，选两个公式，执行“格式化公式…”，范围选“选中的公式”、基准选“样式预设”，确认只写选中的两个；再选“全文档”与“新公式偏好”，确认未选中的 Office Math 公式与普通嵌入对象不变。剪贴板基准要用加载项的“复制公式”复制公式，Ctrl+C 的 OLE 对象不带 MTEF 格式。第三方公式服务没有 `GetMtef`，剪贴板基准只支持 mathtype-rs 生成的公式对象。

运行前关闭所有 Word 窗口，脚本发现已有 Word 进程时停止，因为加载项只在 Word 启动时加载。输出 `PASS` 即全部通过，失败时打印卡住的那一步。脚本最后会注销加载项并关闭 Word，失败时也清理。

## 卸载

执行：

```powershell
powershell -ExecutionPolicy Bypass -File apps\word-addin\uninstall.ps1
```

脚本删除安装时写入的三个注册表键，其它加载项与 Word 的设置原样保留。加载项 DLL 与 `images\` 目录不删除，重新安装时复用。卸载后重启 Word，功能区不再出现 `MathType-rs` 选项卡。
