# mathtype-rs

![mathtype-rs](assets/banner.svg)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#许可)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)

用 Rust 重建的公式编辑与互通能力，对标商业公式编辑器 MathType 的功能面与文档互通能力。

一篇 Word 或 WPS 文档里，公式有两种来源：宿主自己的原生公式，以及以嵌入对象形式存的 MathType 公式。MathType 是闭源商业软件，不提供 Linux 版本，也没有可脚本化的接口。mathtype-rs 把这些公式的编辑、转换与文档读写整体重做一遍，适用于批量转换文档里的公式，在没有 MathType 的 Linux 或 CI 环境里读写公式对象，把公式接进自己的排版流程。

## 能力（0.8.0）

| 能力 | 说明 |
| --- | --- |
| 公式模型与编辑内核（`mt-core`、`mt-edit`） | 公式树、槽位模型、路径导航、模板插入、二维光标与撤销历史，`mt-core` 是全部 crate 的共同契约。 |
| 格式互通（`mt-tex`、`mt-mathml`、`mt-omml`、`mt-mtef`） | LaTeX、Presentation MathML、Office 原生公式（OMML）、MTEF 四种格式与公式树双向转换。 |
| 排版与绘制（`mt-layout`、`mt-render`） | 公式树排成带位置的盒子树，再输出屏幕、PNG、SVG、EMF、EPS，EMF 也供宿主预览。 |
| 文档读写（`mt-docx`） | .docx 轻索引定位段落、公式、嵌入对象与图片，只改需要的部件，其余原样写回。 |
| 样张版式（`mt-docx-layout`） | 按 INI 预设把 pandoc 产物排成学校样张，内置 `school-thesis`。 |
| 批量转换（`mt-batch`） | 清单、导出、替换三种模式，目标为 LaTeX、MathML、Office Math、PNG 或嵌入对象，失败逐项记录。 |
| 公式编号与交叉引用（`mt-numbering`） | 编号与引用都写成 Word 域，更新域即重排，支持按章与按节复位。 |
| 网页导出（`mt-html`） | 文档结构映射为 HTML，公式为行内 MathML 或 PNG，可选 MathJax 与 KaTeX。 |
| 桌面编辑器与命令行（`apps/mathtype`） | 面板驱动的所见即所得编辑器，同一份二进制还提供命令行与回环 HTTP 转换接口。 |
| 嵌入对象与加载项（`apps/ole-server`、`apps/word-addin`、`apps/wps-addin`） | Windows 宿主双击公式对象拉起编辑器并写回，Word 与 WPS 加载项提供插入与转换命令。 |

跨平台状态：Linux 上编辑器、命令行与文档处理可用，宿主的进程内对象激活不可用。Windows 上另有 COM 加载项与嵌入对象服务器。细节见 [docs/architecture.md](docs/architecture.md)。

## 安装

```bash
# 从仓库安装命令
cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs

# 或者下载 GitHub Release 的预编译包，Linux amd64 与 Windows x64 都有
# https://github.com/ouyangjiahong26/mathtype-rs/releases

# 或者克隆后自行构建，二进制在 target/release/mathtype-rs
git clone https://github.com/ouyangjiahong26/mathtype-rs
cd mathtype-rs
cargo build --release
```

- Rust 1.85 及以上，edition 2024。
- 图形编辑器需要桌面环境与 OpenGL，Linux 上走 Wayland 或 X11。
- 字体来源、Word 加载项与嵌入对象服务器的平台要求、测试依赖分别见 [docs/cli.md](docs/cli.md)、[docs/architecture.md](docs/architecture.md)、[docs/testing.md](docs/testing.md)。

## 用法

不给参数启动图形编辑器，给公式文本就转换一次：

```bash
mathtype-rs '\frac{a}{b}' --to omml
```

批量处理一篇文档里的全部公式：

```bash
mathtype-rs batch-convert doc.docx --to latex --mode export --out out/
```

起一个只绑回环地址的转换服务，供不能启动进程的加载项调用：

```bash
mathtype-rs --serve 8760
```

各类用法的全部参数、默认值、字体设置与 LaTeX 到 docx 的预设键见 [docs/cli.md](docs/cli.md)。

## 文档

- [docs/architecture.md](docs/architecture.md)：设计约束、crate 地图、格式互通、宿主集成、对象存储
- [docs/cli.md](docs/cli.md)：命令行全部参数与示例
- [docs/testing.md](docs/testing.md)：验证命令、外部依赖与 CI
- [docs/tutorial/latex-to-docx.html](docs/tutorial/latex-to-docx.html)：LaTeX 到 docx 的四阶段教程
- [docs/adr](docs/adr)：架构决策记录
- [docs/wps-activation-report.md](docs/wps-activation-report.md)：WPS 对象激活能力的实测报告
- [docs/wps-addin-install.md](docs/wps-addin-install.md)：Windows 上安装、验证、卸载 WPS 加载项，含常见问题
- [docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md)：Linux 上安装、验证、卸载 WPS 加载项，含与 Windows 的差异
- [docs/word-addin-install.md](docs/word-addin-install.md)：Windows 上安装、验证、卸载 Word 加载项，含转换桥的启动方式
- [GLOSSARY.md](GLOSSARY.md)：领域词汇，提到领域概念时以它为准
- [AGENTS.md](AGENTS.md)：协作与写作约定

## 致谢

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math)：随 `mt-render` 分发的数学字体，采用 GUST Font License 与 LPPL 1.3c 双重许可，许可证原文见 `crates/mt-render/assets/fonts/LM-MATH-LICENSE.txt`。
- MathType 的 Euclid Math One、Euclid Math Two、Euclid Fraktur 与粗体变体：不放在源码仓库与 crate 源码包里。预览从本机 MathType 安装或 `MATHTYPE_RS_FONT_DIR` 读取，发布产物可以内嵌，依据 MathType EULA 2.4.2，来源与范围见 `assets/fonts/mathtype/NOTICE`。
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk)：`mt-render` 测试用的汉字子集 `crates/mt-render/tests/data/cjk-subset.otf`，采用 SIL Open Font License 1.1，来源与许可证原文见同目录 `NOTICE`。
- [quick-xml](https://github.com/tafia/quick-xml)：`mt-mathml` 与 `mt-omml` 用它解析不可信 XML，读取器直接在借用切片上工作。
- [cfb](https://github.com/mdsteele/rust-cfb)：`mt-mtef` 用它读写 OLE 复合文件容器。
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser)：从字体文件读字形轮廓与度量，排版与光栅化只取解析层，不引入整形栈。
- [png](https://github.com/image-rs/image-png)：`mt-render` 只借它做 PNG 编码，光栅化本身是自写的。
- [eframe 与 egui](https://github.com/emilk/egui)：桌面编辑器的窗口与即时模式界面。
- [windows-rs](https://github.com/microsoft/windows-rs)：`ole-server` 与 `word-addin` 的 COM 与 OLE 互操作。

## 许可

MIT OR Apache-2.0，见 `LICENSE-MIT` 与 `LICENSE-APACHE`。随包分发的 Latin Modern Math 字体按 GUST Font License 与 LPPL 1.3c 授权，与上述代码许可无关。MathType 的 Euclid 字体按 MathType EULA 使用，不放在源码仓库或 crate 源码包里，不得单独再分发，也不得修改。随发布产物分发依据 EULA 2.4.2。
