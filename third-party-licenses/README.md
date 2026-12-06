# 第三方许可原文

本目录保存仓库使用的第三方许可原文。文件按发布方提供的文本原样保存，来源与适用范围见下表。取回日期为 2026-12-05，Inno Setup License 为 2026-12-06。

| 许可 | 本地文件 | 原始地址 | 适用范围 |
| --- | --- | --- | --- |
| MIT | [LICENSE-MIT](../LICENSE-MIT) | <https://opensource.org/license/mit> | 仓库代码 |
| Apache License 2.0 | [LICENSE-APACHE](../LICENSE-APACHE) | <https://www.apache.org/licenses/LICENSE-2.0.txt> | 仓库代码 |
| GUST Font License 1.0 | [GUST-FONT-LICENSE.txt](GUST-FONT-LICENSE.txt) | <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> | Latin Modern Math |
| LaTeX Project Public License 1.3c | [LPPL-1.3c.txt](LPPL-1.3c.txt) | <https://mirrors.ctan.org/macros/latex/base/lppl.txt> | Latin Modern Math |
| MathType for Office Tools EULA，2026-06-05 生成 | [MathType-EULA-2026.pdf](MathType-EULA-2026.pdf) | <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement> | Euclid Math One、Euclid Math Two、Euclid Fraktur 及其粗体变体 |
| 同上，从 PDF 提取的纯文本 | [MathType-EULA-2026.txt](MathType-EULA-2026.txt) | 同上 | 检索用，条款以 PDF 为准 |
| Inno Setup License | [Inno-Setup-License.txt](Inno-Setup-License.txt) | <https://github.com/jrsoftware/issrc/blob/is-6_7_1/license.txt> | 安装向导的简体中文语言文件 `installer/windows/ChineseSimplified.isl` |

GUST Font License 1.0 要求同时遵守 LPPL 1.3c 或更高版本，所以两份原文都保存。Latin Modern Math 字体随 `mt-render` 分发，字体自身的许可说明在 `crates/mt-render/assets/fonts/LM-MATH-LICENSE.txt`。PDF 的字体条款在 2.4 节，编号为 2.4.1 到 2.4.3。分发边界见 [ADR 0018](../docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)，许可分析见 [ADR 0013](../docs/adr/0013-euclid-font-distribution.md)。

Inno Setup License 的第 1 条要求再分发源文件时保留版权声明与条件全文。随仓库分发的 `installer/windows/ChineseSimplified.isl` 取自 jrsoftware/issrc 标签 is-6_7_1 的 `Files/Languages/Unofficial/`，文件自身不带单独的版权声明，所以许可原文一并保存在这里。
