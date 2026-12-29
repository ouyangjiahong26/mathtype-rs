# 项目主页

`docs/site/` 是 GitHub Pages 的源文件。根地址发布中文项目主页，教程发布到 `tutorial/latex-to-docx/`；英文版主页与教程分别发布到 `en/` 与 `en/tutorial/latex-to-docx/`。站点不使用前端框架、打包器、npm 依赖或运行时第三方请求。

## 文件

| 文件 | 作用 |
| --- | --- |
| `index.html` | 项目主页中文版 |
| `en/index.html` | 项目主页英文版，组装到 `/en/` |
| `404.html` | 404 页，内联样式与脚本，脚本从 `location.pathname` 推算项目站点根 |
| `assets/site.css` | 站点样式，颜色只取 `docs/brand/tokens.css` 的角色变量 |
| `assets/site.js` | 截图大图对话框、命令复制与小幅增强，关闭脚本后内容仍完整 |
| `sitemap.xml` | 主页与教程的中英文四个绝对 URL |
| `assets/images/` | 提交到仓库的派生图片，组装时原样复制 |
| `install-mathtype-rs.ps1.txt` | 一行命令安装脚本，组装时从 `installer/windows/install-mathtype-rs.ps1` 复制并改名。GitHub Pages 对未知扩展名返回二进制类型，`irm` 只把纯文本解码成字符串，所以文件名带 `.txt`。脚本只含 ASCII，Windows PowerShell 5.1 按文件读取、`irm` 按文本读取，两条路径才得到同样内容 |

## 版式取值

| 项 | 取值 |
| --- | --- |
| 内容最大宽度 | 72 rem |
| 正文最大宽度 | 54 rem |
| 页边距 | `clamp(1rem, 4vw, 2rem)` |
| 四步卡片 | 48 rem 以上两列，以下一列 |
| 首屏 | 60 rem 以上两列，以下一列 |
| 圆角 | 只用于卡片、代码块与按钮，8 px 或 4 px |
| 字号 | `--step-1` 至 `--step-5`，来自 `tokens.css` |

浅色与深色由 `prefers-color-scheme` 与 `tokens.css` 的两套角色变量切换，不提供手动开关。主题色用系统颜色关键字 `Canvas`，避免在主页面里写十六进制值。

## 素材来源

首屏编辑器截图取自本仓库 1.1.0 构建的 400% 画布，图内公式为 `e^{iπ} + 1 = 0`。四步里的编辑前后截图来自 `promo/assets/editor/edit-01-window.png` 与 `edit-05-window.png`，展示欧拉公式从 `e^{iπ} = −1` 改到 `e^{iπ} + 1 = 0`。站点保留截图自身的颜色，不重上色、不加滤镜。每张图有 1x（900 px 宽）与 2x（1800 px 宽）两档，各出 AVIF、WebP 与 PNG 三个格式。

论文页图片按 `promo/assets/thesis/thesis-page.html` 的版式重排，公式用该目录的实际预览图 `eq-3.1-euler.png`、`eq-3.2-period.png`、`eq-3.3-general.png`。图注写明“按 thesis-euler.docx 版式重排”，不写成 Word 截图。

公式 SVG 来自 `promo/assets/formulas/eq31-before.svg` 与 `eq31-after.svg`，由 mathtype-rs 渲染。深色版本只把字形的填充色换成深色主题的墨色，路径不变。

对照区的 `eq-3.1-omml.png` 与 `eq-3.1-euler.png` 来自 `promo/assets/thesis/`。前者是 pandoc 直接生成的 OMML 公式渲染，后者是 mathtype-rs 写回的 Equation.DSMT4 对象预览。两张 PNG 另有 `-dark` 变体，只把不透明像素换成深色主题的墨色。

宿主截图在本目录的 `assets/images/wps-addin.png`、`libreoffice-addin.png` 与 `word-addin.png`，原图保存在 `docs/images/`。WPS 与 Word 取自 Windows 虚拟机，LibreOffice 取自 Linux 桌面上的临时配置，只裁切，不重绘。三张图各有 1x 与 2x 两档，输出 AVIF、WebP 与 PNG。四步里的加载项入口用 `wps-ribbon.png`，它是 WPS 截图的顶部裁切。教程页的“在宿主里打开”一节复用这三张宿主截图。

标识、字标、社交预览与 `NOTICE` 来自 `assets/brand/`。颜色与字体栈见 `docs/brand/tokens.css` 和 `docs/brand/README.md`。

未进入站点的素材包括 `promo/dist/brag.jpg`、`promo/index.html`、`promo/cover.html`、宣传片视频与音频原件、Euclid 字体、`thesis-euler.docx`、`thesis-euler-pandoc.docx` 与 `InterVariable.ttf`。

## 构建与检查

```bash
bash ci/pages/build.sh
bash ci/pages/check.sh
```

`build.sh` 只复制仓库里的文件，组装到 `public/`，不需要 Pillow、rsvg-convert 或其他图像工具。`check.sh` 用 python3 标准库检查必需产物、站内链接与锚点、根绝对路径、禁止文件与过期文案、canonical 与 Open Graph、`hreflang` 互指、语言切换入口、中英文对应页面的节 id 对齐、语言相关的 `lang` 与 `og:locale`、sitemap 四条 URL、教程子路径、`@font-face` 与 CDN 地址。

本地按项目站点子路径预览：

```bash
rm -rf /tmp/pages-preview
mkdir -p /tmp/pages-preview
cp -R public /tmp/pages-preview/mathtype-rs
python3 -m http.server --directory /tmp/pages-preview 8000
```

然后打开 <http://localhost:8000/mathtype-rs/>、<http://localhost:8000/mathtype-rs/en/>、<http://localhost:8000/mathtype-rs/tutorial/latex-to-docx/> 与 <http://localhost:8000/mathtype-rs/en/tutorial/latex-to-docx/>。

## AVIF 与 WebP

大图同时提供 AVIF、WebP 与 PNG，`srcset` 按这个顺序让浏览器取第一个支持的格式。AVIF 用 FFmpeg 的 `libaom-av1` 编码，例如：

```bash
ffmpeg -i editor-final-1800.png -c:v libaom-av1 -still-picture 1 -crf 26 -pix_fmt yuv420p editor-final-1800.avif
```

900 px 与 1800 px 两档都按同一命令生成。Pillow 12.1 不带 AVIF 写入支持，`avifenc` 也没有安装，生成时不依赖它们。

PNG 与 WebP 用 Pillow 生成。1800 px 档从 `promo/assets/editor/edit-01-window.png` 与 `edit-05-window.png` 原样保存，900 px 档用 LANCZOS 缩到 900 × 540，WebP 取 quality 82、method 6。以 `editor-final` 为例：

```python
from PIL import Image

img = Image.open("editor-final-1800.png").convert("RGB")
small = img.resize((900, 540), Image.Resampling.LANCZOS)
small.save("editor-final-900.png")
img.save("editor-final-1800.webp", quality=82, method=6)
small.save("editor-final-900.webp", quality=82, method=6)
```

## 字体与外部资源

- 不写 `@font-face`，不引入 Google Fonts、Typekit 或任何 CDN。
- 字体只用 `tokens.css` 的 `--font-ui`、`--font-read`、`--font-code` 与 `--font-math` 系统栈。
- 公式示例用 MathML 加 LaTeX 源码文本，正文可选中、可复制。页面上的公式 SVG 与 PNG 只作产物示意，图注说明来源。
- 站点没有第三方统计、评论、账号、Cookie 横幅或运行时 GitHub API 请求。

## CI

`.github/workflows/pages.yml` 在推送 `main` 后运行 `bash ci/pages/build.sh`，上传并部署 `public/`。`.github/workflows/ci.yml` 的 `test` 作业在测试后运行 `build.sh` 与 `check.sh`，站点检查是必需检查的一部分。`check.sh` 要求 `install-mathtype-rs.ps1.txt` 存在且为不带 BOM 的纯 ASCII，安装脚本的 Windows 冒烟在两个打包作业里，见 `docs/testing.md`。
