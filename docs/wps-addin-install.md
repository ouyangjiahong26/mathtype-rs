# WPS 加载项安装、验证、卸载

本文面向在 Windows 上使用 WPS 文字的用户，说明如何安装、验证、卸载 `apps/wps-addin` 提供的加载项。实测环境为 Windows 11（版本 10.0.26200），WPS 文字 12.1.0.29670（个人版）。Linux 上的部署方式不同，见 [wps-addin-linux-install.md](wps-addin-linux-install.md)。

Windows 安装包会按主机检测结果自动完成下面的安装。本文的手工步骤用于从源码检出安装与验证。

加载项本身只负责取选区、调用转换桥、把结果放回文档，全部公式能力由本地的转换桥提供。安装脚本把转换桥注册为当前用户的登录自启动项，安装后不需要手工常驻它。

## 前提

- Windows 上的 WPS 文字。本文按 12.1.0.29670 验证，更早的版本未逐一验证。
- 已构建 `mathtype-rs` 可执行文件。安装脚本把它的路径写进登录自启动项，找不到时停止并提示。发布包根目录已带 `mathtype-rs.exe`。从仓库检出安装时先构建：

  ```powershell
  cargo build -p mathtype-rs --release
  ```

  依次查找发布包根目录的 `mathtype-rs.exe` 与仓库的 `target\release\mathtype-rs.exe`，也可以用 `-Binary` 指定。
- 转换桥只绑定回环地址，默认由系统分配临时端口。桥启动后把实际端口与随机令牌写进 `%APPDATA%\mathtype-rs\bridge.json`，加载项读这个文件连接。读不到文件时退回 `http://127.0.0.1:8760` 的旧协议。登录后由自启动项拉起，见下面“转换桥怎么起来”。

- 加载项的公式插入不要求文档已保存，也不关闭文档。编辑、编号复位、交叉引用与修改断点仍用文档的磁盘路径工作，文档要先保存到本地；编号复位会先关闭当前文档，让桥回写，桥返回后再重新打开。编辑公式改为让桥编辑用户数据目录下暂存目录里的一份副本，原文档在整个编辑会话期间保持打开。会话开始时目标公式在文档里被选中作为标记。编辑器里每次按 Ctrl+S，加载项就把该次结果写回原路径，写回时短暂关闭文档、写完后重新打开并重新选中该公式，编辑器保持打开。关闭编辑器只结束会话，不关闭文档。三类命令互相排斥，编辑会话进行中插入公式与编号复位会提示稍候，反之亦然。编号复位段、交叉引用与修改章节断点都要求文档已保存。未保存时提示先保存，保存后仍被标记为未保存时提示另存为 .docx，不提供丢弃修改的选项。插入公式在光标处导入单段 docx，文档保持打开，未保存的内容不受影响；片段获取或导入失败时保留编辑器里的结果到临时 `.tex` 文件，提示里给出路径。编辑公式在开始前确认会话前就未保存的修改，写回前确认会话期间产生的修改，选取消则保留副本、文档保持打开。编辑器里关闭窗口时若选不保存，这次会话按取消处理，原文档与公式对象保持原样，但取消前已经保存过的结果留在文档里。

- 加载项使用的宿主接口以 WPS 加载项 API 参考的《FileSystem 对象成员》为准：`FileSystem.readAsBinaryString`、`FileSystem.readAsString`、`FileSystem.writeAsBinaryString`、`FileSystem.Remove`，临时目录取 `Env.GetTempPath`。发现文件用 `FileSystem.readAsString` 读取，该接口不存在时改用 `readAsBinaryString`。编辑公式时加载项把整篇 docx 读入内存再复制到用户数据目录下的 `mathtype-rs-bridge\` 并写回，文档很大时复制可能失败并提示“无法创建文档副本”。

## 安装

在仓库根目录执行：

```powershell
powershell -ExecutionPolicy Bypass -File apps\wps-addin\install.ps1
```

脚本写入 `%APPDATA%\kingsoft\wps\jsaddons` 下的加载项文件与清单，以及当前用户的一条登录自启动项：

- `MathTypeRs_<版本>\`：加载项目录，含 `ribbon.xml`、`main.js`、`dialog.html`、`images\`、`js\main.js`、`index.html`。`<版本>` 是工作区版本，即仓库根 `Cargo.toml` 中 `[workspace.package] version` 的值。
- `MathTypeRs_\`：WPS 按加载项名解析的目录，内容与上一项相同。
- `jsplugins.xml`：本地部署清单，脚本为 `MathTypeRs` 增加一条 `jsplugin` 条目，原有的其它加载项条目保留。
- `publish.xml`：较新 WPS 版本读取的清单，条目与 `jsplugins.xml` 用同一种 `jsplugin` 元素，`enable` 为 `enable_dev`，`version` 与 `jsplugins.xml` 相同。
- `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 中的 `MathTypeRsBridge`：登录时启动转换桥，值形如 `"<安装目录>\mathtype-rs.exe" --serve 0`。`--serve 0` 让系统分配临时端口，每个用户各有一个桥。

加载项的文字跟随 Windows 界面语言。脚本在 `ribbon.zh-CN.xml` 与 `ribbon.en-US.xml` 之间按界面语言选一份，装成 WPS 只认的 `ribbon.xml`，主语言是中文就选中文，否则选英文。选定的语言同时写进两份 `main.js`，加载项运行时不再切换。系统显示语言改变后要重新运行本脚本。

`images\` 保存功能区按钮图标。WPS 的 `image` 属性只识别内置图标，自定义图标由 `main.js` 的 `GetImage` 返回相对加载项目录的路径。每个按钮一张 32×32 像素的 PNG，同一张图供 large 与 normal 两种按钮尺寸使用。

`install.ps1` 接受 `-AddinName`、`-Version`、`-AddinType`、`-Binary` 四个参数，默认 `MathTypeRs`、工作区版本、`wps`、自动查找的可执行文件。`-Version` 不传时依次读取仓库根 `Cargo.toml` 的 `[workspace.package] version` 与发布包内 `apps\wps-addin\VERSION` 标记，两处都取不到就报错，不回退到内置版本。`-Binary` 不传时按上一节的顺序查找。前两个决定上面两个目录名，`-AddinType` 是清单里的宿主类型，装 WPS 文字加载项时不用改。清单文件已存在但解析失败时脚本会停止并提示，不会覆盖它，以免丢掉其它加载项的条目。

从发布包安装时，在解压目录运行 `apps\wps-addin\install.ps1`，不必传 `-Version`，包内 `VERSION` 给出与同包 `mathtype-rs` 可执行文件一致的版本。

## 转换桥怎么起来

加载项的 JS 跑在 WPS 内嵌浏览器里，不能启动进程，所以转换桥由 Windows 的登录自启动项拉起：

- 自启动项是 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下的 `MathTypeRsBridge`，由安装脚本写入，值指向安装时的 `mathtype-rs.exe` 并带 `--serve 0`。它在当前用户登录时启动，不需要管理员权限。
- 查看自启动项：

  ```powershell
  Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' MathTypeRsBridge
  ```

- 确认桥在应答：点“服务”组的“检查转换服务”。加载项读取 `%APPDATA%\mathtype-rs\bridge.json` 里的端口和令牌，弹窗显示实际地址。直接打开 <http://127.0.0.1:8760/health> 只对旧协议的桥有效。新桥要求 `Authorization: Bearer <令牌>`，没有令牌时返回 401。
- 桥没在运行且自启动项指向正确时，重新登录会让它拉起，也可以手工运行 `mathtype-rs --serve 0` 排查，命令不在 `PATH` 里时用完整路径。手工启动的桥同样写发现文件，加载项会读到它。
- 桥是后台进程，登录后桌面与任务栏都不出现窗口。停止它用下面“停止转换桥”一节的办法。自启动项记的是安装时的绝对路径，移动或改名安装目录后重新运行安装脚本。
- 卸载脚本删除这条自启动项，其它程序的 Run 项不受影响。

### 停止转换桥

在 PowerShell 里结束命令行带 `--serve` 的 `mathtype-rs.exe` 进程：

```powershell
Get-CimInstance Win32_Process -Filter "Name='mathtype-rs.exe'" |
    Where-Object { $_.CommandLine -match '--serve(?:[ =]\d+)?(?:\s|$)' } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
```

结束桥后，`%APPDATA%\mathtype-rs\bridge.json` 可能留在原处。下次启动的桥会原子替换它。卸载脚本会把它删除。

Windows 安装包的卸载程序会先停桥再删除自启动项。`apps\wps-addin\uninstall.ps1` 删除加载项文件与自启动项，但不结束运行中的桥，运行中的桥用上面的命令结束。桥不在运行时不需要处理，下次登录由自启动项重新拉起。

## 验证

刚安装完的会话里还没有东西启动桥，自启动项只在登录时生效。先手工运行一次 `mathtype-rs --serve 0`，或注销后重新登录，下面的步骤才在桥已监听的前提下进行。

1. 退出全部 WPS 进程，重新启动 WPS 文字。
2. WPS 发现新安装或内容有变化的加载项时会弹窗询问，第一次装完后的提示类似“加载项 MathTypeRs 已经被修改，是否继续加载？”，点“确定”。确认一次之后，后续启动不再询问。首次加载时还可能弹出要求安装 VBA 的提示，按“常见问题”里的“WPS 首次加载提示需要 VBA 环境”一节处理。
3. 功能区出现 `MathType-rs` 选项卡，按顺序含“插入公式”“编号”“编辑与转换”“文档”“服务”五组按钮。每个按钮显示图标，悬停时出现说明文字。点“编号”组的“下一章”或“下一节”，加载项关闭文档，由桥在光标段落之后写入一个隐藏复位段，再重新打开文档。更新域后，后续公式从 1 重新编号。
4. 打开 `%APPDATA%\kingsoft\wps\jsaddons\authaddin.json`，`wps` 下 `name` 为 `MathTypeRs` 的条目中 `isload` 为 `true`。这条记录由 WPS 在确认加载后写入，之后每次启动自动加载。
5. 点“服务”组里的“检查转换服务”。弹窗第一行显示 `转换服务正常（http://127.0.0.1:<实际端口>）：ok`，第二行给出加载项版本时，加载项、桥都正常。端口来自 `%APPDATA%\mathtype-rs\bridge.json`，每次启动可能不同。版本由安装脚本写进加载项目录，与清单里的 `version` 一致。当前文档已保存为 `.docx` 时，弹窗在服务结果之后追加文档公式对象检查结果，见“保存文档的数据风险”一节。
6. 注销并重新登录，不运行任何命令，第 5 步的检查仍然报告正常，说明自启动项生效。

仓库自带 `apps\wps-addin\verify.ps1`，自动完成安装、文件与图标检查、自启动项检查、启动 WPS 等待健康探针、卸载。它需要 `-BridgeLog <路径>` 或环境变量 `MATHTYPE_BRIDGE_LOG` 指向转换服务的日志，不传 `-Version` 时按安装脚本的同一规则取工作区版本。检查内容包括两个安装目录中的 `dialog.html`、`images\`、每个按钮引用的图标文件、五个分组的名称与每组按钮数量、两个清单的 `version` 是否等于工作区版本、安装后的 `main.js` 是否写入该版本、Windows 启动说明与发现文件目录、安装后写入且卸载后删除的自启动项，以及加载项是否真的执行了健康探针。输出 `PASS` 即全部通过。运行前先构建 `mathtype-rs`。脚本不启动桥：先按“停止转换桥”一节停掉登录自启动的桥，再带日志启动一个，把路径传给脚本。

  ```powershell
  mathtype-rs --serve 0 2>&1 | Tee-Object -FilePath bridge.log
  ```

  加载项的健康探针带令牌访问发现文件里的端口，日志里同样出现 `src=wps-addin` 行。验证脚本不检查浏览器能否在真实 WPS 内嵌环境里完成带 `Authorization` 的预检，这一项要在 Windows 实机上另行确认。

## 卸载

执行：

```powershell
powershell -ExecutionPolicy Bypass -File apps\wps-addin\uninstall.ps1
```

脚本清理五处：

- `MathTypeRs_<版本>\`、`MathTypeRs_\` 两个目录。`<版本>` 的取法与安装脚本相同，不传 `-Version` 时读工作区版本。
- `jsplugins.xml`、`publish.xml` 中 `name` 为 `MathTypeRs` 的条目。某个清单因此不再有条目时，整个文件被删除。
- `authaddin.json` 中本加载项的条目。
- `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 中的 `MathTypeRsBridge` 自启动项。
- `%APPDATA%\mathtype-rs\bridge.json` 发现文件。

其它加载项的目录、清单条目原样保留。卸载后重启 WPS，选项卡不再出现。

用自定义 `-AddinName` 或 `-Version` 安装时，卸载脚本要传相同的值，否则它找不到要删除的目录、条目。清理按旧工作区版本安装的目录时，也用 `-Version` 传那个旧版本号。

## 保存文档的数据风险

WPS 的保存与另存会重写整篇文档，可能改写或丢弃其中的 MathType 公式对象。在 Linux 上的 WPS 文字 12.1.2.29183 实测到两种现象：

- 首次保存时，WPS 把内联公式对象重新包装成外层含 `package` 流的复合文件，并把部分 MTEF 上下标模板改写成字面 `^` 与 `_`。此后桥读回的是 `E=mc\^2` 一类文本，编辑器画布显示字面符号。
- 经 WPS 保存过的文档重新打开，做实际修改后再次保存，`word/embeddings/` 下的嵌入数据部件可能全部被移除，`document.xml` 里保留 `<o:OLEObject>` 但缺少 `r:id`，文档里只剩预览图，无法再编辑或转换。同一会话内连续保存多次时实测嵌入数据仍在。

Windows 的 WPS 版本与 Linux 不同，上述行为可能有差异。本文按已实测的版本描述现状，升级 WPS 或换平台后要重新确认。

### 规避步骤

- 在 WPS 里保存之前先复制一份备份，备份文件不要在 WPS 里打开或保存。
- 需要继续在 WPS 里反复编辑和保存时，先用“编辑与转换”组的“批量转换…”生成 Office 原生公式副本（文件名带 `-converted` 后缀），在副本上继续编辑。
- 编号复位、章节断点、交叉引用、编辑公式等直接改写磁盘文件的命令与格式化、编号、批量转换，优先在另存出来的副本上执行。

### 检测方式

点“服务”组的“检查转换服务”。弹窗先按原有方式报告转换服务状态与加载项版本，当前文档有磁盘路径且扩展名为 `.docx` 时再追加文档公式对象检查结果：

- 列出公式对象总数，三类问题都为空时报告未发现 WPS 改写或嵌入数据丢失。
- 有对象缺少嵌入数据或缺少数据关系时，列出对象序号并说明只剩预览图。
- 有对象外层含 `package` 流时，列出对象序号并提示继续保存可能丢失嵌入数据。
- MTEF 公式树在含非正体字体字符的行里出现正体字面 `^` 或 `_` 字符节点时，列出疑似被改写的对象序号，全正体文本与带格式文本宏（如 `\text{a_b}`、`\textbf{a_b}`）不列为疑似改写。
- 文档有未保存修改时，追加说明检查的是磁盘上的已保存版本。
- 文档不是 `.docx` 或没有磁盘路径时，只报告转换服务结果。
- 读取文档或检查请求失败时，在服务结果末尾追加失败原因。

对象序号与“编辑公式”等命令使用的公式对象序号一致，从 1 开始。转换桥的这个检查由 `POST /document-health` 提供，请求体是 `.docx` 容器字节，成功返回 `equations`、`missing_embeddings`、`wps_wrapped`、`literal_scripts` 与 `ok` 五个字段。

### 恢复步骤

- 报告缺少嵌入数据时，该文件里的对象已只剩预览图，无法从文件本身恢复，回到保存前的备份或 `-converted.docx` 一类副本继续处理。
- 报告对象已被 WPS 包装但尚未缺少嵌入数据时，立即复制备份，停止在该文件上继续保存，需要继续编辑时改用批量转换生成的副本。
- 报告含字面 `^` 或 `_` 时，在编辑器里核对公式并重新编辑或重新插入。

## 常见问题

### 提示“无法连接本地转换服务”

弹窗内容形如：

```text
无法连接本地转换服务 http://127.0.0.1:<端口>。
自启动项：HKCU 的 Run 键 MathTypeRsBridge，登录时启动转换桥。
查询：Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' MathTypeRsBridge
手工排查：mathtype-rs --serve 0

详细信息：网络错误
```

端口处显示 `8760` 说明没有读到发现文件，加载项正在按旧协议连接。先看 `%APPDATA%\mathtype-rs\bridge.json` 是否存在、其中的 `port` 与 `token` 是否可读，再按“查询”一行看自启动项在不在、值指向哪个可执行文件。没有或路径过期时重新运行安装脚本，或手工运行 `mathtype-rs --serve 0`。新桥的 `/health` 要求 `Authorization: Bearer <令牌>`，用浏览器直接打开只会得到 401，这是预期行为。桥随进程退出而结束，按“转换桥怎么起来”一节的“停止转换桥”结束进程后，下次登录由自启动项重新拉起。

### 检查转换服务报告 401 或“非法令牌”

加载项读到的令牌与桥当前的令牌不一致，通常是桥重启后加载项仍用旧值。加载项在收到 401 时会重读发现文件并重试一次。仍然失败时确认 `%APPDATA%\mathtype-rs\bridge.json` 是最近一次桥启动写的，必要时结束所有带 `--serve` 的 `mathtype-rs.exe` 进程后重新登录。

### 提示“公式未插入”

编辑器里每次按 Ctrl+S，加载项就把最新结果写入当前文档：插入公式时在光标处替换上一次插入的公式，编号上更新域；编辑公式时把副本写回原路径。文档保持打开，未保存的内容不受影响。关闭编辑器时再提交最后结果。片段获取或导入失败时，编辑器里的 LaTeX 写入系统临时目录的 `.tex` 文件，弹窗末尾给出完整路径，文件不会被删除。改写磁盘文件的命令（编号复位、章节断点、交叉引用）仍要求文档已保存。

### 提示“转换服务返回服务器错误”

弹窗形如：

```text
转换服务返回服务器错误（HTTP 500）。

<桥返回的正文>
```

桥在运行，处理请求失败，原因写在正文里。正文含 `os error 32` 时是文档仍被 WPS 占用：编号复位、章节断点与交叉引用都先关闭文档再回写，出现时按正文里的路径确认文档是否被另一个 WPS 窗口或进程打开。编辑公式期间的桥请求只写系统临时目录里的副本，写回原文档由加载项完成，不经过桥。不要用 WPS 的“保存”或“另存”去处理，那会重写整个文档并破坏 MathType 格式。确需在 WPS 里保存时按“保存文档的数据风险”一节的规避步骤先做备份或副本。其它情况按正文里的原因排查。状态码为 4xx 时标题是“转换服务拒绝了请求”，同样带出正文。文档里找不到公式对象这一种 400 例外，见下一节。

### 提示“文档里没有可编辑的公式对象”

弹窗形如：

```text
文档里没有可编辑的公式对象。
刚插入的公式要先在 WPS 里保存文档（Ctrl+S），保存后再试一次。
注意：WPS 保存与另存会重写文档里的 MathType 公式对象，首次保存会包装对象并可能改写上下标，重新打开修改后再次保存可能丢失嵌入数据。保存前请先复制备份，需要继续在 WPS 里编辑时先用“批量转换…”生成 Office 原生公式副本。点“检查转换服务”可检查当前文档的公式对象。
```

WPS 占着打开的文档，编辑公式时桥读写它的一份临时副本，复制公式与转换命令直接读磁盘上的文件。两者都来自磁盘，刚插入的公式在保存之前只存在于 WPS 的内存中，所以都取不到这个对象。保存文档后重试同一操作即可，保存前按“保存文档的数据风险”一节先复制备份，保存后可用“检查转换服务”确认对象状态。转为 LaTeX、导出 PNG、智能切换与复制公式都会命中这条提示，不只是双击编辑。

### 提示“编辑结果无法写回”或“无法关闭文档”

每次保存写回时，加载项要关闭原文档才能把副本写回原路径。写回失败（文件仍被另一个 WPS 窗口占用、磁盘只读等）、无法关闭原文档或无法读取副本时，弹窗里会带出临时副本的完整路径，副本不会被删除，原文档在写回成功之前也不会改动。按提示排除占用后，可以把副本复制到原路径，或者用 WPS 打开副本取回编辑结果。

### WPS 首次加载提示需要 VBA 环境

WPS 12.1 首次加载 MathTypeRs 加载项时，除“是否继续加载”的确认框外，还可能弹出“MathType 加载项必须在 VBA 环境中运行，请先安装 VBA”，对话框带“不再提示”复选框与“查看解决方案”“忽略”两个按钮。加载项是 JS 实现，不依赖 VBA，这条提示来自 WPS 对加载项的通用检查，与加载项功能无关。

勾选“不再提示”后点“忽略”即可，随后功能区出现 `MathType-rs` 选项卡即表示加载成功。同一台机器后续会话不再出现这条提示。

### WPS 个人版提示需要 VBA

WPS 个人版不带 VBA 支持。打开含 MathType 嵌入对象的文档，或装了商业 MathType 的加载项时，WPS 可能提示缺少 VBA 支持、宏被禁用一类的信息。本加载项不依赖宏、VBA、COM 自动化，插入、编辑、转换全部走 JS 加载项、转换桥，忽略该提示即可。
