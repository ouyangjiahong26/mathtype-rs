# Linux 上安装、验证、卸载 WPS 加载项

本文面向在 Linux 上使用 WPS 文字的用户，说明如何用脚本安装 `apps/wps-addin` 提供的加载项。实测环境为 Ubuntu 26.04，WPS 文字 12.1.2.29183（x64）。Windows 的安装方式见 [wps-addin-install.md](wps-addin-install.md)。

## 与 Windows 的区别

Debian 包安装后运行 `mathtype-rs-install-addons` 即可完成下面的注册。本文的手工步骤用于从源码检出安装与验证。

Linux 版 WPS 的加载项部署方式和 Windows 有两处硬性差异，脚本已按这两点处理：

- 加载项必须通过 `publish.xml` 里的 `jspluginonline` 条目注册，指向一个本地 HTTP 地址。本机 12.1.2 不读本地目录形式和 `jsplugins.xml`，只认这种形态。安装脚本用 `127.0.0.1:3890` 提供加载项文件。
- 加载项脚本由 `index.html` 里带 `src` 的 `script` 标签引入，WPS 加载 `index.html` 后执行脚本并注册功能区按钮的处理函数。`index.html` 缺少 `src` 时功能区仍然显示，但所有按钮点击无反应，因为没有任何函数被注册。

除这两点外，加载项本身跨平台一致，全部公式能力来自转换桥。

## 前提

- Linux 上的 WPS 文字。本文按 12.1.2.29183 验证。
- 已构建 `mathtype-rs` 可执行文件，默认取 `target/release/mathtype-rs`：

  ```bash
  cargo build -p mathtype-rs --release
  ```

- 需要 `python3`（用于读写 `publish.xml` 与 `authaddin.json`）与 systemd 用户实例，二者在桌面发行版上默认具备。

## 安装

在仓库根目录执行：

```bash
apps/wps-addin/install-linux.sh
```

脚本完成五件事：

1. 把 `ribbon.xml`、`main.js`、`dialog.html`、`images/`、`index.html` 写入 `~/.local/share/Kingsoft/wps/jsaddons/` 下的两个目录：`MathTypeRs_<版本>/` 与 `MathTypeRs_/`。前者是带版本号的目录，后者是 WPS 按加载项名解析的目录。`<版本>` 取仓库根 `Cargo.toml` 的 `[workspace.package] version`。`ribbon.xml` 是按系统语言从 `ribbon.zh-CN.xml` 与 `ribbon.en-US.xml` 里选定的一份：`LC_ALL`、`LC_MESSAGES`、`LANG` 中第一个设了非空值的，主语言是中文就选中文，否则选英文。
2. 把 `serve_addin.py` 复制到 `$XDG_DATA_HOME/mathtype-rs/serve_addin.py`（未设置 `XDG_DATA_HOME` 时为 `~/.local/share/mathtype-rs/serve_addin.py`）。静态服务运行这个脚本，响应一律带 `Cache-Control: no-store`，并把当前版本目录映射到 `MathTypeRs_<版本>/` 前缀。`publish.xml` 的 URL 带这个前缀，升级后 URL 变化，WPS 不会复用旧版本缓存。根路径仍提供同一目录，供下面的健康检查使用。
3. 把版本号、发现文件目录与选定的语言写进两份 `main.js`，让加载项的“检查转换服务”弹窗能报出版本，并读到 `$XDG_DATA_HOME/mathtype-rs/bridge.json`（未设置 `XDG_DATA_HOME` 时为 `~/.local/share/mathtype-rs/bridge.json`）。
4. 在 `publish.xml` 里增加本加载项的 `jspluginonline` 条目，指向 `http://127.0.0.1:3890/MathTypeRs_<版本>/`。其它加载项的条目原样保留。清单已存在但无法解析时脚本停止，不覆盖。
5. 写入并启用两个 systemd 用户单元，开机登录后自动运行，见下面“转换桥怎么起来”：
   - `mathtype-rs-bridge.service`：转换桥，用 `--serve 0` 让系统分配临时端口，再把实际端口与令牌写进发现文件。
   - `mathtype-rs-wps-addin.service`：运行第 2 步复制的脚本，监听 `127.0.0.1:3890`，把 `MathTypeRs_<版本>/` 前缀与根路径都映射到当前版本的加载项目录。

插入公式在打开的文档里进行，不要求保存，也不关闭文档。编号复位段、交叉引用与修改断点仍按磁盘文件改写，要求文档已保存；文档有未保存修改时，这些命令会提示先保存，不会关闭文档或丢弃修改。改写类命令在 WPS 里继续编辑同样会中止并保留 LaTeX 到临时文件。

可选参数：

- `--binary PATH`：指定 `mathtype-rs` 可执行文件，不在默认位置时使用。默认先找发布包布局下的 `mathtype-rs`（与 `apps/` 同级），再找仓库检出的 `target/release/mathtype-rs`。
- `--version VERSION`：覆盖从 `Cargo.toml` 读到的版本。三个来源的优先顺序与 Windows 侧的 `version.ps1` 一致：显式参数、仓库根 `Cargo.toml` 的 `[workspace.package] version`、同目录的 `VERSION` 标记。发布包不带 `Cargo.toml`，打包脚本写入的 `VERSION` 与同包可执行文件版本一致，所以从发布包安装时不必传此参数。

## 转换桥怎么起来

Linux 上的加载项同样不能启动进程，转换桥由 systemd 用户单元常驻：

- `mathtype-rs-bridge.service` 用 `--serve 0` 启动，系统为每个用户分配各自的临时端口。安装脚本 `enable` 它，登录后自动运行。桥把实际端口与随机令牌写进 `$XDG_DATA_HOME/mathtype-rs/bridge.json`，未设置 `XDG_DATA_HOME` 时为 `~/.local/share/mathtype-rs/bridge.json`，加载项读这个文件连接。
- 确认桥在应答：

  ```bash
  systemctl --user status mathtype-rs-bridge
  cat "${XDG_DATA_HOME:-$HOME/.local/share}/mathtype-rs/bridge.json"
  ```

  也可以点加载项的“检查转换服务”，弹窗显示发现文件里的实际地址。新桥的 `/health` 要求 `Authorization: Bearer <令牌>`，用浏览器直接打开只会得到 401，这是预期行为。
- 桥没在运行时先看日志，再手工运行进程排查：

  ```bash
  journalctl --user -u mathtype-rs-bridge
  mathtype-rs --serve 0
  ```

  手工启动的桥同样写发现文件，加载项会读到它。同时运行多个桥时，最后写发现文件的进程生效。
- 加载项的“检查转换服务”在桥不可达时提示这个单元名与上面这条 `systemctl` 命令，与本节一致。
- 卸载脚本停止并删除两个单元，同时删除发现文件，见下面“卸载”。

## 一次性授权

脚本装好后，第一次启动 WPS 时加载项需要用户确认一次。这一步无法由脚本完成，`authaddin.json` 里的授权令牌由 WPS 在界面确认后自己写入，无法伪造。

1. 完全退出 WPS，再重新打开，打开任意文档。
2. 功能区出现 `MathType-rs` 选项卡。若 WPS 弹出加载项信任提示，点确定。
3. 需要时在 WPS 界面里依次打开“工具”、“宏安全性”、“可靠发行商”，勾选“信任对于 wpsjs 项目的访问”。
4. 确认后，`~/.local/share/Kingsoft/wps/jsaddons/authaddin.json` 中 `wps` 下出现 `name` 为 `MathTypeRs` 的条目，`isload` 为 `true`。此后每次启动自动加载。

## 验证

1. 点选项卡“服务”组的“检查转换服务”，弹窗第一行显示 `转换服务正常（http://127.0.0.1:<实际端口>）：ok`，端口来自发现文件，每次启动可能不同。第二行给出加载项版本。当前文档已保存为 `.docx` 时，弹窗在服务结果之后追加文档公式对象检查结果，见“保存文档的数据风险”一节。
2. 转换桥日志出现加载项启动时发出的探活请求，这是脚本执行成功的直接证据：

   ```bash
   journalctl --user -u mathtype-rs-bridge | grep 'src=wps-addin'
   ```

   有 `GET /health?src=wps-addin -> 200` 说明加载项脚本已执行并注册了函数。

## 卸载

从 deb 安装时，先清掉当前用户的注册，再卸载包：

```bash
mathtype-rs-remove-addons
sudo apt remove mathtype-rs
```

从源码检出安装时：

```bash
apps/wps-addin/uninstall-linux.sh
```

脚本停止并删除两个 systemd 用户单元，删除两个安装目录，删除 `publish.xml` 中本加载项的条目，并从 `authaddin.json` 移除本加载项的记录。其它加载项的目录、清单条目和授权记录保持不变。用自定义 `--version` 安装时，卸载要传相同的值。

卸载后重启 WPS，选项卡不再出现。

## 保存文档的数据风险

WPS 的保存与另存会重写整篇文档，可能改写或丢弃其中的 MathType 公式对象。在 Linux 上的 WPS 文字 12.1.2.29183 实测到两种现象：

- 首次保存时，WPS 把内联公式对象重新包装成外层含 `package` 流的复合文件，并把部分 MTEF 上下标模板改写成字面 `^` 与 `_`。此后桥读回的是 `E=mc\^2` 一类文本，编辑器画布显示字面符号。
- 经 WPS 保存过的文档重新打开，做实际修改后再次保存，`word/embeddings/` 下的嵌入数据部件可能全部被移除，`document.xml` 里保留 `<o:OLEObject>` 但缺少 `r:id`，文档里只剩预览图，无法再编辑或转换。同一会话内连续保存多次时实测嵌入数据仍在。

Windows 的 WPS 版本与 Linux 不同，上述行为可能有差异。本文按 12.1.2.29183 的实测结果描述现状，升级 WPS 后要重新确认。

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

### 功能区选项卡出现，但点击任何按钮都没有反应

加载项脚本没有执行。先确认两处：

1. 静态服务可达：

   ```bash
   curl -sI http://127.0.0.1:3890/index.html
   curl -s http://127.0.0.1:3890/index.html
   ```

   第一条应返回 200 与 `Cache-Control: no-store`。第二条应返回含 `<script type='text/javascript' src='js/main.js'></script>` 的 HTML。若 `src` 缺失或写成别的属性，功能区的纯 XML 仍会渲染，但脚本不会被加载，所有按钮点击无反应。重新运行安装脚本即可修正。

2. 加载项脚本执行过。

   ```bash
   journalctl --user -u mathtype-rs-bridge | grep 'src=wps-addin'
   ```

   有 `GET /health?src=wps-addin -> 200` 说明脚本已执行并注册了函数，没有记录说明脚本未执行。此时确认 `authaddin.json` 里本加载项条目的 `isload` 为 `true`，并注意彻底退出 WPS 再启动：前台窗口关闭后 WPS 可能仍有预启动后台进程。实测中功能区和按钮能正常工作的条件只有 `index.html` 带 `src` 这一条，不需要修改 `Office.conf` 里的任何信任设置。

### 保存为 .wps、.doc 后插入公式提示文档无法打开

Linux 加载项把公式写进 OOXML 包，转换桥只能改写未加密的 `.docx`。`.wps`、`.doc` 与加密的 `.docx` 都是 OLE2 复合文档，转换桥会提示文档是二进制格式，并说明另存为 `.docx`。用 WPS 的“另存为”保存成 Word 文档（`.docx`，不要只改扩展名），再执行插入。另存也会重写整篇文档，操作前先按“保存文档的数据风险”一节做备份。编号复位段、交叉引用、编辑公式等文件级命令同样只对 `.docx` 生效。

### 提示“无法连接本地转换服务”

加载项读不到发现文件，或按其中的端口连不上。先按弹窗里的 `systemctl --user status mathtype-rs-bridge` 看单元状态，日志用 `journalctl --user -u mathtype-rs-bridge`。再看 `$XDG_DATA_HOME/mathtype-rs/bridge.json` 是否存在、其中的 `port` 与 `token` 是否可读。发现文件显示 `8760` 之外的端口时，用浏览器直接访问 `/health` 会得到 401，这是令牌检查的结果，不是故障。LibreOffice 加载项也会按需拉起桥，它同样先读发现文件，桥已存在就直接复用，两者可以共用同一个桥。会话中桥重启后旧令牌失效，加载项会重读发现文件并重试一次。

### 双击公式提示“不能启动此对象的源应用程序”

这是 Linux 上的平台限制，不是安装问题。Linux 没有 COM 与 SCM 激活基础设施，`ole-server` 是 Windows 二进制，WPS Linux 对第三方 ProgID 的嵌入对象既不激活也不报错。双击进入编辑器只在 Windows 上成立，实测见 [wps-activation-report.md](wps-activation-report.md) 第 5.2 节。

Linux 上的编辑入口是“编辑与转换”组的“编辑公式”按钮，它经转换桥在桌面编辑器里打开公式，不依赖对象激活。

### 版本升级后选项卡消失或按钮仍指向旧版本

重新运行安装脚本，然后完全退出 WPS 再启动。脚本按当前工作区版本新建目录、重写 `publish.xml` 条目、复制新的静态服务脚本，并把静态服务的目录指到新版本目录。旧版本目录需要手工删除，或用旧版本号运行一次卸载脚本。

1.3.2 及更早的 Linux 安装脚本用 `python3 -m http.server` 提供加载项文件，响应没有 `Cache-Control`，`publish.xml` 的 URL 也固定为 `http://127.0.0.1:3890/`。WPS 内嵌浏览器会长期复用缓存里的旧 `main.js`，升级后即使重启 WPS 仍执行旧版本，按钮报“无法连接本地转换服务 http://127.0.0.1:8760”。新版脚本换成带 `no-store` 的静态服务，并把 URL 改成带版本号前缀的 `http://127.0.0.1:3890/MathTypeRs_<版本>/`。升级后 URL 变化，WPS 不会再复用旧缓存。重新运行一次新版脚本，完全退出 WPS 与预启动后台进程再启动，WPS 会询问一次是否信任新 URL，点确定即可，不需要手工清理缓存。仍然看到旧版本时，先用 `systemctl --user cat mathtype-rs-wps-addin.service` 确认 `ExecStart` 指向 `serve_addin.py` 且带 `--prefix`，再检查 `publish.xml` 里的 URL 是否带当前版本。
