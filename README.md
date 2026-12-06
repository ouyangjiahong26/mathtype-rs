# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#许可)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## 简介

mathtype-rs 是 MathType 公式的读写工具。它提供桌面编辑器、Word 与 WPS 加载项、LibreOffice 扩展和命令行，公式按 MathType 原生格式写回文档，也能与 LaTeX、MathML、OMML 互转。已有文档里的公式保持可编辑，公式编号与正文交叉引用不因编辑而失效。

## 业务场景

### 在 WPS 或 Linux 里改已有的 MathType 公式

WPS 或 Linux 上的文档打开后，双击 MathType 公式没有反应，一个符号都改不了。装上 mathtype-rs，在工具栏点“编辑公式”，桌面编辑器打开选中的公式，改完按 Ctrl+S 写回原位置。Windows 上的 Word 与 WPS 还可以双击公式直接进编辑器。

写回的是 MathType 原生格式，对象写 `Equation.DSMT4`，预览图、尺寸与垂直位置按原样保留。编号写的是 MathType 的域，引用写的是指向编号书签的 REF 域。MathType 用户拿到文档照样双击就能改。

### 把 LaTeX 论文转成可编辑的 Word 文档

用 LaTeX 写完论文要交 Word 版，不用先编成 PDF 再找工具转换。mathtype-rs 直接把 LaTeX 源码转成 docx，公式是可编辑的 MathType 对象，编号与交叉引用一并保留。

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

`\input` 递归展开，封面、目录、分页与参考文献命令交给 pandoc 前去掉。版式按 `school-thesis` 预设或只写差异的 INI 文件排，章节表格、标题与正文字体字号、页面与页码、行间公式编号、题注与参考文献位置都可配置。

### 其它命令行能力

| 能力 | 命令或入口 |
| --- | --- |
| 单条公式互转 | `mathtype-rs '\frac{a}{b}' --to omml`，目标可取 `latex`、`mathml`、`omml`、`mtef`、`svg`、`png`、`emf`、`eps` |
| 整篇文档批量转换 | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| 公式编号与交叉引用 | `mathtype-rs number doc.docx --style chapter --side right` 与 `mathtype-rs crossref doc.docx --to 2` |
| 章节断点 | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| 重设公式首选项 | `mathtype-rs format-equations doc.docx --preset compact` |
| 导出网页 | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| 剪贴板互通 | `mathtype-rs clip-copy` 与 `mathtype-rs clip-paste` |
| 本地转换服务 | `mathtype-rs --serve`，临时端口加发现文件与令牌，加载项与 LibreOffice 加载项都走它 |

命令的全部参数、默认值、字体设置与 LaTeX 到 docx 的预设键见 [docs/cli.md](docs/cli.md)。

## 编辑器与加载项

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="桌面编辑器" width="430"><br>桌面编辑器</td>
    <td><img src="docs/images/wps-addin.png" alt="WPS 加载项" width="430"><br>WPS 加载项，功能区“MathType-rs”</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="LibreOffice 扩展" width="430"><br>LibreOffice 扩展，“工具”旁的“MathType-rs”菜单</td>
    <td><img src="docs/images/word-addin.png" alt="Word 加载项" width="430"><br>Word 加载项，功能区“MathType-rs”</td>
  </tr>
</table>

截图中的 Microsoft Word、WPS Office 与 LibreOffice 界面及商标归各自权利人所有，仅用于说明加载项在宿主中的位置。

## 安装

从 GitHub Release 下载对应平台的产物：

| 平台 | 文件 | 作用 |
| --- | --- | --- |
| Windows x64 | `mathtype-rs-<版本>-windows-x64-setup.exe` | 一次装好编辑器、Word 加载项、OLE 对象服务器、WPS 加载项与 LibreOffice 扩展 |
| Windows x64 | `mathtype-rs-<版本>-windows-x64.zip` | 免安装，解压后运行 `install.ps1` |
| Windows ARM64 | `mathtype-rs-<版本>-windows-arm64-setup.exe` | 同上，编辑器与转换桥为原生 ARM64 |
| Windows ARM64 | `mathtype-rs-<版本>-windows-arm64.zip` | 同上，免安装 |
| Linux amd64 | `mathtype-rs_<版本>_amd64.deb` | 安装编辑器、WPS 加载项文件、LibreOffice 扩展与转换桥用户单元 |
| Linux amd64 | `mathtype-rs-<版本>-linux-amd64.tar.gz` | 免安装，解压后运行 `apps/wps-addin/install-linux.sh` |
| Linux arm64 | `mathtype-rs_<版本>_arm64.deb` | 同上，编辑器与转换桥为原生 ARM64 |
| Linux arm64 | `mathtype-rs-<版本>-linux-arm64.tar.gz` | 同上，免安装 |
| macOS Apple Silicon | `mathtype-rs-<版本>-macos-arm64.tar.gz` | 免安装，解压后把 `mathtype-rs` 放进 PATH，步骤与 LibreOffice 扩展安装见包内 `README.txt` |

<https://github.com/ouyangjiahong26/mathtype-rs/releases>

Windows ARM64 安装包要求 Windows 11 ARM64 并支持 x64 模拟。包里的编辑器与转换桥是原生 ARM64，Word 加载项与 OLE 对象服务器保持 x64。ARM64 Windows 上的 Office 与 WPS 以 ARM64EC 进程运行，进程内 COM 组件只能加载 x64 或 ARM64EC，纯 ARM64 DLL 无法加载。x64 的 OLE 对象服务器通过进程外 COM 被 ARM64EC 宿主调用。取舍见 [ADR 0019](docs/adr/0019-arm64-release-artifacts.md)。

Windows 安装包启动时选择完整模式或精简模式：

| 模式 | 安装位置 | 权限 | OLE 对象服务器 | Word 内嵌公式 |
| --- | --- | --- | --- | --- |
| 完整 | `%ProgramFiles%\mathtype-rs` | 需要提权 | 机器级注册 | 可插入，可双击编辑 |
| 精简 | `%LOCALAPPDATA%\Programs\mathtype-rs` | 当前用户 | 不注册 | 不可用，安装向导会说明原因 |

静默安装用 `/ALLUSERS` 选完整模式，`/CURRENTUSER` 选精简模式，两者都支持 `/SILENT` 与 `/VERYSILENT`。用户数据在 `%APPDATA%\mathtype-rs`，升级与卸载默认保留。从“应用和功能”卸载，免安装包用 `install.ps1 -Uninstall` 卸载，用 `-Scope Machine` 安装的再加同一参数。

Windows 也可以在 PowerShell 里用一行命令安装。脚本下载最新发布包，按 `SHA256SUMS` 核对后安装：

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

默认装精简模式。完整模式需要管理员权限，参数通过脚本块形式传入：

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

脚本源码在 [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1)。安装包没有数字签名，手动下载后运行会看到“Windows 已保护你的电脑”，选“更多信息”，再选“仍要运行”。一行命令安装的文件由脚本直接下载，不经过浏览器。winget 渠道的清单与提交步骤见 [docs/winget.md](docs/winget.md)。

Linux deb：

```bash
sudo apt install ./mathtype-rs_<版本>_<架构>.deb   # 架构取 amd64 或 arm64
mathtype-rs-install-addons   # 为当前用户注册 WPS 加载项与 LibreOffice 扩展
```

转换桥由 `/usr/lib/systemd/user/mathtype-rs-bridge.service` 在登录后启动。移除前先运行 `mathtype-rs-remove-addons` 清掉用户级注册，再卸载包。

macOS 解压后按包内 `README.txt` 安装：可执行文件放进 `/usr/local/bin`，LibreOffice 扩展用 `unopkg add` 注册，转换桥路径写进用户数据目录的 `install.json`（`XDG_DATA_HOME/mathtype-rs` 或 `~/.local/share/mathtype-rs`）。产物未做代码签名，Gatekeeper 拦下时右键图标选“打开”。

加载项的平台差异与卸载步骤见 [docs/wps-addin-install.md](docs/wps-addin-install.md)、[docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md) 与 [docs/word-addin-install.md](docs/word-addin-install.md)。

### 平台边界

| 事项 | 现状 |
| --- | --- |
| Linux 上双击公式 | 没有 COM 与类注册机制，宿主对第三方对象的双击既不激活也不报错。入口是工具栏的“编辑公式”按钮，实测见 [docs/wps-activation-report.md](docs/wps-activation-report.md) |
| 公式插入 | 不关闭文档，也不要求先保存。加载项让转换桥生成单段 docx，再由宿主插入光标处，未保存的内容不受影响 |
| 编号复位、章节断点、交叉引用 | 按磁盘文件改写，写回时短暂关闭重开，要求文档已保存 |
| 图形编辑器 | 需要桌面环境与 OpenGL，Linux 上走 Wayland 或 X11 |
| Windows ARM64 图形驱动 | 编辑器用 OpenGL 3.3 及以上。设备驱动不提供时，安装微软的 OpenGL/OpenCL/Vulkan 兼容包。模拟运行的 x64 包同样受此限制 |
| Windows ARM64 加载项 | ARM64 Office 与 WPS 以 ARM64EC 进程加载 x64 或 ARM64EC 的进程内组件。ARM64 包提供 x64 加载项与对象服务器，编辑器与转换桥为原生 ARM64 |
| macOS 加载项 | LibreOffice for Mac 可用。WPS for Mac 的 JS 加载项入口未验证，包不带 WPS 加载项。Word for Mac 不支持 COM 加载项，Word 加载项与 OLE 对象服务器不在 macOS 范围内 |
| macOS 代码签名 | 产物未做签名与公证，首次运行按 Gatekeeper 提示处理，见包内 `README.txt` |

## 从源码编译

需要 Rust 1.85 及以上，edition 2024。编辑器：

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

也可以用 `cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs` 装到 PATH。

三个加载项分开构建。Word 加载项与对象服务器要在 Windows 上编译，WPS 加载项是 `apps/wps-addin` 的脚本与功能区文件，LibreOffice 扩展用 `python3 apps/libreoffice-addin/build_oxt.py` 打包。安装包与 deb 由 `ci/release/package-windows.ps1`、`ci/release/package-linux.sh` 与 `ci/release/package-macos.sh` 构建。

默认构建不带 MathType 的 Euclid 字母面，预览会回退到 Latin Modern Math。需要与 MathType 一致的预览时，先从本机 MathType 安装取字体，再以 `euclid-fonts` 特性构建：

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

Windows 用 `tools\fetch-fonts.ps1`。脚本按 SHA-256 核对五个文件，字体装在别处时用 `MATHTYPE_RS_FONT_DIR` 指定目录。`--font-report` 里五个字母面应显示 `source: embedded in the executable`。

没有 MathType 的机器可以装官方试用版：

<https://www.mathtype.com/download/>

按 EULA 2.4，试用到期后字体仍保留在本机，装完再运行脚本即可。字体不随仓库分发，对外分发按 [MathType EULA](third-party-licenses/MathType-EULA-2026.pdf) 处理。

## 文档

| 文档 | 内容 |
| --- | --- |
| [项目主页](https://ouyangjiahong26.github.io/mathtype-rs/) | 产品入口、四步写回、能力与证据、安装与平台 |
| [从 LaTeX 到 docx 教程](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | 四阶段教程，站内子路径 |
| [docs/cli.md](docs/cli.md) | 命令行全部参数与示例 |
| [docs/architecture.md](docs/architecture.md) | 设计约束、crate 地图、格式互通、宿主集成、对象存储 |
| [docs/testing.md](docs/testing.md) | 验证命令、外部依赖与 CI |
| [docs/adr](docs/adr) | 架构决策记录 |
| [docs/templates](docs/templates) | 文档、ADR、注释与提交信息的骨架 |
| [GLOSSARY.md](GLOSSARY.md) | 领域词汇，提到领域概念时以它为准 |
| [AGENTS.md](AGENTS.md) | 协作与写作约定 |

## 贡献指南

提交前先读 [AGENTS.md](AGENTS.md) 与 [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md)。issue 与 PR 按 `.github/ISSUE_TEMPLATE/` 与 `.github/PULL_REQUEST_TEMPLATE.md` 写，AI 标记只加在标题上，提交标题不加。

每个 crate 自带测试，验证命令为 `cargo test -p <crate>`，全工作区用 `cargo test --workspace`。改动加载项时同时跑对应目录的 Python 或 JavaScript 测试，站点改动跑 `bash ci/pages/build.sh` 与 `bash ci/pages/check.sh`。

14 个库 crate 的公开 API 从 1.1.0 起冻结，新增能力走可加性路径，破坏性改动进 2.0.0，规则见 [ADR 0014](docs/adr/0014-public-api-freeze-at-1.1.md)。新增第三方依赖要在提交说明里给出理由。提交标题用逗号、冒号或空格分隔语义，不用破折号，写法见 [docs/templates/commit.md](docs/templates/commit.md)。

## 致谢

字体：

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math)：随 `mt-render` 分发的数学字体，采用 GUST Font License 1.0 与 LPPL 1.3c，原文见 [third-party-licenses](third-party-licenses/README.md)。
- MathType 的 Euclid Math One、Euclid Math Two、Euclid Fraktur 与粗体变体：不放在源码仓库与 crate 源码包里，也不单独分发。字体存于私有仓库，发布构建按 MathType EULA 2.4.2 内嵌五个字母面，协议原文见 [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf)，来源与范围见 `assets/fonts/mathtype/NOTICE`，边界见 [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)。源码构建从本机 MathType 安装或 `MATHTYPE_RS_FONT_DIR` 读取。
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk)：`mt-render` 测试用的汉字子集 `crates/mt-render/tests/data/cjk-subset.otf`，采用 SIL Open Font License 1.1，来源与许可证原文见同目录 `NOTICE`。

依赖：

- [quick-xml](https://github.com/tafia/quick-xml)：`mt-mathml` 与 `mt-omml` 用它解析不可信 XML。
- [cfb](https://github.com/mdsteele/rust-cfb)：`mt-mtef` 用它读写 OLE 复合文件容器。
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser)：从字体文件读字形轮廓与度量。
- [png](https://github.com/image-rs/image-png)：`mt-render` 用它做 PNG 编码。
- [eframe 与 egui](https://github.com/emilk/egui)：桌面编辑器的窗口与即时模式界面。
- [windows-rs](https://github.com/microsoft/windows-rs)：`ole-server` 与 `word-addin` 的 COM 与 OLE 互操作。

## 许可

代码采用 MIT OR Apache-2.0，全文见 [LICENSE-MIT](LICENSE-MIT) 与 [LICENSE-APACHE](LICENSE-APACHE)。原始地址为 <https://opensource.org/license/mit> 与 <https://www.apache.org/licenses/LICENSE-2.0.txt>。

Latin Modern Math 随 `mt-render` 分发，采用 GUST Font License 1.0 与 LPPL 1.3c。两份原文保存在 [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt) 与 [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt)。原始地址为 <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> 与 <https://mirrors.ctan.org/macros/latex/base/lppl.txt>。

MathType 的 Euclid 字体按 MathType for Office Tools EULA 使用。协议原文的 PDF 保存在 [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf)，[同目录纯文本](third-party-licenses/MathType-EULA-2026.txt) 是从该 PDF 提取的检索用副本。原始地址为 <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement>。字体不放在源码仓库与 crate 源码包里，也不单独分发，不得修改。发布构建按 EULA 2.4.2 随二进制内嵌五个字母面，字体存于私有仓库，边界见 [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)。
