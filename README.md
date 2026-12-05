# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#许可)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)

## 解决两个问题

### 在 WPS 或 Linux 里改论文，双击 MathType 公式没反应，连一个符号都动不了

装上 mathtype-rs，在文档工具栏点一下就能打开独立编辑器直接改，公式也能与 LaTeX 双向互转。改完按 MathType 原生格式写回原位，公式编号、正文交叉引用都不乱。文档发回去，对方照样能接着改。

- **入口是工具栏按钮。** 选中公式，点“编辑公式”，桌面编辑器打开这条公式，改完按 Ctrl+S 写回原位置。Windows 上的 Word 与 WPS 另有双击公式直接进编辑器的路径。
- **写回的是 MathType 原生格式。** 对象写 `Equation.DSMT4`，预览图、尺寸与垂直位置按原样保留，文档其余部件不动。MathType 用户拿到文档照样双击就能改。
- **编号与交叉引用不乱。** 编号写的是 MathType 的域，引用写的是指向编号书签的 REF 域。改公式只动这条公式本身，更新域后全文重排。
- **公式与 LaTeX 双向互转。** 工具栏上“转为公式”与“转为 LaTeX”两个按钮，加上命令行，编辑器里的同一条公式树既能出 LaTeX 也能出 MathType 对象。

### 用 LaTeX 写完论文要交 Word 版，不用先编成 PDF 再找工具转换

mathtype-rs 能直接把 LaTeX 源码转成 Word 文档。转出的公式就是可编辑的 MathType 对象，编号、交叉引用一并保留。

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

- **一条命令出 docx。** `\input` 递归展开，封面、目录、分页与参考文献命令交给 pandoc 前去掉。
- **公式是可编辑的 MathType 对象。** 文档里的 Office 公式换成 `Equation.DSMT4` 嵌入对象，Word 里双击进 MathType 就能改。
- **版式按预设排。** `school-thesis` 是内置预设，也可以给一个只写差异的 INI 文件：章节表格、标题与正文字体字号、页面与页码、行间公式编号、题注与参考文献位置。
- **编号与交叉引用一并生成。** 行间公式用 MathType 原生编号域，按章或按节编号时带公式节，文档里已带编号书签，可以直接 `crossref` 引用。

## 怎么装

从 GitHub Release 下载对应平台的产物：

| 平台 | 文件 | 作用 |
| --- | --- | --- |
| Windows x64 | `mathtype-rs-<版本>-windows-x64-setup.exe` | 一次装好编辑器、Word 加载项、OLE 对象服务器、WPS 加载项与 LibreOffice 扩展 |
| Windows x64 | `mathtype-rs-<版本>-windows-x64.zip` | 免安装，解压后运行 `install.ps1` |
| Linux amd64 | `mathtype-rs_<版本>_amd64.deb` | 安装编辑器、WPS 加载项文件、LibreOffice 扩展与转换桥用户单元 |
| Linux amd64 | `mathtype-rs-<版本>-linux-amd64.tar.gz` | 免安装，解压后运行 `apps/wps-addin/install-linux.sh` |

<https://github.com/ouyangjiahong26/mathtype-rs/releases>

Windows 安装包启动时选择完整模式或精简模式。完整模式提权装到 `%ProgramFiles%\mathtype-rs`，OLE 对象服务器用机器级注册，Word 可插入与双击编辑内嵌公式。精简模式按用户装到 `%LOCALAPPDATA%\Programs\mathtype-rs`，不需要管理员权限，不注册 OLE，Word 内嵌公式不可用，安装向导会说明原因。静默安装用 `/ALLUSERS` 选完整模式，`/CURRENTUSER` 选精简模式，两者都支持 `/SILENT` 与 `/VERYSILENT`。装完在开始菜单与桌面各有一个快捷方式，桌面项在安装向导的附加任务里默认勾选。它检测 Word、WPS 与 LibreOffice，只配置存在的宿主，检测结果写进安装目录的 `install-log.txt`。安装包还把编辑器绝对路径写进 `%APPDATA%\mathtype-rs\install.json`，Word 加载项从自身 DLL 目录找编辑器，LibreOffice 扩展按这份配置启动转换桥，加载项都不查 PATH。用户数据在 `%APPDATA%\mathtype-rs`，升级与卸载默认保留，交互卸载结束时询问是否删除，静默卸载直接保留。从“应用和功能”卸载，免安装包用 `install.ps1 -Uninstall` 卸载，用 `-Scope Machine` 安装的再加同一参数。

Linux deb：

```bash
sudo apt install ./mathtype-rs_<版本>_amd64.deb
mathtype-rs-install-addons   # 为当前用户注册 WPS 加载项与 LibreOffice 扩展
```

转换桥由 `/usr/lib/systemd/user/mathtype-rs-bridge.service` 在登录后启动。WPS 加载项与 LibreOffice 扩展只能按用户注册，所以 deb 不以 root 身份改写用户目录，注册由上面这条命令完成。移除前先运行 `mathtype-rs-remove-addons` 清掉用户级注册，再卸载包。

发布文件统一用 `mathtype-rs` 前缀：编辑器 `mathtype-rs.exe`，Word 加载项 `mathtype-rs-word-addin.dll`，OLE 对象服务器 `mathtype-rs-ole-server.exe`，LibreOffice 扩展 `mathtype-rs-libreoffice-addin.oxt`。版本化产物按 `mathtype-rs-<版本>-<平台>-<架构>` 命名，Debian 包按 dpkg 约定用 `mathtype-rs_<版本>_amd64.deb`。

从源码构建并手工安装加载项：

```powershell
cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs
cargo build -p mathtype-rs --release
powershell -ExecutionPolicy Bypass -File apps\wps-addin\install.ps1
```

平台上的差异看这三篇：

- [docs/wps-addin-install.md](docs/wps-addin-install.md)：Windows 上的 WPS 加载项
- [docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md)：Linux 上的 WPS 加载项，含与 Windows 的差异
- [docs/word-addin-install.md](docs/word-addin-install.md)：Windows 上的 Word 加载项与公式对象服务器

### 从源码构建完整预览

默认构建不带 MathType 的 Euclid 字母面，预览会回退到 Latin Modern Math，花体与双线体与 MathType 有差异。字体不随仓库分发，需要本机已有 MathType 安装。一条命令把五个文件取到被忽略的构建目录：

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

Windows：

```powershell
powershell -ExecutionPolicy Bypass -File tools\fetch-fonts.ps1
cargo build --release -p mathtype-rs --features euclid-fonts
target\release\mathtype-rs.exe --font-report
```

脚本在常见安装位置找 MathType，复制 `eumat1`、`eumat1b`、`eumat2`、`eufrak`、`eufrakb` 五个文件，并按 SHA-256 核对版本。找不到时打印安装指引。字体装在别处时用 `MATHTYPE_RS_FONT_DIR` 指定目录：

```bash
MATHTYPE_RS_FONT_DIR="/path/to/MathType/Fonts/TrueType" tools/fetch-fonts.sh
```

没有 MathType 的机器可以装官方试用版：

<https://www.mathtype.com/download/>

按 EULA 2.4，试用到期后字体仍保留在本机，装完再运行脚本即可。`--font-report` 里五个字母面应显示 `source: embedded in the executable`。字体目录在 `.gitignore` 里，不会被提交。构建产物携带字体，对外分发时按 EULA 2.4.2 处理，不得单独再分发字体文件。

三个加载项也可以从源码构建：Word 加载项与对象服务器要在 Windows 上编译，WPS 加载项是 `apps/wps-addin` 的脚本与功能区文件，LibreOffice 扩展用 `python3 apps/libreoffice-addin/build_oxt.py` 打包。安装包与 deb 由 `ci/release/package-windows.ps1` 与 `ci/release/package-linux.sh` 构建。

## 还能做什么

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
| 桌面编辑器 | 不给参数直接启动，面板驱动的所见即所得编辑 |

命令的全部参数、默认值、字体设置与 LaTeX 到 docx 的预设键见 [docs/cli.md](docs/cli.md)。

## 平台边界

- **Linux 上双击公式进不了编辑器。** Linux 没有 COM 与类注册机制，宿主对第三方对象的双击既不激活也不报错。Linux 上的入口是工具栏的“编辑公式”按钮，实测见 [docs/wps-activation-report.md](docs/wps-activation-report.md)。
- **写回时文档会短暂关闭重开。** Linux 上加载项让转换桥直接改磁盘上的副本，不调用宿主的保存，这样宿主不会重写整篇文档。代价是每次保存时文档关闭再打开。
- **插入前要求文档已保存。** 插入公式、编号复位段、交叉引用与修改断点都会关闭文档再写回，未保存的修改只存在于 WPS 内存里。加载项遇到未保存修改时提示先保存，不提供丢弃修改的选项。插入过程中在 WPS 里继续编辑同样会中止插入并保留公式。
- **图形编辑器需要桌面环境与 OpenGL。** Linux 上走 Wayland 或 X11。
- **Rust 1.85 及以上**，edition 2024。

## 文档

- [项目主页](https://ouyangjiahong26.github.io/mathtype-rs/)：产品入口、四步写回、能力与证据、安装与平台
- [docs/architecture.md](docs/architecture.md)：设计约束、crate 地图、格式互通、宿主集成、对象存储
- [docs/cli.md](docs/cli.md)：命令行全部参数与示例
- [docs/testing.md](docs/testing.md)：验证命令、外部依赖与 CI
- [从 LaTeX 到 docx 教程](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/)：四阶段教程，站内子路径
- [docs/adr](docs/adr)：架构决策记录
- [docs/templates](docs/templates)：文档、ADR、注释与提交信息的骨架
- [GLOSSARY.md](GLOSSARY.md)：领域词汇，提到领域概念时以它为准
- [AGENTS.md](AGENTS.md)：协作与写作约定

## 致谢

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math)：随 `mt-render` 分发的数学字体，采用 GUST Font License 与 LPPL 1.3c 双重许可，许可证原文见 `crates/mt-render/assets/fonts/LM-MATH-LICENSE.txt`。
- MathType 的 Euclid Math One、Euclid Math Two、Euclid Fraktur 与粗体变体：不放在源码仓库与 crate 源码包里。发布构建在取得权利人书面确认前不内嵌，确认后依据 MathType EULA 2.4.2 内嵌五个字母面，截止与回退见 ADR 0013，来源与范围见 `assets/fonts/mathtype/NOTICE`。源码构建从本机 MathType 安装或 `MATHTYPE_RS_FONT_DIR` 读取。
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk)：`mt-render` 测试用的汉字子集 `crates/mt-render/tests/data/cjk-subset.otf`，采用 SIL Open Font License 1.1，来源与许可证原文见同目录 `NOTICE`。
- [quick-xml](https://github.com/tafia/quick-xml)：`mt-mathml` 与 `mt-omml` 用它解析不可信 XML，读取器直接在借用切片上工作。
- [cfb](https://github.com/mdsteele/rust-cfb)：`mt-mtef` 用它读写 OLE 复合文件容器。
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser)：从字体文件读字形轮廓与度量，排版与光栅化只取解析层，不引入整形栈。
- [png](https://github.com/image-rs/image-png)：`mt-render` 只借它做 PNG 编码，光栅化本身是自写的。
- [eframe 与 egui](https://github.com/emilk/egui)：桌面编辑器的窗口与即时模式界面。
- [windows-rs](https://github.com/microsoft/windows-rs)：`ole-server` 与 `word-addin` 的 COM 与 OLE 互操作。

## 许可

MIT OR Apache-2.0，见 `LICENSE-MIT` 与 `LICENSE-APACHE`。随包分发的 Latin Modern Math 字体按 GUST Font License 与 LPPL 1.3c 授权，与上述代码许可无关。MathType 的 Euclid 字体按 MathType EULA 使用，不放在源码仓库或 crate 源码包里，不得单独再分发，也不得修改。取得书面确认后随发布产物分发依据 EULA 2.4.2，截止与回退见 ADR 0013。
