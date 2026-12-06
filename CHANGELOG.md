# Changelog

本项目的显著变更记录在此文件中。版本号遵循[语义化版本](https://semver.org/lang/zh-CN/)。发布说明不由本文件生成，按 `docs/releases/README.md` 写在 `docs/releases/<标签>.md`，由发布作业原样上传。

v0.9.0 及之后的 `#NNN` 是 GitHub 编号，v0.8.0 及之前的 `#NNN` 与 `GitLab !NNN` 都是极狐 GitLab 的 issue 与合并请求编号。

## [Unreleased]

### 加载项

- LibreOffice 加载项的“格式化公式…”按选区格式化时，条目名为 `Object 1` 一类的公式对象不再被漏掉，原先对这些公式提示“选区里没有公式对象”。重新打开的文档里新插入的公式、复制粘贴出的副本、撤销编辑后恢复的公式都属于这一类。LibreOffice 给嵌入对象的条目名有 `Obj100` 与 `Object 1` 两种形式，加载项原先只按前一种查找。选中的对象读不到时，提示写明是哪个对象（#193）

### 发布与 CI

- 发布产物增加 macOS Apple Silicon 包 `mathtype-rs-<版本>-macos-arm64.tar.gz`，含编辑器与 LibreOffice 扩展。编辑器剪贴板在 macOS 走 NSPasteboard，多格式读写与 Windows、Linux 一致。新增 `build-macos` 作业，在 macos-15（Apple Silicon，macos-14 镜像已退役）上运行全工作区测试并打包，必需检查从九个增到十个。WPS for Mac 的加载项入口未验证，包不带 WPS 加载项，产物未做代码签名（#188）
- 发布产物增加 Windows 与 Linux 的 ARM64 包，共八个文件。Windows ARM64 包的编辑器与转换桥为原生 ARM64，Word 加载项与 OLE 对象服务器保持 x64，以适配 ARM64EC 的 Office 与 WPS。新增 `build-linux-arm64` 与 `build-windows-arm64` 作业，发布门禁按架构核对冒烟证据（#187）
- Windows 新增一行命令安装。`installer/windows/install-mathtype-rs.ps1` 从 Release 下载安装包，按 `SHA256SUMS` 核对后安装，文件由脚本直接下载，不经过浏览器。脚本随项目站点发布为 `install-mathtype-rs.ps1.txt`，两个 Windows 打包作业对已发布的最新 Release 冒烟这条路径（#196）
- 仓库收进 1.1.0 的 winget 清单，目录结构与 `microsoft/winget-pkgs` 一致，提交步骤见 `docs/winget.md`（#196）

### 文档

- 站点的下载按钮旁说明 SmartScreen 提示怎么过，安装卡片给出一行命令安装的精简模式与完整模式两种写法，README 同步（#196）
- Windows 产物签名不再列入 2.0.0 的退出条件，发布检查单只记录签名状态（#196）

## v1.2.0

1.2.0 把“格式化公式…”补齐到三个加载项。WPS、LibreOffice 与 Word 都能按选中的公式或全文档，以样式预设、剪贴板里的公式或编辑器的新公式偏好为基准统一公式。WPS 的插入改为进程内完成，几百页文档不再保存重开，编辑器右下角显示版本号。Windows 与 LibreOffice 的安装到编辑冒烟在发布前执行，Windows 产物仍未做 Authenticode 签名，签名不列入 2.0.0 的退出条件（#134）。

### 编辑器

- 编辑器右下角常显当前版本号，与 `--version` 的版本号一致，长消息与悬停提示先截断（#114）

### 加载项

- WPS 加载项在插入章节断点、修改章节断点与插入交叉引用前要求先保存，不再提供丢弃修改的选项（#155）
- WPS 插入的右编号与左编号公式按居中制表位排版，编号留在对应边，连续插入时序号递增并带交叉引用书签。内联公式按渲染基线对齐，不再偏高（#156）
- WPS 加载项改为进程内插入公式，不再保存或重开文档，Ctrl+S 即时写入（#162）
- 三个加载项的第 18 条“重设公式首选项…”改为“格式化公式…”。WPS 已支持选中公式或全文档，以及样式预设、剪贴板里的公式、编辑器的新公式偏好三种基准。转换桥的 `/format-equations` 增加 `from`、`only`、`count`、`progid` 参数，命令行增加 `--from`、`--only`（#159）
- LibreOffice 加载项的“格式化公式…”支持选中公式或全文档，以及样式预设、剪贴板里的公式、编辑器的新公式偏好三种基准。选区按对象部件名交给桥，只改与选区相交的对象，桥的 `/format-equations` 新增 `parts` 参数（#161）
- Word 加载项的“格式化公式…”支持选中公式或全文档，以及样式预设、剪贴板里的公式、编辑器的新公式偏好三种基准。功能区原四个预设菜单项合并为一个按钮，原 `FormatEquationsDefault`、`FormatEquationsClassic`、`FormatEquationsCompact`、`FormatEquationsLargePrint` 四个自动化成员并入 `FormatEquations`，按旧名称调用的自动化需要改。选区用临时书签映射到目标序号，结果另存为 `<名>-formatted.docx`，原文档不变（#160）
- 方程对象的自动化接口新增 `GetMtef`，Word 的“复制公式”在复制时把公式流放进 `application/x-mathtype-mtef` 剪贴板格式，供剪贴板基准读取（#160）
- 转换桥的来源白名单加入 `file://`，WPS 在 Windows 上从本地页面加载加载项时可以连上转换桥（#177）
- WPS 的编辑公式流程不再把带 `\\?\` 扩展前缀的暂存路径交给 WPS，Windows 上双击公式可以进入编辑器（#184）

### 公开 API

- `mt-batch` 新增 `FormatScope` 与 `format_equations_with_scope`，原 `format_equations` 保持整篇文档的签名与行为（#159）
- `mt-style-preset` 新增 `builtin`、`resolve`、`factory` 与 `new_equation_preset`，`mt-mtef` 新增 `Parsed::declared_preferences` 与 `CLIPBOARD_FORMAT`，`mt-batch` 新增 `format_targets` 与 `format_target_indices_in_range`（#160）

### 文档

- README 按简介、业务场景、界面、安装与许可重排，补编辑器、WPS、LibreOffice 与 Word 的界面截图。GUST Font License 1.0、LPPL 1.3c 与 MathType EULA 原文收进 `third-party-licenses/`，LPPL 随 `mt-render` 与四个发布包分发（#179）

### 发布与 CI

- 发布环境新增仓库所有者审批。Windows 与 LibreOffice 的安装到编辑冒烟证据、`manifest.json` 摘要与 `check-smoke-evidence.sh` 输出附在审批说明里，未批准不创建 Release（#133）
- Euclid 字体改存私有 GitHub 仓库，CI 与标签发布用只读部署密钥检出，发布构建默认内嵌五个字母面。删除三段 Base64 仓库密钥，ADR 0013 的书面确认截止门禁由 ADR 0018 取代（#175）

### 升级须知

- 工作区 17 个包升到 1.2.0，14 个库 crate 的依赖声明写 `1.2`。本版公开 API 只做可加性变化，1.1.0 的既有写法继续可用。
- Word 的四个自动化成员 `FormatEquationsDefault`、`FormatEquationsClassic`、`FormatEquationsCompact`、`FormatEquationsLargePrint` 合并为 `FormatEquations`。按旧名称调用的外部自动化需要改。
- 选区格式化为了写入临时书签会保存文档。结果另存为 `<名>-formatted.docx`，原文档的公式内容与未选中的对象不变。
- 剪贴板基准需要带 MTEF 与偏好声明的公式。Word 里用“复制公式”，编辑器或 WPS 的复制也可以。第三方公式服务没有 `GetMtef`，不能作为 Word 的剪贴板基准。
- Windows 产物本轮仍未做 Authenticode 签名。下载后按 `SHA256SUMS` 校验，SmartScreen 提示时选“更多信息”，再选“仍要运行”。签名不列入 2.0.0 的退出条件（#134）。
- Euclid 字体按 ADR 0018 处理，发布包内嵌五个字母面，crates.io 源码包不含字体。ADR 0013 的书面确认截止门禁由 ADR 0018 取代。

## v1.1.0

1.1.0 是 crates.io 上第一个 1.x 版本。1.0.0 只发布过 GitHub Release 与标签，从未发布到 crates.io。编辑器统一了工具栏按钮与弹出面板的预览，帮助菜单、剪贴板格式与状态栏按计划调整。转换桥增加调用方令牌与发现文件，三个加载项改读发现文件。14 个库 crate 的公开 API 在这一版收口，并从 1.1.0 起冻结。Windows 产物本轮未做 Authenticode 签名，安装到编辑的宿主冒烟证据留到 1.2.0。

### 编辑器

- 状态栏只保留消息区，样式、字号与颜色入口统一到顶部菜单，消息与悬停描述获得整行宽度（#111）
- 编辑器“剪切与复制”改为单选格式，默认 MathType 数据。旧设置按 MTEF、HTML、LaTeX、PNG 的顺序取第一个选中项（#113）
- 间距与省略号面板的对齐标记与五档空格改为窗口层绘制的示意图标，按钮与弹窗格宽回到普通尺寸，悬停名称不变（#115）
- 帮助菜单的三个条目点击后写入状态栏说明，“怎么输入”改为讲画布键入与面板插入，不再提已移除的 LaTeX 输入行（#112）
- 弹出面板按每个视觉行统一预览墨迹高，宽矩阵与水平省略号按内容加宽格子，墨迹按中线居中，槽位框保持可辨（#106）

### 转换桥

- 转换桥增加调用方令牌与发现文件。启动时生成 32 字节随机令牌，把协议版本、实际端口、令牌、进程号与版本写进用户数据目录的 `bridge.json`，Unix 权限 0600，原子替换。除 `OPTIONS` 预检外所有请求都要带 `Authorization: Bearer <令牌>`，缺失或错误时在读请求体之前返回 401（#129）
- 去掉 `Access-Control-Allow-Origin: *`，按来源回显白名单并写 `Vary: Origin`，默认允许 `null`、`http://127.0.0.1:3890`、`http://localhost:3890`，新增可重复的 `--allow-origin`。校验 `Host` 只接受 `127.0.0.1` 与 `localhost`（#129）
- `--serve` 不带端口或写 0 时改用系统分配的临时端口，每个用户各自一个桥。`--serve 8760` 保留为显式固定端口。路径参数限制在用户主目录、桥暂存目录与 `POST /document/register` 登记的文档内，拒绝符号链接逃逸，越界返回 403。`/format-equations` 只接受内置预设（#129）
- 请求体上限从 4 MiB 提高到 64 MiB，认证、`Content-Length` 校验与 `Transfer-Encoding` 拒绝都在分配缓冲区之前完成（#129）

### 加载项与安装

- WPS 加载项在 `.doc`、`.wps` 与加密的 `.docx` 上执行插入或编号命令时，转换桥提示另存为未加密的 `.docx`，不再返回底层 zip 解压错误（#153）
- LibreOffice、WPS、Word 加载项改为读取发现文件里的端口与令牌，所有请求带 `Authorization`，收到 401 时重读发现文件并重试一次。读不到发现文件时仍回退 8760 旧协议。WPS 在文件级命令前登记当前文档，临时副本放到桥暂存目录（#129）
- WPS 的 Windows 登录自启动项与 Linux systemd 用户单元改用 `--serve 0`。安装脚本把发现文件目录写进 `main.js`。卸载脚本清理 `bridge.json`（#129）

### 公开 API

- 会增长的公开枚举与公开字段结构加 `#[non_exhaustive]`，需要构造的类型补构造器与 `with_` 方法，下游的穷举匹配与结构体字面量要跟着改（#131）
- 四个转换器的写出函数返回 `mt_core::Written<T>`，写出时按字段与路径记录目标格式未携带的信息（#131）
- `mt_mtef::Report` 改用 `mt_core::Report`，`lost` 计数改为损失列表，新增 `losses` 字段与 `lost()` 方法（#131）
- `Palette` 与 `PaletteItem` 的显示名移出 `mt-edit`，改用稳定 ID，界面文本由应用侧语言表提供（#131）
- 转换器的错误类型加 `#[non_exhaustive]` 并实现 `mt_core::ConvertError`，可按类别与输入位置归类（#131）
- 新增 `cargo-semver-checks` 门禁，基线取 crates.io 上最近发布的 0.9.0（#131）

### 发布与 CI

- Windows 安装包与三个可执行文件接入 Authenticode 签名，配置证书时签名，仓库变量 `SIGN_WINDOWS=required` 时缺证书让标签构建失败，发布说明按实际签名状态生成（#134）
- Windows 与 LibreOffice 的安装到编辑冒烟进入发布门禁，证据清单校验日志、截图与产物 SHA256，发布作业在人工核对同一次运行的产物后批准（#133）

### 文档

- 新增从 0.9 到 1.1 的迁移指南与四格式能力表，列出破坏性变更、逐 crate 写法与各属性在 MTEF、LaTeX、MathML、OMML 之间的往返情况，见 `docs/migrations/v0.9-to-1.1.md`（#131）

### 升级须知

- 工作区 17 个包升到 1.1.0，14 个库 crate 的依赖声明从 1.0 改为 1.1。1.0.0 没有发布到 crates.io，注册表上从 0.9.0 直接升到 1.1.0，依赖写 `1.1`。
- `mt-edit` 的 `Template` 与 `PaletteItem` 加了 `#[non_exhaustive]`，`Palette` 与 `PaletteItem` 的显示名移出库 crate，改用稳定 ID。下游的穷举匹配、结构体字面量与界面文案要跟着改，迁移写法见 `docs/migrations/v0.9-to-1.1.md`。
- 四个转换器的写出函数返回 `mt_core::Written<T>`，`mt_mtef::Report` 改用 `mt_core::Report`，`lost` 计数改为 `losses` 列表。`mt_batch::Entry` 与 `mt_html::Output` 增加损失列表字段。
- 转换桥改为令牌认证与发现文件。旧版加载项连新桥会在数据端点收到 401，新版加载项连旧桥会在发现文件缺失时回退 8760。加载项与安装脚本已同步更新。
- Windows 产物本轮仍未做 Authenticode 签名，下载后按 `SHA256SUMS` 校验，SmartScreen 提示时选“更多信息”，再选“仍要运行”。签名的启用与宿主冒烟证据留到 1.2.0（#133、#134）。
- Euclid 字体仍按 ADR 0013 处理，发布包不内嵌，crates.io 源码包不含字体，预览回退 Latin Modern Math。书面确认截止 2026-12-31。

## v1.0.0

1.0.0 发布应用与库 crate。Windows 安装包分完整与精简模式，完整模式注册机器级 OLE，Word 可插入与双击编辑。精简模式按用户安装并说明内嵌公式不可用。加载项按安装位置找编辑器，不再依赖 PATH。Windows 编辑器改用系统剪贴板。Windows 用户数据迁到 `%APPDATA%\mathtype-rs`，MTEF 读写不再静默丢弃颜色、制表位与未来版本记录。项目主页与站内教程上线。Euclid 字体按 ADR 0013 的截止与回退策略处理。

### 编辑器

- 工具栏两行的符号与模板预览按墨迹统一大小并垂直居中，墨迹过小的符号放大到可读高度，宽扁矩阵模板的按钮格按预览需要加宽（#104）
- Windows 用户数据改到 `%APPDATA%\mathtype-rs`，首次启动迁移旧安装目录里的公式库、设置与最近文件，交互卸载默认保留并另给删除选项，静默卸载直接保留（#127）
- 打开含颜色、制表位或未来版本记录的 MathType 对象时状态栏提示。未编辑保存原样写回，编辑后拒绝覆盖并提示另存为副本（#130）
- Windows 编辑器的复制、剪切与粘贴改走系统剪贴板，不再依赖 python3 与 xclip。四种格式与 Linux 一致：MTEF、HTML、LaTeX、PNG（#126）
- Windows 的两个可执行文件改为图形子系统，快捷方式、文档宿主与登录自启动不再弹出控制台窗口。无父控制台时标准输出与标准错误指向 NUL，命令行输出与退出码保持可用（#99）

### 转换

- `\mathrm{...}` 经 OMML 写出时保留正体，Word 与命令行的 LaTeX 往返不再丢 `\mathrm`（#89）

### 加载项

- Windows 安装包把编辑器绝对路径写进 `%APPDATA%\mathtype-rs\install.json`，Word 加载项从自身 DLL 目录找 `mathtype-rs.exe`，LibreOffice 扩展按配置启动转换桥，加载项都不再依赖 PATH（#128）
- Word 加载项的功能区图标改为保留 PNG 的 alpha 通道写出 BMP，透明与抗锯齿像素不再显示成品红方块（#100）
- Word 里插入的内联公式对象按插入点正文磅值排版，载入与保存沿用公式流里的字号（#101）

### 发布与安装

- Windows 安装包新增默认勾选的“创建桌面快捷方式”任务，开始菜单与桌面快捷方式都指向安装目录，卸载时一并清除（#97）
- Windows 安装包分完整模式与精简模式。完整模式提权装到 Program Files，OLE 对象服务器用机器级注册，Word 可插入与双击编辑内嵌公式。精简模式按用户安装，不注册 OLE，安装向导与 Word 插入前都会说明内嵌公式不可用。静默安装用 `/ALLUSERS` 或 `/CURRENTUSER` 选择模式（#125）

### 发布与 CI

- PR 的 CI 改为 bot 批准当前 head 后由 `review-gate` 派发，push 不再启动检查，派发运行结束时写七个必需检查的提交状态（#109）
- 新增项目主页与 404 页，教程迁到 `/tutorial/latex-to-docx/` 子路径，Pages 改为组装 `public/` 后发布，`test` 作业运行站点构建与检查（#116）
- 标签发布缺少字体密钥时准备字体的步骤直接失败，`test` 作业把五个 Euclid 字母面写到仓库根供断言读取，打包后逐个核对内嵌字母面的来源与身份（#132）
- Euclid 字体发布策略：Wiris 书面确认截止 2026-12-31，到期未答复时 1.0 发布包不内嵌字体并按 ADR 0004 运行时加载，crates.io 源码包继续不含字体，已发布 tag 不重写（#136）
- Windows 产物尚未做 Authenticode 签名，下载页保留 SHA256 校验与 SmartScreen 提示，签名列为 1.1 的退出条件（#134）

### 升级须知

- 工作区 17 个包升到 1.0.0，14 个库 crate 的依赖声明从 0.9 改为 1.0。
- `mt_mtef::Report` 新增 `lost` 字段，直接构造 `Report` 的下游代码需要补上这个字段。
- Windows 安装包默认精简模式，完整模式需要提权并选择“为所有用户安装”。按用户安装升级后需重新运行安装包并选择完整模式，才能使用 Word 内嵌公式。
- Euclid 字体发布策略见 ADR 0013。Wiris 书面确认截止 2026-12-31，未答复时发布包不内嵌字体，预览回退 Latin Modern Math。
- 1.0.0 的 Windows 产物尚未做 Authenticode 签名，下载后按 `SHA256SUMS` 校验，SmartScreen 提示时选“更多信息”再选“仍要运行”。

## v0.9.0

工作区 14 个库 crate 与 3 个应用 crate 升到 0.9.0。本轮建立产品标识体系并接入窗口、exe、安装包、加载项与文档，修正 Word“转为公式”把变量标成正体的问题，另新增 Windows 安装包、Linux deb 与 crates.io 发布工作流。库 crate 的公开接口没有变化，见升级须知。

### 标识与文档

- 新增记号、字标与应用图标。记号按 Latin Modern Math 的积分号重画，去掉字面的卷曲端子，外圈深蓝勾边，内芯铺银色渐变。字标取 Noto Sans Bold 转成路径，不依赖查看者安装字体。资产放在 `assets/brand/`，浅色与深色各一份，另有 16 到 256 七个尺寸的 PNG、`icon.ico` 与 1280 × 640 社交预览，来源与许可见 `assets/brand/NOTICE`（#72）
- 编辑器窗口与 Windows exe 换用新图标。exe 由 `apps/mathtype/build.rs` 调 `rc.exe` 嵌入 `icon.ico`，找不到 `rc.exe` 时构建失败，默认图标不会进发布包。Windows 安装包设置 `SetupIconFile`（#72）
- 两套加载项的 19 个按钮图标重画为墨蓝单色线稿，LibreOffice 工具条与 WPS 功能区的外观随之改变，功能不变（#72）
- README 横幅按主题切换浅色与深色两版，教程页内嵌 favicon 并把棕红强调色换成墨蓝。记号构造、色彩角色、实算对比度与生成脚本写在 `docs/brand/`（#72）

### 加载项

- Word 的“转为公式”保留变量斜体。剪贴板载荷里给 `mt_omml` 留作斜体的 run 包一层 `<i>`，正体 run 连同运行属性原样写出，粘贴后变量不再被 Word 补成正体，转回 LaTeX 不再多出 `\mathrm`（#79）
- 撤掉上一版尝试的 `Range.InsertXML` 路径。Word 16.0 在段落内的选区上拒绝任何 XML 片段，该路径每次都静默回退，现在仍用粘贴（#79）
- Word 加载项建图标目录前先清除同名普通文件，修复干净 `target\release` 下保存 BMP 报 GDI+ 一般性错误（#76）

### 发布与安装

- 新增 Windows 安装包与 Linux deb。安装包按宿主检测并注册 Word、WPS、LibreOffice 加载项，deb 带 systemd 用户单元与按用户注册命令。发布作业收集四个产物，`SHA256SUMS` 覆盖全部，发布文件统一 `mathtype-rs` 前缀（#73）
- CI 按平台共享 Cargo 注册表与第三方依赖编译缓存，Euclid 字体密钥拆成三段并在打包前核验。新增 `Publish Crates` 工作流，14 个库 crate 按依赖拓扑顺序发布，稀疏索引断点续发，可逆序 yank（#66）

### 升级须知

- 从 crates.io 安装的 14 个库 crate 升到 0.9.0，依赖声明里的 `mt-*` 版本从 0.8 改为 0.9。
- 库 crate 的公开接口本轮没有变化，应用侧只需跟进依赖版本。

## v0.8.0

工作区 14 个库 crate 与 3 个应用 crate 升到 0.8.0。本轮新增定义间距对话框，并按 MTEF 的 30 项重建间距表，上下标、上下限、分数、根号、定界符、矩阵与重音的布局改为按墨迹边缘定位，另新增修改章节断点的命令行、转换桥与三个加载项入口。`mt_layout::Spacing` 的字段与样式预设的 `[spaces]` 键有破坏性变更，见升级须知。

### 编辑器与桥

- 新增 `modify-break` 子命令：改已有章节断点的章号或节号，或删除断点。两种断点写法都认，改值与删除只作用于目标段落，后面的断点保留原值。转换桥新增 `/modify-break`，按插入点之前最近的断点操作（#199）
- “下一章”“下一节”的插入编号改为取插入点之前最近一个同类断点的值加一，不再按同类断点数量加一，删掉断点后再插入不会与已有值重复（#199）

### 间距表

- 格式菜单新增“定义间距…”对话框，按手册 8.4.5 分组编辑整条公式的间距表，单位支持全尺寸百分比、pt、cm、in、pi，“用于新公式”把当前间距表写进 `new-equation.ini` 并保留勾选状态，写盘失败时回滚并取消勾选，“工厂设置”恢复默认间距表（#202）
- 引擎间距表按 MTEF 的 30 项重建，与流里的 EQN_PREFS 间距数组按下标一一对应，30 项都在读写与样式预设之间桥接。定义间距对话框按 30 项重排，运算符间距、非运算符间距与根号宽度三项只给相对正常值的百分比。上下标、上下限、分数、根号、定界符、矩阵、重音与框线的布局按 ADR 0010 改为墨迹边缘定位，字符宽度、撇号高度与最小间隙进入布局。框线粗细在树中没有可绘制的框节点，只存储与桥接。四个内置预设按新表重写，默认与经典 MathType 取 MathType 7 的出厂值，紧凑与大字号按原比例换算（#205）
- 新增 `spacing-sheet` 子命令与 MR 管线的 `visual:spacing` 作业，同一固定公式按四个预设出图并写出 30 项间距表（#205）

### 加载项

- 三个加载项的命令面增加第 19 条“修改章节断点…”，放在“编号”组“下一节”之后。Word 用自绘对话框填写章号与节号，WPS 用输入提示选择操作与新值，LibreOffice 把断点映射到标题：改值设最近标题的 `ParaIsNumberingRestart` 与 `NumberingStartValue`，删除把标题改成正文文本并保留文字（#199）
- LibreOffice 的标题插入不再单独写 `OutlineLevel`：该属性会清掉前一个标题的 `NumberingStyleName`，使章号从标题上消失。标题样式本身已带大纲级别（#199）

### 升级须知

- 画布默认间距改为 MathType 的出厂值，新建公式以及 MathML、OMML 导入的公式都按新默认排版。已保存的 MTEF 流按流里的值排版。依赖旧间距标定比对画布的测试或截图需要更新（#205）
- 样式预设的 `[spaces]` 键改为 MathType 的项名，旧键导入时报未知键。内置预设已按新键重写，引用旧键的预设文件需要迁移（#205）
- `mt_layout::Spacing` 的旧字段与 `LayoutStyle::cramped` 已删除，改用 30 项 MTEF 字段加 6 项预设专用参数。直接构造或读取这些字段的下游代码需要迁移（#205）
- `mt_layout::constants` 删掉 25 个公开常量，改由 `Spacing` 的字段与预设参数提供。按名字引用这些常量的下游代码需要迁移（#205）
- 从 crates.io 安装的 14 个库 crate 升到 0.8.0，依赖声明里的 `mt-*` 版本从 0.7 改为 0.8。

## v0.7.0

工作区 14 个库 crate 与 3 个应用 crate 升到 0.7.0。本轮加入自定义快捷键页与跨槽位选区，修正 LibreOffice 加载项行内公式的基线对齐。`mt_edit::Editor` 的选区语义有变化，桥的 `/snippet` 多一个参数与一个响应头，见升级须知。

### 编辑器与桥

- 设置对话框新增“自定义快捷键”页，设置菜单加入口。快捷键改由键位表分派：每个命令、面板里的符号、模板都有手写的固定 ID、分类、中文名称、说明、工厂键位、当前键位，面板条目的 ID 不随类型定义变动，文件、编辑、选区、光标移动、视图、缩放、格式与对齐、微调、一次性样式、工具栏导航的既有快捷键在工厂键位下行为不变，菜单里的快捷键提示从表里读取，工厂键位为空的命令分配键位后同样提示。页内可按分类或搜索词筛选，可分配、替换、移除键位，冲突时说明占用者并可取消或覆盖，可恢复当前项或全部工厂键位。剪切、复制、粘贴由平台折成剪贴板事件，键位固定。字符键必须配合 Ctrl 或 Alt。修饰键改为精确匹配，带多余的 Shift 或 Alt 不再触发，只有光标移动、扩选、删除这几个基本键仍容忍多余修饰键。改动写进 `settings.txt` 的 `[shortcuts]` 节，只记录与工厂键位不同的条目，缺节用工厂键位，未知 ID、非法键位、冲突按行号报错（#200）
- 编辑器的选区可以跨槽位。Shift 加上下方向键把光标移到相邻槽位并保留锚点，例如从分子扩到分母，光标回到锚点所在槽位时选区收缩为空，这两条扩选命令列入自定义快捷键页。画布拖动跨过模板边界后选区不再丢失。跨槽位的选区归约到两端所在行的最近公共祖先行，区间覆盖两端，中间的模板整块选中，不会选到半截分式。Shift 加左右方向键的按项扩选与 Ctrl+Shift 加左右方向键的按词扩选在槽位边缘越出槽位，落在所属模板两侧，选区覆盖该模板。删除、剪切、复制、清空、样式、字号、微调、重置微调、替换模板、包裹模板、键入、粘贴都作用在归约后的区间上，样式、字号与微调之后选区保持，每项操作各是一步撤销。高亮按目标行绘制，区间含模板时竖向取排版出的真实高度与深度，只含文本时保持文字行。同一行内选区的语义不变。`mt_edit::Editor` 新增 `selection_target` 与 `extend_vertical`（#201）

### 加载项

- LibreOffice Writer 里的行内公式按预览基线对齐正文。Writer 的 docx 导入器丢掉对象 run 上的 `w:position`，按对象外框顶端放置，预览图下方的留白把公式抬起。`/snippet` 现在用 `X-MathType-Baseline-EMU` 响应头带回预览图下沿到公式基线的距离，加载项导入后按它下移对象。行间公式按独占段落居中放置，不带这种上提（#203）

### 升级须知

- `mt_edit::Editor` 新增 `selection_target` 与 `extend_vertical`，既有方法的行为也随之改变。`selection`、`selected_math`、`delete_selection` 与样式、字号、微调、重置微调、替换模板、包裹模板、键入、粘贴一类操作都按归约后的区间工作。锚点与光标不在同一行时 `selection` 不再返回 `None`，改为返回两端所在行的最近公共祖先行里覆盖两端的区间，区间含模板时整块选中。`extend_left`、`extend_right`、`extend_word_left`、`extend_word_right` 在槽位边缘越出槽位，选区覆盖所属模板。调用这些方法判断或处理选区的下游代码要按跨槽位的情形复核（#201）
- 桥的 `/snippet` 增加 `form=inline|display` 参数，缺省为 `inline`，回包同时带 `X-MathType-Baseline-EMU` 头，给出预览图下沿到公式基线的距离（EMU）。不传 `form` 的调用方行为不变，只是回包多一个头（#203）
- 从 crates.io 安装的 14 个库 crate 升到 0.7.0，依赖声明里的 `mt-*` 版本从 0.6 改为 0.7。

## v0.6.0

工作区 14 个库 crate 与 3 个应用 crate 升到 0.6.0。本轮按 MathType 6.9 手册把编辑器的菜单、面板与工具栏补齐：文件、编辑、格式、视图、样式与大小菜单，九组模板面板与十个符号面板，工具栏尺寸、显隐、键盘焦点与小条，偏好设置与快捷键。另新增 EMF 导出、文档级重设公式首选项、Word 加载项的浏览组。mt-core、mt-layout、mt-edit、mt-mtef 有破坏性变更，见升级须知。

### 编辑器与桥

- 设置菜单取代原“预置”菜单。公式偏好子菜单保留四个内置预设，新增恢复工厂设置、从新公式偏好加载、从文件加载…、保存为新公式偏好与保存到文件…。当前公式偏好与新公式偏好分成两档：选择预设、恢复工厂设置、从文件加载只作用于当前公式，从文件加载勾选“用于新公式”时同时保存为新公式偏好，新建窗口按磁盘上的新公式偏好启动，没有这张文件时按 MathType 工厂表启动，与恢复工厂设置是同一张表。打开 MTEF 流或对象时采纳流里的首选项并按它排版，未改动保存写回同一张表，改动后保存、另存为与剪贴板里的 MTEF 都声明当前公式的首选项（#184）
- 设置对话框新增函数识别、工作区外观与剪切复制三页。函数识别维护键入时识别为函数名的列表，数学样式下键入的字母串按最长命中前缀排成函数样式，显式选过变量等样式后不再自动识别，工厂列表取 LaTeX 写侧认识的 24 个命名运算符。工作区外观可改背景、显式空格、对齐标记、空槽四种颜色与空槽轮廓线宽，只影响画布。剪切与复制可选 MTEF、HTML、LaTeX、PNG 四种剪贴板格式，至少保留一种，全部设置存在公式库所在目录的 `settings.txt`，新公式偏好存在同目录的 `new-equation.ini`（#184）
- 自定义快捷键依赖 #182 的快捷键分派表，拆到 #200，本次不做。工作区的状态栏字符与模板代码、TeX 键入开关与提示信息重显三项在本侧没有对应功能，本次不接入。对象编辑偏好是 Windows 专有的 OLE 行为，Web 与 GIF 偏好本侧没有 GIF 导出，两者不适用（#184）
- 新增 `format-equations` 子命令：按样式预设重设文档里每个嵌入式公式对象的字号、样式与间距。只改写对象复合文件里的 `Equation Native` 流，预览、尺寸、ProgID、文档 XML 与其他部件保持原样，Office Math 公式与不含公式流的嵌入对象不动。公式树不保存颜色与标尺记录，这类记录重写时不写回，逐项结果给出跳过条数。逐项记录失败，有失败时退出码为 1，报告格式与批量转换一致。转换桥新增 `/format-equations?preset=`（#188）
- 模板面板按 MathType 6.9 手册 8.5.8.2 至 8.5.8.10 重排为九组：括号 34 项、分式与根式 9 项、上下标 15 项、求和 5 项、积分 26 项、上下划线 20 项、带标签箭头 27 项、乘积与集合论 20 项、矩阵模板 12 项。原先合在一起的求和与积分拆开，括号与上下划线也各自独立。函数面板的名字并入“三角”分类面板，分类面板另补余切、正割、余割、对数、自然对数与指数。区间括号、bra-ket、开口括号、横括与横方括号、九种带标签箭头、乘积与集合论的交并条目、面积与体积与顺逆时针环积分都补进面板（#173）
- 编辑器新增前置上下标、带标签箭头、缩小分式与八种重音模板：弧、联合状态、左右鱼叉、双头箭头、三种对角删除线。带标签箭头的箭头按标签宽度横向伸展，大压小与小压大的成对箭头按两种字号绘制（#173）
- `palette-sheet` 现在除希腊字母外，还为每个模板条目出一张图，槽位填入样例字母，`templates.txt` 列出面板与模板名。MR 管线的 `visual:palette` 作业产物因此覆盖九个模板面板（#173）
- 上下划线模板的删除线按方向区分：中线删除线、左低右高、左高右低与交叉删除线。TeX 的 `\not` 改为左低右高的斜线（#173）
- 行内斜杠分式与斜线分式分开：面板的“斜杠分式”现在是 `a/b` 的行内形式，“全尺寸斜分式”与“缩小斜分式”是带斜线的堆叠分式。TeX 的 `\tfrac` 读作缩小分式，写回也用 `\tfrac`（#173）
- 文件菜单补齐新建、打开、另存为、打印与最近文件，窗口也接收拖入的公式文件。新建打开一个新的公式窗口，当前公式留在原窗口。打开与最近文件按文件内容识别格式，MathType 对象与 MTEF 流这类二进制文件能直接读回。另存为可选 MathType 对象、MTEF 流、LaTeX、MathML 与 OMML，换格式时文件名后缀跟着换，写完会话就保存回新文件，在文档里打开的公式只写副本，状态栏写出落地的绝对路径。打印把公式排成 PostScript 交给系统打印命令 `lp`，命令失败在状态栏说明。最近文件最多四条，存在公式库所在的用户数据目录，按住 Alt 点击从列表移除（#179）
- 编辑菜单补齐剪切、清空、全选与插入符号对话框，剪切、复制、粘贴都带 Ctrl+X、Ctrl+C、Ctrl+V，平台把它们折成剪贴板事件时同样生效。复制改为只复制选中的内容，没有选区时仍是整个公式，剪切与清空在没有选区时置灰。粘贴改为在插入点插入剪贴板的公式，可以连续粘贴多次，有选区时替换选区。插入符号对话框按字面浏览本机可取到的字符，每页 128 个，点选后按该字符键入时的原子类与所选字面插入（#179）
- 样式菜单按 MathType 6.9 手册 8.3.8 换成十个功能样式：数学、文本、函数、变量、希腊符号、向量矩阵、User 1、User 2、其他、定义，字体名退到“其他样式”对话框。大小菜单按手册 8.3.9 换成七档字号，加其他、更小、更大、恢复原大小与定义。定义对话框一处四页签：字号、样式、其他字号、其他样式。改样式槽带动整篇公式，User 1 与 User 2 随槽重定义走（#181）
- 预置 `[sizes]` 补 symbol、sub-symbol、user1、user2 与 step，`[styles]` 补 user1、user2。User 两档按标准的百分比，旧的四键预置照旧可读（#181）
- 面板插入的希腊字母（小写希腊、大写希腊、统计与三角面板）改按斜体变量面绘制，与手动键入同一字母落到同一字形。大写希腊字母写出 MTEF 时随之改用变量样式（typeface 3），不再走符号面（typeface 6）（#177）
- 新增 `palette-sheet` 子命令：为希腊网格、统计与三角面板的每个希腊字母写一张对照图，同一行内依次是面板条目插入的字符、一个 quad 空格、手动键入的同一字符，另附字体报告。MR 管线的 `visual:palette` 作业运行它并保留产物，本仓库的产品验证方式见 `docs/agents/issue-tracker.md`（#177）
- 窗口底部新增状态栏：左侧显示当前样式、字号与颜色，单击样式与字号打开各自的定义入口，单击颜色直接换色。消息区替代原来的失败消息框，保存、导出、复制、预置与公式库操作的成功提示也走这里，消息过长时单行裁切（#183）
- 指针扫过面板条目或面板按钮时，状态栏消息区显示条目描述，移开后恢复上一条消息（#183）
- 符号面板按 MathType 6.9 手册拆成十个：关系符、间距与省略号、装饰符、运算符、箭头、逻辑符、集合论、杂项、小写希腊、大写希腊，条目逐面板对齐手册 8.5.7 各小节。原先关系符、运算符、逻辑符、集合论混在一个面板，箭头与杂项混在一个面板，大小写希腊合一，装饰符没有独立面板（#172）
- 间距与省略号面板新增对齐标记、零宽空格与 1 磅空格，五个省略号从“箭头与其它符号”移到这个面板。`mt_core::Space` 增加零宽与按磅计宽的变体，宽度解析接受字号（#172）
- 工具条分行改由面板声明：带重音模板的装饰符面板留在符号行，不再因为含模板条目而落到模板行（#172）
- 工具栏面板按钮与分类面板的条目格子放大：条目由 36×30 改为 48×40，空格条目由 72×30 改为 96×40，面板按钮的预览格由 26 改为 34。点击判定区域就是格子本身，符号笔画小，放大后更容易点中。弹窗折行宽度随之由 600 改为 800，长面板仍折三行（#171）
- 工具条空格面板按钮的预览不再叠字：间距条目改成按标签实际宽度分格，原先固定 34 px 的格子放不下 11 px 的“3/18 space”，两个标签互相叠压成乱码（#170）
- 选中一个模板再点模板面板的条目，把选中的模板换成另一种，槽位内容按顺序迁移，一次撤销可退回（#187）
- 粘贴制表符分隔的多行文本时插入矩阵：至少两行、每行至少两列且各行列数一致才判为表格，Word 与 Excel 表格的 HTML 剪贴板不再抢在纯文本前面（#187）
- 新增“格式”菜单：左、中、右三种水平对齐，按行内第一个关系符与小数点分列的两种对齐，顶部、中部、底部三种垂直对齐（顶线、中线或底线落在所在行基线上）。菜单标出当前对齐，水平对齐接 Ctrl+Shift+L、J、R（#190）
- 格式菜单新增“矩阵”子菜单：上方或下方插入行、左侧或右侧插入列、删除行、删除列与修改矩阵，增删以整行整列为单位，光标进入新行或新列的空槽位，一次撤销可退回。修改矩阵对话框给列对齐五档、行数与列数、单元格对齐三档与每条边界的行、列分隔线，分隔线取无、实线、虚线、点线，行列数在字段释放时提交一次。矩阵的整表 `rules` 换成 `cell_align`、`row_lines`、`col_lines`，MTEF 的 v_just 与两组边界样式原样往返，MathML 的 rowlines、columnlines 与逐边界样式互转，OMML 读入按无分隔线处理（#191）
- “格式”菜单补“行内公式”勾选项：勾选表示公式嵌在正文里，取消表示独立成行，切换进入撤销历史，新公式默认行间。放置标记写进 MTEF 头部 equation options 的 bit 0，读回一致。MathML 的 `display` 改由这个标记决定，正文尺寸的行间公式不再错标成 inline。加载项经 LaTeX 的编辑会话保存时保留对象原有的放置标记，在该会话里用菜单切换不会写回对象流。加载项插入的新对象仍按宿主段落放置，写出的对象流为行间，属于本次范围之外（#193）
- 格式菜单新增行距与括号对齐对话框。行距对话框只改光标所在行的值，按本行基线到下一行基线计，画布立即更新，工厂设置清回默认。括号对齐对话框三档，改光标所在或选中的定界符。默认行距与矩阵行间距分别从样式预设的 `line-spacing`、`matrix-row-spacing` 读取，缺省 150%（#192）
- MTEF 读写补齐两项：LINE 记录的 LSPACE 按 1/32 磅原样往返，fence 模板的 template-specific options 按三档括号对齐写读 0、1、2。此前两者读出即丢、写出写死（#192）
- 编辑器的重做接 Ctrl+Y，撤销与重做的菜单提示与快捷键一致（#190）
- 视图菜单按手册 8.3.3、8.3.4 补齐五项。缩放子菜单给出 100%、200%、400%、800%、自定倍率，接 Ctrl+1、Ctrl+2、Ctrl+4、Ctrl+8，画布倍率的范围由 0.50 到 3.00 改为 0.25 到 8.00。显示全部把显式空格画成灰色标记，把对齐点画成红色标记，零宽空格、负数空格也留一个记号。嵌套视图给每个槽位行画灰色凹陷背景。标尺可按 Ctrl+Alt+R 显隐，单位在磅、英寸、厘米、派卡之间切换，刻度随画布倍率缩放（#180）
- 导入的矩阵与粘贴的表格，单元格里现在能放下光标：单元格在树中补出所在行，命中测试与光标才有插入点。此前 `\begin{pmatrix}...\end{pmatrix}` 这类单字符单元格点不进去（#190）
- WPS 打开并保存文档后会把公式对象再包一层 `package` 复合文件，公式流落在内层，原先只看顶层的读取路径找不到它，双击编辑报流头部错误。现在读写路径下钻到公式流实际所在的那一层，回写保留包装形态，超过四层的嵌套拒绝处理，输入不是复合文件时仍按裸流读取（#194）
- 工具栏增加小、中、大三档显示尺寸与符号面板行、模板面板行、分类标签、分类条四个显隐开关。默认中档保持 #171 放大后的格子与按钮尺寸，另两档按同一比例缩放格子、空格格子、面板按钮、间距与弹窗宽度。四个开关各自隐藏对应块，隐藏的块不占工具栏高度，分类标签与分类条互不牵连。面板条目的悬停描述由状态栏显示（#175）
- 内置“默认”样式预设的全号字号从 18 磅改为 12 磅，一级脚本 8.4 磅、二级脚本 6 磅、符号 18 磅，保持原有的 0.7 与 0.5 比例。编辑器启动后的画布、状态栏与 PNG、SVG、EPS 导出随之按 12 磅排版，与插入路径的 12 磅全号一致。其余三个内置预设不变（#196）
- 工具栏补齐键盘焦点路径：F2 或 F5 聚焦符号面板按钮行，F6 聚焦模板面板行，F8 聚焦当前分类条，Ctrl+F10 加 1 到 7 聚焦分类标签。方向键在面板按钮、分类标签、分类条与弹窗格子间移动，分类条换行时上下方向键跨行。Enter 打开弹窗或插入条目，插入后键盘回到公式，Esc 从弹窗逐级回到面板按钮与公式。焦点框用蓝色描边标出。工具栏持有键盘焦点期间公式编辑器不接收键盘输入，鼠标路径不变。三档显示尺寸下都可用，隐藏的条没有可聚焦目标时对应快捷键不动作（#174）
- 工具栏新增小条：在画布上选中内容后，从选区按下拖动到小条释放即追加一条，拖动经过小条时高亮有效目标，点击条目把公式树插入光标处。从选区外按下拖动仍建立新选区。小条条目并入工具栏键盘焦点，F7 聚焦小条，方向键移动，Enter 插入。条目按添加顺序存放在用户数据目录的 `small-bar.txt`，每行一条 LaTeX，载入时无法解析的行跳过并在状态栏报告，文件缺失按空条启动（#176）
- 定义对话框的“样式”页槽下拉框列预置能命名的 16 个字面，双线体、哥特体、花体粗体、等宽都在其中。“其他样式”页与插入符号对话框列全部 27 个字面，其他样式页改成三列网格，矮窗口下全部可见。杂项面板的 ℝ、ℤ、ℂ、ℚ、ℕ、ℑ、ℜ 改为字母加字面插入，与 MathType 保存这些符号的方式一致，面板预览按条目字面画字形。`GLOSSARY.md` 对齐花体、花体粗体、哥特体、哥特体粗体、双线体的名称（#186）
- 导出格式增加 EMF：命令行 `--to emf` 与文件菜单的“导出 EMF”都写出 Windows 增强型图元文件，转换桥的 `/convert` 同样接受 `emf`，按二进制回包。文件菜单的导出沿用当前样式预设与颜色，命令行按 `--size` 排版且固定黑色。图片格式仍然只用于输出，`--from` 不接受。`docs/cli.md` 补各输出格式的用途，写明 WMF 由 EMF 覆盖，GIF、TIFF 由 PNG 覆盖，公式图片文件的读取不做（#185）
- 编辑器补齐键盘导航与选区：Shift 加左右方向键按项扩选，Ctrl+Shift 加左右方向键按词跳转并扩选，Ctrl+Shift+S 与双击选中光标所在槽位，Home 与 End 到槽位首尾。Ctrl 加方向键按画布倍率微调选区，100% 时一步一磅、800% 时一步八分之一磅，偏移存进公式树的 `Styled::nudge`，画布同步平移光标锚点，CHAR、TMPL、PILE、MATRIX 记录上的 nudge 原样往返，格式菜单新增“重置微调”。Ctrl+Shift+A 轮换括号对齐三档。Ctrl+G、Ctrl+B、Ctrl+U、Ctrl+Alt+U 为一次性样式，只作用下一个字符，希腊符号样式与 Ctrl+G 共用字母映射。保存与全选改用精确修饰键匹配，Ctrl+Shift+S 与 Ctrl+Shift+A 不再被吞掉。新增快捷键与工具栏焦点键 F2 到 F9、Ctrl+F10 不冲突（#182）

### 加载项

- Word 功能区新增“浏览”组，按公式、公式编号、章节断点三类列出正文条目，选择条目即跳转并选中，每个菜单带上一个、下一个按文档顺序前后移动，到首尾回绕。公式取 Office Math 与嵌入式公式对象，编号取 `ZEqnNum` 书签并显示文档中的编号文本，断点取本侧复位段落与 MathType 公式节，浏览断点时打开隐藏文字显示。浏览是文档导航界面，不进三个加载项共用的命令面，WPS 与 LibreOffice 本期不提供（#198）
- 三个加载项的命令面增加第 18 条“重设公式首选项…”，放在“文档”组，排在“批量转换…”之前。Word 用功能区菜单列出四个内置样式预设，WPS 用输入提示选择，LibreOffice 用列表对话框选择。命令调用 `format-equations` 的共享实现，结果另存为 `<名>-formatted.docx` 并打开，原文档不变，读不出的对象逐项记入提示（#188）
- Windows 上安装 WPS 加载项后转换桥随登录自启：安装脚本在 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 写入 `MathTypeRsBridge`，值指向安装时的 `mathtype-rs.exe` 并带 `--serve 8760`，卸载脚本删除它。加载项探活失败的提示按安装平台给出启动方式与查询命令：Linux 是 systemd 用户单元 `mathtype-rs-bridge.service` 与 `systemctl --user status`，Windows 是上面这条 Run 项。三个加载项的安装文档各补一节“转换桥怎么起来”，Word 加载项新增安装文档（#195）

### 升级须知

- `mt_core::MathStyle` 增加 `Symbol`、`SubSymbol`、`User1`、`User2`，`mt_core::Styled` 增加 `size`（相对档位的磅值偏移或绝对磅值，单位为 1/32 pt），`mt_core::Char` 增加 `style_ref`（样式引用），`mt_layout::StyleFonts` 增加 `user1`、`user2`。下游对这几个类型穷举匹配或按字段构造的地方要跟着改（#181）
- `mt_core::Space` 增加 `ZeroWidth` 与 `OnePoint`，`mt_core::AccentKind` 增加 `QuadDot`，`mt_edit::Template` 增加 `UnderAccent`。下游对这三个枚举的穷举匹配要补分支。
- `mt_core::Space::em()` 改为 `em(size: f64)`：1 磅空格的宽度取决于全尺寸字号，取宽度的调用方要把字号传进去。`mt_edit::PaletteItem::symbol()` 由 `symbol(ch, class)` 改为 `symbol(ch)`，类别改由 `mt_core::faces::class_of_char` 决定。两处都是公开接口，下游要跟着改（#172）
- `mt_mtef::MtefError` 增加 `NoEquationStream`，下游对该枚举的穷举匹配要补分支。`mt_mtef::ole::read_from_ole` 对复合文件里找不到公式流的结果从 `Ok(None)` 改为 `Err(MtefError::NoEquationStream)`，`Ok(None)` 现在只表示输入不是复合文件，调用方要按裸流读取时落在这个分支（#194）
- `mt_core::Math` 增加 `inline`，下游按字段构造 `Math` 的地方要补这个字段。`mt_mtef` 写出的 equation options 不再固定为 1，`mt_mathml` 写出的 `display` 改由这个字段决定，`mt_core::MathStyle::Text` 在 MathML 根节点上改用 `mstyle` 写出（#193）
- `mt_layout::RowAnchor` 增加 `advances`（每项自身的推进）、`width`、`height`、`depth`。手工构造这个类型的地方要补四个字段；行被对齐点切开时，`advances` 不把列缝算进任何一项（#180）
- `mt_core::Matrix` 移除 `rules`，增加 `cell_align`、`row_lines`、`col_lines`，新增 `mt_core::LineStyle`。`row_lines` 与 `col_lines` 的长度分别为行数加一与列数加一，逐边界取无、实线、虚线、点线。按字段构造 `Matrix` 或读取 `rules` 的地方要跟着改。旧版本在整表有分隔线时把每个边界字节写成 `0xFF`，按两位编码现在读成点线，MathType 读同一字节也是点线；这类旧流需要在修改矩阵对话框里逐边界改回实线（#191）
- `mt_core::Styled` 增加 `nudge`（位置偏移，单位 1/32 pt，纵轴向上，`None` 表示不偏移），`mt_core` 新增 `Nudge`。下游按字段构造 `Styled` 的地方要补这个字段（#182）
- `mt_core::Matrix` 增加 `line_spacings`，`mt_core::Fence` 增加 `align`，新增 `mt_core::FenceAlign`。`mt_layout::Spacing` 增加 `line_spacing` 与 `matrix_row_spacing`，`mt_layout::constants::LINE_STACK_SPACING` 拆成 `LINE_SPACING` 与 `MATRIX_ROW_SPACING`。按字段构造这些类型或引用旧常量的地方要补字段、换常量名。括号的默认对齐由内容居中改为数学轴居中，含定界符的公式预览会有垂直位移。公式树里的 `f64` 行距使 `Math`、`Node` 等类型不再实现 `Eq`，要求 `Eq` 的泛型边界要改（#192）
- `mt_core::Side` 增加 `AtRelation` 与 `AtDecimal`，新增 `mt_core::VerticalAlign`，`mt_core::Matrix` 增加 `stack_align`。下游对 `Side` 穷举匹配的地方要补分支，按字段构造 `Matrix` 的地方要补这个字段。矩阵与行栈的默认垂直落位由数学轴居中改为中线基线，含矩阵或行栈的公式预览会有小幅位移（#190）
- `mt_core::Scripts` 增加 `precedes`（脚本画在基座左侧），`mt_core::Frac` 增加 `small`（槽位按下一档字号排），`mt_core::AccentKind` 增加 `HarpoonRight`、`HarpoonLeft`、`DoubleArrow`、`Arc`、`JointStatus`、`StrikeUp`、`StrikeDown`、`CrossStrike`。按字段构造这几个类型的地方要补字段，对 `AccentKind` 穷举匹配的地方要补分支（#173）
- 新增 `mt_core::Node::LabeledArrow`、`mt_core::LabeledArrow` 与 `mt_core::ArrowKind`。对 `Node` 穷举匹配的地方要补分支（#173）
- `mt_edit::Template` 的 `Sum`、`Product`、`Coproduct`、`Integral`、`DoubleIntegral`、`TripleIntegral`、`ContourIntegral` 换成 `BigOp { operator, limits, sub, sup }`，运算符由新的 `mt_edit::BigOperator` 命名。`Template::SlashFraction` 从带斜线的堆叠分式改为行内 `a/b` 分式。下游对 `Template` 穷举匹配或构造这些变体的地方要跟着改（#173）
- 从 crates.io 安装的 14 个库 crate 升到 0.6.0，依赖声明里的 `mt-*` 版本从 0.5 改为 0.6。

## v0.5.1

工作区 14 个库 crate 与 3 个应用 crate 升到 0.5.1。本轮给 WPS 加载项补上 Linux 上的安装与卸载脚本，修两处编辑器与桥的问题。库 crate 的公开接口没有变化。

### 编辑器与桥

- 插入公式的默认字号改为 12 磅（小四）：`/object`、`/snippet`、`/objectize` 与剪贴板的位图回退共用同一处定义，写出的 MTEF 与预览图按同一张字号表排版（#168）
- 工具条面板按钮弹出的公式网格点开后能显示：开合指令原先只在网格已打开时才传下去，点击没有反应，网格一次都打不开（GitLab !192）

### 加载项

- WPS 加载项新增 Linux 安装与卸载脚本：`install-linux.sh` 把加载项写进 `~/.local/share/Kingsoft/wps/jsaddons/` 下的两个目录，在 `publish.xml` 里加 `jspluginonline` 条目，并用 systemd 用户单元托管转换桥（8760 端口）与加载项文件服务（3890 端口）。`uninstall-linux.sh` 按相反顺序清理。Linux 与 Windows 的两处硬性差异、一次性授权与卸载步骤见 `docs/wps-addin-linux-install.md`（GitLab !191）

### 升级须知

- 公开接口没有变化。从 crates.io 安装的 14 个库 crate 升到 0.5.1，依赖声明写 `mt-* = "0.5"` 的代码不必改。

## v0.5.0

工作区 14 个库 crate 与 3 个应用 crate 升到 0.5.0。本轮把 LibreOffice Writer 接进 mathtype-rs：公式以 MathType 原生对象落盘，双击进编辑器，编号与交叉引用对齐 Word 侧。三个加载项共用一套 17 条的命令面。编辑器界面按 MathType 6.9 手册重做，画布字形全部改经 mt-render 光栅化，另修四处根号与积分号的排版。mt-edit 与 mt-layout 有破坏性变更，见升级须知。

### 编辑器与桥

- 编辑器界面按 MathType 6.9 手册的工具栏图重做：工具栏分两行面板按钮（按钮上画符号字形，按下弹出网格）与分类标签条（选中为海军蓝），灰面板、浮雕按钮、白底画布；顶部只留命令，字体在“样式”、字号在“大小”菜单里调；画布下方不再有状态栏与 LaTeX 输入行，失败以消息框报告（GitLab !177）
- 画布的公式原点固定在左上角，随内容增长向右下延伸，已输入部分不再移动（#154、GitLab !176）
- “大小”菜单新增“公式放大”滑块（只影响画布显示，不改公式字号与导出结果）与恢复按钮（#154、GitLab !176）
- 桥支持 `--serve [port] --idle SECONDS`：空闲到期自动退出，活跃连接（长编辑会话）期间不计时。LibreOffice 加载项按需拉起桥，空闲 15 分钟自动下线，不再要求手动常驻（GitLab !173）
- 桥拉起编辑器时依次尝试自身路径与 PATH 里的 `mathtype-rs`，重新构建或升级删除了旧二进制的桥仍能打开新编辑器（GitLab !173）
- 画布字形全部经 `mt-render` 光栅化，与导出共用同一套字面与度量：Symbol 面的根号、积分号与定界符拼装部件在画布上呈现与导出相同的形状，根号转角方整（#164、GitLab !187）
- 编辑器光标按秒周期闪烁，移动光标重新计时，打字期间保持可见（#164、GitLab !187）
- 新增 LibreOffice Writer 加载项：公式以 LibreOffice Math 对象落盘，菜单插入行内与行间公式，双击对象进编辑器，Ctrl+S 写回文档（#151、GitLab !172）
- LibreOffice 加载项的落盘格式改为 MathType 原生对象（`Equation.DSMT4`，OLE 复合文件加 PNG 替换图），不再是 LibreOffice Math 对象。Word 与 MathType 打开同一文档可直接编辑这些公式。双击公式进入 mathtype-rs 编辑器（ADR 0005，#152、GitLab !174、GitLab !175）
- 桥新增三个端点：`/snippet`（LaTeX 到单段落 docx）、`/object`（LaTeX 到复合文件与替换图）、`/equation-of`（复合文件到 LaTeX）（#152、GitLab !174）
- LibreOffice 加载项新增“转换本文档公式”命令：把文档里所有 LibreOffice Math 公式就地换成 MathType 对象，转换前确认数量，转换不了的留在原处并汇总原因（#155、GitLab !178）
- LibreOffice 加载项支持公式编号与交叉引用：编号公式是行间公式加 Writer 的 `MTEqn` 编号范围字段，放在右制表位上，带与 Word 侧同名的 `ZEqnNum` 书签；编号样式（`plain`、`chapter`、`section`）与起始值由“公式编号设置”存进文档；新增“插入引用”命令，列出带编号的公式并插入引用字段；公式删掉后用“更新”或 F9 重排编号（ADR 0006，#156、GitLab !180）

### 排版与预览

- 单行根号一律取 Symbol 原生根号，横线盖住斜笔平顶与整个被开方，不再用 Fences 部件拼（#158、GitLab !179）
- 根号横线从斜笔平顶左端起画，转角方整（#162、GitLab !185）
- 积分号的侧挂上下限锚定在积分号上下缘，上限不再悬在半高、下限不再低于底端（#159、GitLab !181）
- OMML 写出侧在根号无指数时写出空的 m:deg 元素，LibreOffice 导入不再把被开方读成次数（#163、GitLab !186）

### 加载项

- 命令“显示公式”改名“行间公式”，三个加载项同步。英文 display 与 inline 相对，但中文的“显示”首先是动词，这个命令名会被读成把已有公式展示出来，与“编辑公式”混淆（ADR 0007，#161、GitLab !184）
- 三个加载项共用一套 17 条的命令面（ADR 0007，#157、GitLab !182）：分组、措辞、顺序一致，入口形态随宿主。新增对照测试读三家的标记逐组比对
- LibreOffice 加载项的扩展包改为把脚本装进包内 `python/` 目录，清单声明目录为 framework-script，菜单、工具条与事件绑定改为经包缓存地址（`user:uno_packages`）寻址脚本。此前的根级脚本条目在 LibreOffice 26.2 上注册失败（报“启用时出错”），绑定指向的用户脚本目录也从未指向包内脚本。修复后扩展管理器与 `unopkg add` 都能直接安装。绑定带包文件名，`.oxt` 不能改名后安装，且只能按用户安装（#160、GitLab !183）
- WPS 加载项补“转为公式”与“智能切换”，命令面到 17 条。“转为公式”把选区的 LaTeX 经桥的 `/clipboard/write` 交给宿主粘贴成 Office 原生公式，与 Word 侧同一条路（#157、GitLab !182）
- LibreOffice 加载项新增工具条“MathType-rs”（17 个带图标的按钮，分组之间有分隔线）和同名的工具菜单子菜单。编号改用 Writer 的 `MTEqn` 编号范围字段与 `ZEqnNum` 书签上的引用字段，“公式编号设置”把样式与起始值存进文档的用户定义属性，删改公式后按 F9 重排。“下一章”“下一节”插入空的一级、二级标题。原“插入公式”对话框的编号选项由四条插入命令取代，编号样式与起始值改由“公式编号设置”设置。新增复制公式、转为公式、转为 LaTeX、智能切换、导出 PNG、批量转换、导出网页、检查转换服务。只有本宿主有的“转换本文档公式”与“插入引用”留在菜单末尾（#157、GitLab !182）
- Word 加载项功能区改为 5 组 17 条：补“行间公式”“左编号公式”“编辑公式”“复制公式”“公式编号设置”“检查转换服务”，“插入公式对象”改名“内联公式”，无选区时插入空对象并打开编辑器。“公式编号设置”在 Word 里是一个菜单，四种编号样式各占一项。图标经 `getImage` 回调从 DLL 旁的 `images\` 读取，`install.ps1` 把共用的 PNG 转成透明色为品红的 BMP（#157、GitLab !182）

### 工程

- 转换桥的处理函数收请求值、返回响应值，路由表成一张 const 表，新增 `--print-routes` 以 JSON 输出全部路由。导出网页时非法 `script`、`math` 参数由断开连接改为 400 文本响应（#166、GitLab !188）

### 升级须知

- mt-edit 的 `Palette` 新增公开字段 `short`（工具条按钮上的短标签）。按字段全写构造 `Palette` 字面量的代码需要补上该字段。
- mt-layout 的 `GlyphVariant` 新增公开字段 `top_left`（根号斜笔平顶的左端）。按字段全写构造 `GlyphVariant` 字面量的 `FontMetrics` 实现需要补上该字段，无真实度量时取 `None`，横线改盖整个符号。
- 从 crates.io 安装的 14 个库 crate 升到 0.5.0，依赖声明里的 `mt-*` 版本从 0.4 改为 0.5。

## v0.4.0

工作区 14 个库 crate 与 3 个应用 crate 升到 0.4.0。本轮修三处预览与 MathType 不一致的地方：定界符内侧间距、矩阵行距与 EMF 预览的坐标精度。mt-layout 的 `FontMetrics` 与 `Spacing` 有破坏性变更，见升级须知。

### 排版与预览

- 字符形式的圆括号、方括号与大括号在括号内侧留 MathType 的 0.05 em，新增公开常量 `DELIMITER_SPACE` 与样式预设键 `delimiter-space`（#148、GitLab !170）
- 矩阵行距按 MathType 的 150% 行间隔排版，与 aligned、pile 共用同一规则，高行不再与相邻行叠压（#149、GitLab !168）
- EMF 预览的设备单位从 1 点改为 1/20 点，保住小字号根号的细笔画，宿主看到的物理尺寸不变（#147、GitLab !169）

### 工程

- `ci/README.md` 写明 crates.io 发布与 yank 的步骤（#146、GitLab !167）

### 升级须知

- mt-layout 的 `FontMetrics` 删除带默认实现的 `math_leading`。覆盖了这个方法的 trait 实现需要删掉它，调用它的代码需要另取这个量。
- mt-layout 的 `Spacing` 新增公开字段 `delimiter_space`。按字段全写构造 `Spacing` 字面量的代码需要补上该字段，或改用 `Spacing::default()`。
- `Spacing::KEYS` 在 `fence-kern` 之后多出 `delimiter-space`，其后各项依次后移一位，按位置取值的代码需要重新核对。
- 样式预设的 `[spaces]` 一节新增 `delimiter-space` 键，默认 0.05 em，`compact` 预设取 0.04 em。没有这个键的旧预设文件按默认值排。
- 含字符括号的公式变宽，每对括号约 0.1 em。矩阵行距变大，含矩阵的公式高度与定界符尺寸随之变化，文档里已有的嵌入对象预览图需要重新生成。
- EMF 路径坐标的单位变为 1/20 点，宽度或高度超过 1638 点的图片按更低密度写出。按整点解析 EMF 坐标的代码需要按参考设备换算。
- 从 crates.io 安装的 14 个库 crate 升到 0.4.0，依赖声明里的 `mt-*` 版本从 0.3 改为 0.4。

## v0.3.2

修正 0.3.1 的公开接口变化。`mt-render` 的 `RenderOptions` 恢复 `padding_em` 一个字段，0.3.0 的下游代码可以原样编译。行内预览需要的按轴边距改为新增的 `Padding` 入口，渲染结果不变。0.3.1 在 crates.io 上标为 yank，新解析请用 0.3.2。

### 渲染

- `RenderOptions` 恢复 `padding_em`，新增按轴边距的 `Padding` 与 `image_bounds_with_padding`、`image_metrics_with_padding`、`render_with_padding`、`render_png_with_padding`（#145）

### 升级须知

- 0.3.1 删除 `RenderOptions::padding_em` 的变化已撤回。按 0.3.0 写法构造 `RenderOptions` 的代码在 0.3.2 上无需修改。
- 按 0.3.1 的 `vertical_padding_em` 与 `horizontal_padding_em` 写的代码需要改回 `padding_em`，或改用新的 `Padding` 入口。
- 从 crates.io 安装的 14 个库 crate 升到 0.3.2，0.3.1 已 yank。

## v0.3.1

工作区 14 个库 crate 与 3 个应用 crate 升到 0.3.1。本轮集中修 WPS 加载项的编辑会话与命令链路，补齐编号复位命令，并修正预览里的高根号、短长高定界符与行内边距。mt-render 的 `RenderOptions` 与 mt-numbering 的 `BOOKMARK_PREFIX` 有对外可见的变化，见升级须知。

### 加载项与编辑器

- WPS 功能区改为五个分组并补齐按钮图标（#130、GitLab !150）
- WPS 恢复功能区六个按钮的回调（#137、GitLab !162）
- 编辑公式时标记对象，Ctrl+S 立即写回文档（#134、GitLab !157）
- 编辑公式只改临时副本，会话期间不再关闭文档（#126、GitLab !154）
- 插入公式前复核文档切换与未保存修改（#139、GitLab !160）
- 复制公式请求命中桥的剪贴板路由（#136、GitLab !159）
- 手交会话关闭弹确认，取消不再写回并插入对象（#127、GitLab !151）
- 输入框保留键入内容，空框交出画布快捷键（#138、GitLab !161）
- 加载项版本统一取工作区版本（#133、GitLab !156）

### 文档处理

- 预设版式写 MathType 公式节，编号不再跳号（#129、GitLab !153）
- 版式阶段写入预设正文的默认字体（#132、GitLab !155）
- 编号书签改用 ZEqnNum 并移入 MathType 显示内（#135、GitLab !158）
- 补下一章与下一节编号复位命令（#131、GitLab !149）

### 排版与预览

- 高根号改用 Symbol 面的 U+F0D6 字形（#128、GitLab !152）
- 行内公式预览去掉左右透明边距（#140、GitLab !163）
- 短长高的定界符改用纵向拉伸的基础字形（#141、GitLab !164）

### 升级须知

- mt-render 删除 `RenderOptions` 的 `padding_em` 字段，拆成 `vertical_padding_em` 与 `horizontal_padding_em`。按字段全写构造或读取该字段的代码需要改。
- mt-numbering 的 `BOOKMARK_PREFIX` 从 `_RefMTEq` 改为 `ZEqnNum`，新写的书签名随之变化。旧文档包在域外的书签仍可识别。
- 从 crates.io 安装的 14 个库 crate 升到 0.3.1。
- 以上 `RenderOptions` 的字段变化已在 v0.3.2 撤回，见 v0.3.2 小节。

## v0.3.0

工作区 14 个库 crate 与 3 个应用 crate 升到 0.3.0。本轮补齐 MathType 字形与模板的细节，docx 公式编号改用原生域，命令行与包名改为 mathtype-rs，并接上双平台 Release 流水线。mt-layout 的公开常量与 LayoutStyle 字段有破坏性变更，见升级须知。

### 字形与面

- ∃ 写进符号面并带位置码（#109、GitLab !131）
- `\mid` 写入 Symbol 面 0x7C 位置码（#110、GitLab !132）
- 横括模板写 MathType 的横括字形与字号恢复（#111、GitLab !133）
- 预览与 MTEF 共用一张字号表，积分上下限按 SUB、字形按 SYM 取字号（#112、GitLab !134）
- 双竖线在预览里保留 MathType 的高度下限（#113、GitLab !135）
- 横方括号模板写 Fences 面 U+EC0D 与 U+EC0C（#114、GitLab !136）

### 文档处理

- docx 公式编号改用 MathType 原生域，更新域即重排，mt-numbering 新增 `numbering_field_runs_at` 并公开 `BOOKMARK_PREFIX`（#117、GitLab !143）
- WPS 加载项插入公式前先关闭文档再回写，编辑会话结束后重新打开，避免文件锁冲突（#119、GitLab !140、#124、GitLab !147）

### 界面与文档

- 输入框提交保留行首反斜杠，`\frac` 不再变成 fracab（#122、GitLab !145）
- 编辑器打开公式时输入框不再回显内置样例（#123、GitLab !146）
- 精简 README，架构与用法细节移入 `docs/`（#121、GitLab !141）
- 新增 LaTeX 到 docx 的网页教程并发布到 Pages（#118、GitLab !137）
- 补写 WPS 加载项的安装、验证与卸载说明（#120、GitLab !142）

### 命名与工程

- 命令行与包名从 mathtype 改为 mathtype-rs，补 `--version`（#115、GitLab !138）
- 标签推送接上 validate-release、build-linux、build-windows、release 四段流水线，附件为 Linux amd64 与 Windows x64 压缩包及 SHA256SUMS（#116、GitLab !144）
- 合并方法改为半线性，落后目标分支的 MR 不能合并（GitLab !139）

### 升级须知

- 命令行命令从 `mathtype` 改为 `mathtype-rs`，旧脚本里的命令名需要同步修改。
- mt-layout 删除公开常量 `BIG_OP_SCALE_LIMITS`、`BIG_OP_SCALE_INLINE`、`BIG_OP_SCALE_INTEGRAL`。大运算符的比例改由 `LayoutStyle` 的字段与字号表决定。
- `LayoutStyle` 新增必填字段 `symbol_scale`。按字段全写构造的字面量需要补上该字段，或改用 `Default` 与构造函数。
- 从 crates.io 安装的库 crate 升到 0.3.0。公开删除项只涉及 mt-layout，见上。

## v0.2.1

工作区 14 个库 crate 同步升到 0.2.1。本轮恢复三个 crate 的发布路径并新增 mt-docx-layout：mt-render、mt-html、mt-batch 从 0.1.2 补发，mt-docx-layout 首次发布。MathType 的 Euclid 字体改为运行时加载（ADR 0004），发布包只含 Latin Modern Math，从 crates.io 安装的人设置 `MATHTYPE_RS_FONT_DIR` 后可用同一套字母面。

### 格式互通

- 希腊字母写进希腊面并带位置码，ϕ 与 φ 按字体画出的字形取位置码（#80、#86）
- 符号字符写位置码，Symbol 编码缺位的字符进 MT Extra 面（#81、#94、#99）
- 双竖线定界符用 MathType 的模板与私人字形（#82）
- ≔ 展开成冒号与等号，≽ 写进 Euclid Math Two 面（#100）
- 单上划线不再写成双横线模板（#90）
- 显式空格按 MathType 的虚拟空格码位写出（#95）
- 多行公式的对齐标记按 MathType 的约定读写（#97）

### 文档处理

- 新增 mt-docx-layout：按 INI 预设把 pandoc 产物排成学校样张，章节表格、五级标题、正文版式、页面与页码、题注 SEQ 域、公式编号、参考文献位置（#92）
- mathtype-rs docx 一条命令从 LaTeX 生成带 MathType 对象的 docx（#91）
- 矩阵与 pile 的垂直字段取 MathType 的值，一列矩阵按 pile 写出，pile 每行补齐对齐点（#78、#107）
- 行内公式的预览按基线偏移，OLE 替换的对象同样下移（#64、#67）

### 界面与字形

- 预览按 MathType 的字体表分面，纳入 Fences、Euclid 三族与 Tiger 替身（#63、#70、#71）
- 高定界符与根号改用 Fences 部件拼装，定界符按尺寸变体增长（#73、#75、#84）
- 高定界符按内容高度收拢接缝，部件按字面的左边距落位（#87、#103）
- 汉字按宋体面写出，预览加载 CJK 面，中西文之间留 1/4 em（#74、#76）
- 粗斜体保留倾斜，斜体数字跟随 variable 槽位，大写希腊字母按正体解析（#77、#79、#85）
- 行间积分按行间比例放大，上下限模板与大运算符写出脚本字号记录（#62、#96、#102）

### 修正

- 重音按字形墨迹定位，不再抬高上标，帽线画成两笔细线（#68、#89、#106）
- 上标起点加上基座的斜体校正，高基座的上标抬到基座顶部（#88、#83）
- 标点前不再插入 thin space（#105）
- 多行公式的行距随行内墨迹增高（#104）
- 高左定界符按基础字形的左边距落位（#98）
- 横括按 MathType 的模板与横向字形绘制（#101）

### 工程

- 字符分类表收进 mt_core::faces，MTEF 与标记语言两侧共用（#72）
- Euclid 字体改为运行时加载，mt-render、mt-batch、mt-html 恢复发布（#66，ADR 0004）
- CI 检查跑在合并结果上（#69），预装工具链组件并改用共享缓存卷（#65）
