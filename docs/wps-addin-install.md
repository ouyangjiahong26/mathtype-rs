# WPS 加载项安装、验证、卸载

本文面向在 Windows 上使用 WPS 文字的用户，说明如何安装、验证、卸载 `apps/wps-addin` 提供的加载项。实测环境为 Windows 11（版本 10.0.26200），WPS 文字 12.1.0.29670（个人版）。Linux 上的部署方式不同，见 [wps-activation-report.md](wps-activation-report.md)。

加载项本身只负责取选区、调用转换桥、把结果放回文档，全部公式能力由本地的转换桥提供。因此安装分两步：先启动转换桥，再安装加载项。

## 前提

- Windows 上的 WPS 文字。本文按 12.1.0.29670 验证，更早的版本未逐一验证。
- 转换桥先启动：

  ```powershell
  mathtype-rs --serve 8760
  ```

  桥只绑定 `127.0.0.1:8760`，随进程退出而结束。加载项固定访问这个地址，端口不能改。

  命令不在 `PATH` 里时，用构建产物的完整路径，例如 `target\release\mathtype-rs.exe --serve 8760`。

- 加载项的插入、编辑、编号复位都用文档的磁盘路径工作，文档要先保存到本地。插入公式与编号复位会先关闭当前文档，让桥回写，桥返回后再重新打开。编辑公式改为让桥编辑临时目录里的一份副本，原文档在整个编辑会话期间保持打开。会话开始时目标公式在文档里被选中作为标记。编辑器里每次按 Ctrl+S，加载项就把该次结果写回原路径，写回时短暂关闭文档、写完后重新打开并重新选中该公式，编辑器保持打开。关闭编辑器只结束会话，不关闭文档。三类命令互相排斥，编辑会话进行中插入公式与编号复位会提示稍候，反之亦然。插入公式与编号复位在开始前确认未保存修改，选继续会丢弃这些修改；编辑公式在开始前确认会话前就未保存的修改，写回前确认会话期间产生的修改，选取消则保留副本、文档保持打开。编辑器里关闭窗口时若选不保存，这次会话按取消处理，原文档与公式对象保持原样，但取消前已经保存过的结果留在文档里。

- 加载项使用的宿主接口以 WPS 加载项 API 参考的《FileSystem 对象成员》为准：`FileSystem.readAsBinaryString`、`FileSystem.writeAsBinaryString`、`FileSystem.Remove`，临时目录取 `Env.GetTempPath`。编辑公式时加载项把整篇 docx 读入内存再复制、写回，文档很大时复制可能失败并提示“无法创建文档副本”。

## 安装

在仓库根目录执行：

```powershell
powershell -ExecutionPolicy Bypass -File apps\wps-addin\install.ps1
```

脚本在 `%APPDATA%\kingsoft\wps\jsaddons` 下写入：

- `MathTypeRs_<版本>\`：加载项目录，含 `ribbon.xml`、`main.js`、`images\`、`js\main.js`、`index.html`。`<版本>` 是工作区版本，即仓库根 `Cargo.toml` 中 `[workspace.package] version` 的值。
- `MathTypeRs_\`：WPS 按加载项名解析的目录，内容与上一项相同。
- `jsplugins.xml`：本地部署清单，脚本为 `MathTypeRs` 增加一条 `jsplugin` 条目，原有的其它加载项条目保留。
- `publish.xml`：较新 WPS 版本读取的清单，条目与 `jsplugins.xml` 用同一种 `jsplugin` 元素，`enable` 为 `enable_dev`，`version` 与 `jsplugins.xml` 相同。

`images\` 保存功能区按钮图标。WPS 的 `image` 属性只识别内置图标，自定义图标由 `main.js` 的 `GetImage` 返回相对加载项目录的路径。每个按钮一张 32×32 像素的 PNG，同一张图供 large 与 normal 两种按钮尺寸使用。

`install.ps1` 接受 `-AddinName`、`-Version`、`-AddinType` 三个参数，默认 `MathTypeRs`、工作区版本、`wps`。`-Version` 不传时依次读取仓库根 `Cargo.toml` 的 `[workspace.package] version` 与发布包内 `apps\wps-addin\VERSION` 标记，两处都取不到就报错，不回退到内置版本。前两个决定上面两个目录名，`-AddinType` 是清单里的宿主类型，装 WPS 文字加载项时不用改。清单文件已存在但解析失败时脚本会停止并提示，不会覆盖它，以免丢掉其它加载项的条目。

从发布包安装时，在解压目录运行 `apps\wps-addin\install.ps1`，不必传 `-Version`，包内 `VERSION` 给出与同包 `mathtype-rs` 可执行文件一致的版本。

## 验证

1. 退出全部 WPS 进程，重新启动 WPS 文字。
2. WPS 发现新安装或内容有变化的加载项时会弹窗询问，第一次装完后的提示类似“加载项 MathTypeRs 已经被修改，是否继续加载？”，点“确定”。确认一次之后，后续启动不再询问。
3. 功能区出现 `MathType-rs` 选项卡，按顺序含“插入公式”“编号”“编辑与转换”“文档”“服务”五组按钮。每个按钮显示图标，悬停时出现说明文字。点“编号”组的“下一章”或“下一节”，加载项关闭文档，由桥在光标段落之后写入一个隐藏复位段，再重新打开文档。更新域后，后续公式从 1 重新编号。
4. 打开 `%APPDATA%\kingsoft\wps\jsaddons\authaddin.json`，`wps` 下 `name` 为 `MathTypeRs` 的条目中 `isload` 为 `true`。这条记录由 WPS 在确认加载后写入，之后每次启动自动加载。
5. 点“服务”组里的“检查转换服务”。弹窗第一行显示 `转换服务正常（http://127.0.0.1:8760）：ok`，第二行给出加载项版本时，加载项、桥都正常。版本由安装脚本写进加载项目录，与清单里的 `version` 一致。

仓库自带 `apps\wps-addin\verify.ps1`，自动完成安装、文件与图标检查、启动 WPS 等待健康探针、卸载。它需要 `-BridgeLog <路径>` 或环境变量 `MATHTYPE_BRIDGE_LOG` 指向转换服务的日志，不传 `-Version` 时按安装脚本的同一规则取工作区版本。检查内容包括两个安装目录中的 `images\`、每个按钮引用的图标文件、五个分组的名称与每组按钮数量、两个清单的 `version` 是否等于工作区版本、安装后的 `main.js` 是否写入该版本，以及加载项是否真的执行了健康探针。输出 `PASS` 即全部通过。

## 卸载

执行：

```powershell
powershell -ExecutionPolicy Bypass -File apps\wps-addin\uninstall.ps1
```

脚本清理三处：

- `MathTypeRs_<版本>\`、`MathTypeRs_\` 两个目录。`<版本>` 的取法与安装脚本相同，不传 `-Version` 时读工作区版本。
- `jsplugins.xml`、`publish.xml` 中 `name` 为 `MathTypeRs` 的条目。某个清单因此不再有条目时，整个文件被删除。
- `authaddin.json` 中本加载项的条目。

其它加载项的目录、清单条目原样保留。卸载后重启 WPS，选项卡不再出现。

用自定义 `-AddinName` 或 `-Version` 安装时，卸载脚本要传相同的值，否则它找不到要删除的目录、条目。清理按旧工作区版本安装的目录时，也用 `-Version` 传那个旧版本号。

## 常见问题

### 提示“无法连接本地转换服务”

弹窗内容形如：

```text
无法连接本地转换服务 http://127.0.0.1:8760。
请先运行：mathtype-rs --serve 8760

详细信息：网络错误
```

桥没有在监听这个地址。确认 `mathtype-rs --serve 8760` 正在运行，可以用浏览器打开 <http://127.0.0.1:8760/health>，返回 `ok` 即桥可达。桥随进程退出而结束，重启机器或关闭终端后要重新启动。

### 提示“转换服务返回服务器错误”

弹窗形如：

```text
转换服务返回服务器错误（HTTP 500）。

<桥返回的正文>
```

桥在运行，处理请求失败，原因写在正文里。正文含 `os error 32` 时是文档仍被 WPS 占用：插入公式（[#119](https://jihulab.com/cislunarspace/mathtype-rs/-/issues/119)）与编号复位都先关闭文档再回写，出现时按正文里的路径确认文档是否被另一个 WPS 窗口或进程打开。编辑公式期间的桥请求只写系统临时目录里的副本，写回原文档由加载项完成，不经过桥。不要用 WPS 的“保存”或“另存”去处理，那会重写整个文档并破坏 MathType 格式。其它情况按正文里的原因排查。状态码为 4xx 时标题是“转换服务拒绝了请求”，同样带出正文。

### 提示“编辑结果无法写回”或“无法关闭文档”

每次保存写回时，加载项要关闭原文档才能把副本写回原路径。写回失败（文件仍被另一个 WPS 窗口占用、磁盘只读等）、无法关闭原文档或无法读取副本时，弹窗里会带出临时副本的完整路径，副本不会被删除，原文档在写回成功之前也不会改动。按提示排除占用后，可以把副本复制到原路径，或者用 WPS 打开副本取回编辑结果。

### WPS 个人版提示需要 VBA

WPS 个人版不带 VBA 支持。打开含 MathType 嵌入对象的文档，或装了商业 MathType 的加载项时，WPS 可能提示缺少 VBA 支持、宏被禁用一类的信息。本加载项不依赖宏、VBA、COM 自动化，插入、编辑、转换全部走 JS 加载项、转换桥，忽略该提示即可。
