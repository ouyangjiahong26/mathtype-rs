# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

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

WPS 或 Linux 上的文档打开后，双击 MathType 公式没有反应，一个符号都改不了。装上 mathtype-rs，在工具栏点“编辑公式”，桌面编辑器打开选中的公式，改完按 Ctrl+S 写回原位置。Windows 上的 Word 与 WPS、三个系统上的 LibreOffice 还可以双击公式直接进编辑器，Word 要完整模式安装。Linux 版 WPS 没有对象激活机制，入口只有工具栏按钮。

写回的是 MathType 原生格式，对象写 `Equation.DSMT4`，预览图、尺寸与垂直位置按原样保留。编号写的是 MathType 的域，引用写的是指向编号书签的 REF 域。MathType 用户拿到文档照样双击就能改。

### 把 LaTeX 论文转成可编辑的 Word 文档

用 LaTeX 写完论文要交 Word 版，不用先编成 PDF 再找工具转换。mathtype-rs 直接把 LaTeX 源码转成 docx，公式是可编辑的 MathType 对象，编号与交叉引用一并保留。

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

版式按 `school-thesis` 预设或只写差异的 INI 文件排，`\input` 递归展开，预设键与可配置项见 [docs/cli.md](docs/cli.md)。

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
| 本地转换服务 | `mathtype-rs --serve`，临时端口加发现文件与令牌，WPS 加载项与 LibreOffice 扩展经它调用，Word 加载项的公式命令不经它，只在“检查转换服务”时探活 |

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

从 [GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases) 下载对应平台的产物。各平台的安装步骤、卸载与常见问题见[项目主页的安装一节](https://ouyangjiahong26.github.io/mathtype-rs/#install)与各版本 Release 说明的“安装”部分，源文件在 [docs/releases](docs/releases)。下面只列入口。

| 平台 | 产物 | 内容 |
| --- | --- | --- |
| Windows x64 与 ARM64 | `mathtype-rs-<版本>-windows-<架构>-setup.exe`，或同名 `.zip`，解压后运行 `install.ps1` | 编辑器、Word 加载项、OLE 对象服务器、WPS 加载项与 LibreOffice 扩展 |
| Linux amd64 与 arm64 | `mathtype-rs_<版本>_<架构>.deb`，或 `mathtype-rs-<版本>-linux-<架构>.tar.gz`，解压后运行 `apps/wps-addin/install-linux.sh` | 编辑器、WPS 加载项文件、LibreOffice 扩展与转换桥用户单元 |
| macOS Apple Silicon | `mathtype-rs-<版本>-macos-arm64.tar.gz`，步骤见包内 `README.txt` | 编辑器、命令行与 LibreOffice 扩展 |

`<架构>` 在 Windows 取 `x64` 或 `arm64`，在 Linux 取 `amd64` 或 `arm64`。

Windows 推荐在 PowerShell 里一行安装，脚本下载最新发布包，按 `SHA256SUMS` 核对后安装，默认精简模式：

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

精简模式按当前用户安装，不注册 OLE 对象服务器，Word 里不能插入与双击编辑公式。完整模式需要管理员权限，参数经脚本块传入：

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

脚本源码在 [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1)。安装包没有数字签名，手动下载运行时 SmartScreen 会拦一次，处理步骤见项目主页。一行安装的文件由脚本直接下载，不经过浏览器。winget 渠道见 [docs/winget.md](docs/winget.md)。

Linux 用 deb：

```bash
sudo apt install ./mathtype-rs_<版本>_<架构>.deb
mathtype-rs-install-addons   # 为当前用户注册 WPS 加载项与 LibreOffice 扩展
```

从源码检出安装加载项、各宿主的平台差异与常见问题见 [docs/wps-addin-install.md](docs/wps-addin-install.md)、[docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md) 与 [docs/word-addin-install.md](docs/word-addin-install.md)。

### 平台边界

| 事项 | 现状 |
| --- | --- |
| 双击进编辑器 | Windows 上的 Word 与 WPS、三个系统上的 LibreOffice 都可以，Word 要完整模式安装。Linux 版 WPS 没有 COM 与类注册机制，`ole-server` 只在 Windows 运行，双击打不开编辑器，入口是工具栏的“编辑公式”按钮，实测见 [docs/wps-activation-report.md](docs/wps-activation-report.md) |
| 公式插入 | 不关闭文档，也不要求先保存。加载项让转换桥生成单段 docx，再由宿主插入光标处，未保存的内容不受影响 |
| 编号复位、章节断点、交叉引用 | 按磁盘文件改写，写回时短暂关闭重开，要求文档已保存 |
| 图形编辑器 | 需要桌面环境与 OpenGL，Linux 上走 Wayland 或 X11 |
| Windows ARM64 | 安装包要求 Windows 11 ARM64 并支持 x64 模拟。编辑器与转换桥是原生 ARM64，Word 加载项与 OLE 对象服务器保持 x64，由 ARM64EC 的 Office 与 WPS 加载。编辑器用 OpenGL 3.3 及以上，设备驱动不提供时装微软的 OpenGL/OpenCL/Vulkan 兼容包。取舍见 [ADR 0019](docs/adr/0019-arm64-release-artifacts.md) |
| macOS | Word for Mac 不支持 COM 加载项，Word 加载项与 OLE 对象服务器不在 macOS 范围内。WPS for Mac 的 JS 加载项入口未验证，包不带 WPS 加载项。产物未签名与公证，首次运行按 Gatekeeper 提示处理，见包内 `README.txt` |

## 从源码编译

需要 Rust 1.85 及以上，edition 2024。编辑器与命令行：

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

也可以用 `cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs` 装到 PATH。

三个加载项分开构建：Word 加载项与对象服务器要在 Windows 上编译，WPS 加载项是 `apps/wps-addin` 的脚本与功能区文件，LibreOffice 扩展用 `python3 apps/libreoffice-addin/build_oxt.py` 打包。安装包与 deb 由 `ci/release/` 下的三个打包脚本构建。

默认构建不带 MathType 的 Euclid 字母面，预览回退到 Latin Modern Math。需要与 MathType 一致的预览时，运行 `tools/fetch-fonts.sh`（Windows 用 `tools\fetch-fonts.ps1`）从本机 MathType 安装取字体，再以 `euclid-fonts` 特性构建，用 `--font-report` 核对五个字母面的来源。字体目录由 `MATHTYPE_RS_FONT_DIR` 指定，用法见脚本开头。字体不随仓库分发，边界见 [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)。

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## 文档

项目主页、教程与下列文档目前只有中文版。

| 文档 | 内容 |
| --- | --- |
| [项目主页](https://ouyangjiahong26.github.io/mathtype-rs/) | 产品入口、四步写回、能力与证据、安装与平台 |
| [从 LaTeX 到 docx 教程](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | 四阶段教程，站内子路径 |
| [docs/cli.md](docs/cli.md) | 命令行全部参数与示例 |
| [docs/architecture.md](docs/architecture.md) | 设计约束、crate 地图、格式互通、宿主集成、对象存储 |
| 加载项安装文档 | [WPS（Windows）](docs/wps-addin-install.md)、[WPS（Linux）](docs/wps-addin-linux-install.md)、[Word](docs/word-addin-install.md) 的手工安装、验证、卸载与常见问题 |
| [docs/testing.md](docs/testing.md) | 验证命令、外部依赖、CI |
| [docs/releases](docs/releases) | 各版本 Release 说明的源文件 |
| [docs/adr](docs/adr) | 架构决策记录 |
| [docs/templates](docs/templates) | 文档、ADR、注释、提交信息的骨架 |
| [GLOSSARY.md](GLOSSARY.md) | 领域词汇，提到领域概念时以它为准 |
| [AGENTS.md](AGENTS.md) | 协作与写作约定 |

## 贡献指南

协作与写作约定见 [AGENTS.md](AGENTS.md)，issue、PR 与分支规则见 [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md)，验证命令与 CI 见 [docs/testing.md](docs/testing.md)。

## 致谢

字体：

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math)：`mt-render` 随包分发的数学字体，许可原文见 [third-party-licenses](third-party-licenses/README.md)。
- MathType 的 Euclid Math One、Euclid Math Two、Euclid Fraktur 与粗体变体：不放在源码仓库与 crate 源码包里，也不单独分发。发布构建内嵌五个字母面，字体存于私有仓库，来源与范围见 `assets/fonts/mathtype/NOTICE`，边界见 [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)。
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
