# 标识体系

图形在 `assets/brand/`，一页看全的样张是 [overview.png](overview.png)，全部图形由 [build-assets.py](build-assets.py) 生成，改参数重跑即可，不要手改 SVG。样式变量见 [tokens.css](tokens.css)。

## 一、产品一句话

mathtype-rs 把 Word、WPS、LibreOffice 文档里的公式，变成人手能改、程序能读的东西。

标识只承载这一句：一枚金属的积分号，加一行深蓝色的字。转换能力、crate 数量、支持的格式都不进图形。

## 二、借来的原则

| 来源 | 取什么 | 用在哪 |
| --- | --- | --- |
| [cislunarspace](https://github.com/ouyangjiahong26/cislunarspace) | 深海军蓝配银色金属面，粗字标压在图形旁，浅色与暗色各一套 | 整套视觉的骨架 |
| [GitHub Primer](https://github.com/primer/design) | 颜色按角色命名而不按色相，明暗两套各自定值 | 色板只给角色名 |
| [IBM Carbon](https://github.com/carbon-design-system/carbon) | 元素落在网格上，坐标写进文档 | 记号在 512 网格上构造 |
| [Ant Design](https://github.com/ant-design/ant-design) | 确定性，一个含义只有一种表达 | 一个颜色只干一件事 |
| [Typst](https://github.com/typst/typst-assets) | 字标与图形都从字体里取，不另画装饰 | 记号与字标都是字体轮廓 |
| TeX 的排版传统 | 数学排版的美感来自字形本身 | 记号按产品自己分发的 Latin Modern Math 重画 |

最后一格是这套标识与其它工具最不一样的地方：记号的骨架是产品自己分发的 Latin Modern Math 里的积分号，笔画按工具链的需要改成等宽圆头，所以预览里排出的公式与标识上的字同源。

## 三、记号

一枚积分号，外圈深蓝勾边，内芯铺银，看起来像从字盘里取出的一枚活字。

构造在 512 单位网格上：

| 部件 | 取值 |
| --- | --- |
| 字形 | 按 `latinmodern-math.otf` 的积分号重画：`M302 92 C264 92 254 128 254 168 L254 344 C254 384 244 420 206 420`，去掉原字面的卷曲端子 |
| 外圈 | 描边 62，深蓝 `#032550`，圆头 |
| 内芯 | 描边 46，银色渐变，圆头 |
| 视觉外框 | x 175 至 333，y 61 至 451 |
| 留白 | 512 网格里四周各留 60 上下 |

银色渐变用 `userSpaceOnUse`，坐标写死在同一空间里，所以三个成品文件里的金属面方向一致：左上高光，中段压到 `#98A6AD`，右下回亮。

三个成品：

| 文件 | 用途 | 描边 |
| --- | --- | --- |
| `mark.svg` | 浅色底上的单独记号 | 62 / 46 |
| `mark-dark.svg` | 深色底上的单独记号 | 62 / 46 |
| `icon.svg` | 应用图标，深蓝圆角方块 512，圆角 112 | 78 / 60 |
| `icon-small.svg` | 32 px 及以下的图标，单描边，不勾边 | 120 / 120 |

小尺寸单独一版的理由：16 px 上勾边只剩一个像素，深蓝外圈与白内芯互相吃掉，看起来发灰。改成纯白单描边后，16 px 是一条干净的笔画。

规矩：

- 单独用记号不小于 32 px，图标不小于 16 px。
- 浅底用 `mark.svg`，深底用 `mark-dark.svg`，不靠 CSS 滤镜反相。
- 单色印刷直接取外圈的颜色，内芯与外圈同色。
- 不改积分号的笔画路径，不改渐变的深浅次序，不加投影、描边、外发光，不把记号旋转或镜像。
- 记号不承担语义，不放进按钮里当图标，不代替箭头、对勾、警告这类功能符号。

## 四、字标

`mathtype-rs`，全小写，连字符，Noto Sans Bold，字距收紧到负 0.015 em。字标已经转成路径，文件里不含 `<text>`，所以查看者装没装 Noto Sans 都一样。

字标与记号的比例：记号高 140 时字标字号 64，两者间距 30。字标的视觉中心对齐记号的中心，不是基线对齐。缩到 320 宽时这组比例仍成立。

## 五、组合

| 组合 | 文件 | 记号高 | 字号 |
| --- | --- | --- | --- |
| 横排浅色 | `lockup-light.svg` | 140 | 64 |
| 横排暗色 | `lockup-dark.svg` | 140 | 64 |

横排组合是默认形态，README、网站、安装程序都用它。竖排没有成品，需要时把记号居中放在字标上方，间距取记号高的 0.2，并单独导出，不从横排里裁。

## 六、色彩

| 角色 | 浅色 | 深色 | 用途 |
| --- | --- | --- | --- |
| 纸 page | `#FBFAF7` | `#0B1220` | 页面与图像的底，不用纯白 |
| 面 surface | `#FFFFFF` | `#141C2B` | 卡片、代码块 |
| 墨 ink | `#032550` | `#E9EFF4` | 正文、字标、记号外圈 |
| 次级 muted | `#5A6672` | `#9AA7B4` | 说明文字、行号 |
| 线 rule | `#DADEE2` | `#22303F` | 分隔线与表框，不承载信息 |
| 金属 silver | `#98A6AD` | `#BFD0DA` | 只用于记号内芯，不做文字色 |
| 通过 pass | `#1F6F4A` | `#6FBF8E` | 测试通过、验证结论 |
| 失败 fail | `#A32A22` | `#F08A82` | 失败、错误 |

实测对比度，按 WCAG 2.1：

| 组合 | 比值 |
| --- | --- |
| 墨在纸上 | 14.5 |
| 次级在纸上 | 5.6 |
| 通过在纸上 | 5.9 |
| 失败在纸上 | 6.9 |
| 金属在纸上 | 2.4 |
| 金属在墨上 | 9.9 |
| 墨在深底上 | 16.2 |
| 次级在深底上 | 7.6 |
| 通过在深底上 | 8.5 |
| 失败在深底上 | 7.7 |

金属色只有 2.4，所以它只能出现在图形的填充里，不能拿来写文字。深色主题的面与纸只差 1.1，靠 `rule` 的线分开层级，不靠加亮填充。

用法：

- 墨色是唯一的主色，整套视觉里没有第二个彩色。深浅层次靠明度，不靠色相。
- 银色是材质，不是颜料。除记号之外不出现银色。
- 状态色与墨色不同时用在同一句里，结论用文字写“通过”与“失败”，颜色只作辅助。
- 不用渐变做背景，不用阴影做层级，不用彩色点缀。

## 七、字体

| 层 | 字体 | 用在 |
| --- | --- | --- |
| 字标 | Noto Sans Bold，已转路径 | 标识本身 |
| 界面 | Noto Sans 与 Noto Sans SC | 功能区、按钮、文档标题 |
| 中文正文 | Noto Sans SC | 与界面同源 |
| 长文阅读 | Noto Serif CJK SC | 教程页正文 |
| 代码与命令 | JetBrains Mono | 命令行、参数、路径 |
| 公式示例 | Latin Modern Math | 一切数学示例，与预览同源 |

不引入网络字体，字标不依赖安装。公式示例只用 Latin Modern Math，不用图片代替文字。

## 八、声音

- 先说症状再说能力。“双击公式没反应”在“支持 MathType 对象”之前。
- 一句一件事，能用一条命令说清的不写成三段。
- 每个断言给一条能跑的验证，给不出的断言删掉。
- 不喊口号，不用感叹号，不写“强大”“一键搞定”。
- 说“通过”“失败”，不说“红”“绿”。

## 九、命名

| 场合 | 写法 |
| --- | --- |
| 正文与文档 | `mathtype-rs`，全小写，连字符 |
| Word、WPS、LibreOffice 的功能区与菜单 | `MathType-rs`，见 [ADR 0007](../adr/0007-addin-command-surface.md) |
| 可执行文件 | `mathtype-rs`、`mathtype-ole-server`、`mathtype-word-addin` |
| 库 crate | `mt-` 加职能，如 `mt-mtef`、`mt-docx-layout` |
| 命令与参数 | 动词在前，连字符连接 |
| 禁止 | `mathtype_rs`、`MathtypeRS`、`MT-RS` |

界面用 `MathType-rs` 是 ADR 0007 定下的：功能区要与宿主其它选项卡的写法一致，那里不用全小写。两处不冲突，各自的场合固定。

对外文本第一次出现产品名时附归属：mathtype-rs 是独立实现，与 MathType 的厂商没有关联。MathType 是 Design Science 的商标，只在说明兼容的对象格式时使用，不用它的字标做自己的标识。

## 十、接入点

| 位置 | 用的是 | 怎么接的 |
| --- | --- | --- |
| README 头部 | `assets/banner.svg` 与 `banner-dark.svg`（1536 × 400，约 3.84:1） | `<picture>` 按主题切换 |
| 编辑器窗口 | `assets/brand/png/icon-64.png` | `apps/mathtype/src/main.rs` 的 `viewport()` 解码成 `IconData` |
| Windows 可执行文件 | `assets/brand/icon.ico` | `apps/mathtype/build.rs` 在 Windows 目标上嵌入资源，MSVC 用 `rc.exe`，GNU 用 `windres` |
| Windows 安装包 | 同上 | `installer/windows/mathtype-rs.iss` 的 `SetupIconFile`，卸载项读 exe 图标 |
| 对象服务器的 `DefaultIcon` | exe 自带图标 | 不用改，`apps/ole-server/install.ps1` 写的 `"$server",0` 读的就是嵌入资源 |
| WPS 功能区 | `apps/wps-addin/images/*.png` | `ribbon.xml` 的 `getImage` |
| LibreOffice 工具条 | `apps/libreoffice-addin/extension/images/*.png` | `Addons.xcu` 的 `%origin%/images/` |
| 教程页 | `docs/tutorial/favicon.svg` | 内嵌成 data URI，教程发布在 `/tutorial/latex-to-docx/` 子路径 |
| 社交预览 | `assets/brand/social-preview.png` | 在仓库设置的 Social preview 里上传，不走代码 |

`build.rs` 只在 `CARGO_CFG_TARGET_OS` 为 `windows` 时做事，Linux 与 macOS 构建不受影响。找不到 `rc.exe` 或 `windres` 时构建失败而不是跳过，发布构建不能带着默认图标出去。

## 十一、产物与产线

| 文件 | 出处 |
| --- | --- |
| `assets/brand/mark.svg`、`mark-dark.svg` | `build-assets.py` 的 `mark()` |
| `assets/brand/icon.svg`、`icon-small.svg` | `icon()` |
| `assets/brand/png/icon-*.png`、`icon.ico` | `rasterize()`，32 及以下取单描边版 |
| `assets/brand/lockup-light.svg`、`lockup-dark.svg` | `lockup()` |
| `assets/banner.svg`、`banner-dark.svg` | `banner()` |
| `assets/brand/social-preview.png` | `social_preview()`，1280 × 640 |
| `docs/tutorial/favicon.svg` | `favicon()` |
| `docs/brand/overview.png` | `overview()`，由 `overview.svg` 导出 |
| 两套加载项的 19 个按钮图标 | `addin-icons.py` |

改动图形的命令：

```bash
python3 docs/brand/build-assets.py
python3 docs/brand/addin-icons.py
rsvg-convert -w 1200 docs/brand/overview.svg -o docs/brand/overview.png
```

脚本依赖 fontTools、rsvg-convert 与 Pillow，字标在生成时从本机的 Noto Sans Bold 转路径。产物里没有字体依赖，查看者装没装字体都一样。来源与许可见 `assets/brand/NOTICE`。

按钮图标的视觉语法按功能区分组：插入公式用根号线，编号用括号包数字，复位在括号右侧加向下箭头，编辑与转换用方框与箭头，文档用纸页，服务用插头。一个图标只画一层意思，不用第二颜色。

## 十二、检查方法

```bash
# 记号与组合都能单独渲染
for f in assets/brand/*.svg assets/banner*.svg; do rsvg-convert "$f" -o /tmp/$(basename "$f" .svg).png || echo "坏了：$f"; done

# 16 px 下图标仍分得清
rsvg-convert -w 16 assets/brand/icon-small.svg -o /tmp/icon16.png

# 产物里没有未转路径的文本
rg -n "<text" assets/brand/ || echo "记号与字标都是路径"

# 旧紫色与教程页的棕红都已清掉
rg -n "7c3aed|a78bfa|7a4a1f" assets docs --glob '*.svg' --glob '*.html' || echo "旧色已清"

# 两套加载项图标是同一组文件
for f in apps/wps-addin/images/*.png; do cmp -s "$f" "apps/libreoffice-addin/extension/images/$(basename "$f")" || echo "不一致：$f"; done
```

## 十三、还没做的

| 位置 | 现状 | 改成 |
| --- | --- | --- |
| README 许可证徽章 | shields 默认蓝 | 改墨底，CI 徽章保留平台默认 |
| 关于对话框与 `--version` | 纯文本 | 加归属声明一行 |
