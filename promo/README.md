# mathtype-rs 宣传片工程

用 HTML 加脚本逐帧渲染的两版宣传片，一条命令重渲，成片可复现。

- 横屏 1920 × 1080，33.00 s，投 B 站、视频号、官网。
- 竖屏 1080 × 1920，33.00 s，投抖音、小红书、视频号。
- 两版同一套叙事、同一份旁白，按画幅各排一版。两版都不加音乐底轨，音轨只有旁白与拟音。

片子讲一件事：MathType 在 WPS 里用不了、Linux 上装不上，`mathtype-rs` 让这些地方的公式照样能改。LaTeX 转 Word 本身不难，难的是转出来的公式不是 MathType，这一条用两种真实转换结果并排给出。

## 交付件

| 文件 | 规格 |
| --- | --- |
| `dist/mathtype-rs-promo-landscape.mp4` | 1920 × 1080，60 fps，1980 帧，33.000 s，-18.0 LUFS，真峰值 -1.5 dBTP |
| `dist/mathtype-rs-promo.mp4` | 1080 × 1920，60 fps，1980 帧，33.000 s，-14.0 LUFS，真峰值 -1.5 dBTP |
| `dist/brag-landscape.jpg` | 1920 × 1080 封面，取 32.4 s 收束画面 |
| `dist/brag.jpg` | 1080 × 1920 封面，取 32.4 s 收束画面 |
| `dist/share-copy-landscape.txt` | 横屏配文 |
| `dist/share-copy.txt` | 竖屏配文 |

两版封装一致：H.264 High、`yuv420p`、BT.709、TV 范围、`moov` 前置、48 kHz 立体声 AAC，第 0 帧写入封面。`.mp4` 按仓库约定不入库，由下面两条命令本地生成。封面与配文入库。

## 快速开始

环境要求：

- Node.js 与 `playwright-core`（`npm ci`），以及本机 Chrome（默认 `/usr/bin/google-chrome`，可用 `CHROME_PATH` 覆盖）。
- 系统安装 `Noto Sans CJK SC`（默认读取 `/usr/share/fonts/opentype/noto`，可用 `SYS_FONTS_DIR` 覆盖）。
- Python 3.12 与 `numpy`、`scipy`、`librosa`、`soundfile`、`pillow`、`imageio-ffmpeg`、`python-xlib`，以及带 `libx264` 与 `rubberband` 的 FFmpeg（可用 `FFMPEG_BIN` 覆盖）。
- 横屏版读取仓库根目录的 `../assets/brand/lockup-dark.svg` 与 `../docs/brand/tokens.css`。

以下命令都在 `promo/` 下运行。

```bash
export CHROME_PATH="$HOME/.cache/ms-playwright/chromium-1255/chrome-linux64/chrome"  # 本机没有 /usr/bin/google-chrome 时

# 一、先出音轨，再出封面，最后出成片
npm run audio && npm run audio:landscape
npm run cover && npm run cover:landscape
npm run final && npm run final:landscape

# 二、核验封装、解码、响度、首末帧与切点
npm run verify && npm run verify:landscape
```

改画面时的检查链，按代价从低到高：

```bash
npm run stills            # 10 个定调静帧 + 安全区审计
npm run qa                # 全片关键帧 + 安全区报告
npm run draft             # 30 fps 草稿，一分钟出片，用来对节奏
```

横屏把上面每条命令的 `:landscape` 版本跑一遍即可，输出到 `out/stills-landscape/`、`out/qa-landscape/`、`out/draft-landscape-30fps.mp4`。

注意两点。`final` 读取封面图作为第 0 帧，所以先跑 `cover`。草稿与成片显式读取 `assets/audio/mix-master*.wav`，音轨缺失时直接失败，不会退回别的混音。

## 工程结构

```text
promo/
├── landscape.html          # 横屏单页渲染工程，1920 × 1080，window.seek(t) 逐帧计算
├── index.html              # 竖屏单页渲染工程，1080 × 1920
├── cover.html              # 旧版竖屏封面页，现行封面改由 index.html 的收束帧渲染
├── timeline-landscape.json # 横屏分镜、旁白落点、拟音时间点
├── timeline.json           # 竖屏同源时间线，响度目标不同
├── package.json            # 快捷脚本
├── assets/
│   ├── audio/vo/           # 旁白清单 vo-lines.json 与实测时长 vo-meta.json
│   ├── audio/sfx/          # 拟音元数据 sfx-cues.json，音频原件不入库
│   ├── editor/             # 竖屏用的真实编辑器 5 态截图与 edit-meta.json
│   ├── editor-euler/       # 横屏用的欧拉恒等式 5 态截图与 edit-meta.json
│   ├── formulas/           # 竖屏用的正态分布公式 SVG 与 TeX
│   ├── formulas-euler/     # 横屏用的欧拉恒等式 SVG 与 TeX
│   ├── thesis/             # 论文样张页、公式预览图、main.tex、三份 docx
│   ├── fonts/              # Inter、JetBrains Mono 与 SIL OFL 许可
│   └── ui/                 # 加载项按钮、LaTeX 与 Word 格式标志、NOTICE
├── scripts/
│   ├── render.js           # 静帧、QA、30 fps 草稿、180 fps 子帧混合 60 fps 成片
│   ├── verify_final.py     # 成片核验，按尺寸、帧数、切点切换横竖屏
│   ├── build_voice_mix.py  # 旁白合成与混音
│   ├── make_assets.py      # 由 mathtype-rs 生成公式 SVG 与加载项按钮矢量
│   ├── capture_edit.py     # 在 Xvfb 上驱动真实编辑器截取 5 个编辑态
│   ├── xvfb_editor.py      # 私有 Xvfb 虚拟显示与 XTEST 按键驱动
│   ├── draw_icons.py       # 加载项矢量图标定义
│   ├── build_mix.py        # 拟音派生与混音
│   └── build_music.py      # 旧版配乐剪辑，两版现已不用音乐底轨
└── dist/                   # 封面与配文入库，mp4 由脚本本地生成
```

标识图形来自仓库根目录的 `assets/brand/`，色板角色见 `docs/brand/tokens.css`。渲染脚本以 `/brand/` 路由直接提供成品 SVG，不把图形复制进 `promo/`。

## 分镜

两版共用一条 33.00 s 的十幕结构与同一份旁白。

### 横屏

| 镜头 | 时间 | 画面 | 旁白 |
| --- | --- | --- | --- |
| 1 双击打不开 | 0.0～3.0 s | 论文页推近到公式 (3.1)，双击两下没有反应，公式褪灰，光标处闪红叉 | 论文里的公式，双击打不开。 |
| 2 导师的微信 | 3.0～6.0 s | 仿微信聊天卡：发出「论文初稿.pdf」，导师正在输入，随后回复 | 发 Word 给我，公式要 MathType 格式。 |
| 3 装不了 MathType | 6.0～10.0 s | 大字 WPS、Linux 逐拍推切，下方「MathType」被划掉打叉 | WPS 用不了 MathType，Linux 也装不上。 |
| 4 产品揭示 | 10.0～14.0 s | 横排暗色组合、银色横线、大字标语 | mathtype-rs，装不了 MathType 的地方，公式照样改。 |
| 5 编辑器直接改 | 14.0～17.0 s | 真实编辑器按拍逐键把 `e^{iπ} = −1` 改成 `e^{iπ} + 1 = 0`，随后 Ctrl+S | 点开就能改，改完原样写回。 |
| 6 原样写回 | 17.0～19.5 s | 改好的公式飞回原位槽，编号 (3.1) 与正文引用同步高亮 | 同上 |
| 7 别人转出的公式 | 19.5～24.0 s | 左栏 `main.tex` 经 pandoc 到 `论文.docx`，右侧文档卡是 pandoc 真实输出里的三条 OMML 公式，双击浮出红叉与「Word 自带公式」 | LaTeX 转 Word 不难，难的是公式不是 MathType。 |
| 8 我们转出的公式 | 24.0～28.0 s | 同一份 `main.tex` 经 mathtype-rs 转出，文档卡是 docx 里真实的 MathType 对象预览，双击浮出绿勾与「MathType 对象」 | mathtype-rs 转出的，是 MathType 原生对象。 |
| 9 平台推切 | 28.0～30.5 s | Windows、Linux、WPS 逐个落下，各带绿勾 | Windows、Linux、WPS 都能用。 |
| 10 收束与标语 | 30.5～33.0 s | 公式描边收束到横排暗色组合与标语，末尾补平台行与商标声明 | 公式在哪，都能改。 |

### 竖屏

同一套十幕与旁白，按 9:16 重排：

- 第 1、6 镜的论文页铺上半屏，大字在下方。横屏是左右分栏。
- 第 2 镜聊天卡占满宽度，为手机阅读放大字号。
- 第 3 镜平台名居中，论文页缩略卡放在下半屏。
- 第 7、8 镜把标题、流程、文档卡竖着排，横屏是左文右图。
- 第 9 镜三个平台竖排，逐个落下。

版面约束：标题安全区上边 250 px、下边 1536 px。半屏以下右侧 940 px 之外不放内容，那是平台的互动按钮区。

### 第 7、8 镜的对照来自真实产物

这两镜是全片的证据，不是示意图：

- pandoc 一侧：`pandoc main.tex -o 论文.docx` 之后，文档里 3 条公式是 OMML（Word 自带公式），0 个 MathType 对象，`SEQ MTEqn` 编号域 0 条，正文交叉引用退化成字面 `[eq:euler]`。把 docx 里的 `m:oMath` 取出，用 `mathtype-rs --from omml --to png` 渲染成 `assets/thesis/eq-3.*-omml.png`。
- mathtype-rs 一侧：`mathtype-rs docx main.tex -o 论文.docx --preset school-thesis` 之后，3 条公式全是 `Equation.DSMT4` 嵌入对象，`SEQ MTEqn` 域 7 条，编号 (3.1)～(3.3) 连续。公式图直接取 docx 里 `word/media` 的嵌入对象预览。

两份 docx 都入库，路径 `assets/thesis/thesis-euler-pandoc.docx` 与 `assets/thesis/thesis-euler.docx`，可自行解包核对。

## 视觉与音轨

颜色只使用标识体系的深色角色：页底 `#0B1220`、面 `#141C2B`、墨 `#E9EFF4`、次级 `#9AA7B4`、线 `#22303F`。纸面为 `#FBFAF7`，公式墨色为 `#032550`。银色只出现在标识记号与产品段那条横线。通过色 `#6FBF8E` 与失败色 `#F08A82` 只用于对错标记。

画面规则：

- 论文页正文小四 12 pt，公式也按 12 pt 排版。公式 SVG 用 24 磅渲染，缩放系数取 12/24，再把磅换算成像素，不按嵌入框宽度拉伸。
- 转场做成硬切落内容，只做位移与缩放，不从黑场淡入。每幕第一帧就有内容可看。
- 编辑器镜头取自真实界面在 800% 缩放下的逐键操作，五张截图替换，不重画界面。
- 第 3 镜与第 9 镜互为镜像：同三个平台，先红叉后绿勾。

音轨由两部分构成，没有音乐底轨：

- 旁白 9 句，见 [assets/audio/vo/vo-lines.json](assets/audio/vo/vo-lines.json)。`zh-CN-YunxiNeural` 语速 +10% 念旁白，导师那句换成 `zh-CN-YunyangNeural` 语速 +6%，用音色区分角色。每句都回听过，`mathtype-rs`、`LaTeX`、`MathType`、`WPS`、`Linux` 的读法正确。
- 拟音 24 个点，见 timeline 的 `cues`：无效双击、聊天进入、消息、失败、产品揭示、逐键输入、落纸、对比卡、对错落定、平台推切。

响度目标横屏 -18.0 LUFS、竖屏 -14.0 LUFS，真峰值都低于 -1.0 dBTP。旁白与拟音同时出声时不压拟音，靠旁白的电平优势保持清晰。

## 重做素材

画面里的公式、编辑器截图与两份 docx 都来自本仓库的 `mathtype-rs`，改了产品就要重做再重渲。

```bash
# 需要先在仓库根目录构建 target/release/mathtype-rs
python3 scripts/make_assets.py       # 两套公式 SVG（竖屏正态分布、横屏欧拉恒等式）
python3 scripts/capture_edit.py      # 竖屏编辑器 5 态
python3 scripts/capture_edit.py --euler   # 横屏编辑器 5 态

# 两份对照 docx
cd assets/thesis
mathtype-rs docx main-euler.tex -o thesis-euler.docx --preset school-thesis --equation-numbering chapter
pandoc main-euler.tex -o thesis-euler-pandoc.docx
```

旁白文本或音色改过之后，用 `npm run audio:vo` 与 `npm run audio:landscape:vo` 强制重新合成。

## 素材来源与许可边界

- 标识：直接引用 `../assets/brand/lockup-dark.svg`，记号与字标都已转路径，不依赖查看者安装字体。颜色按 `../docs/brand/tokens.css` 的角色取值。标记不重画、不改渐变次序、不加投影。
- 格式标志：`assets/ui/latex-logo.svg` 由 TeX Live 的 `\LaTeX` 排版后经 `pdftocairo` 转成路径。`assets/ui/word-docx.png` 取自 Microsoft Fluent 文件类型图标 `docx_64x64.png`。两枚标志只用于说明 LaTeX 与 Word 文档格式，不用于标识 mathtype-rs 自身，也不表示 LaTeX Project 或 Microsoft 对产品的背书，权利归各自所有者，来源与边界见 [assets/ui/NOTICE](assets/ui/NOTICE)。
- 字体：`assets/fonts/` 下的 Inter 与 JetBrains Mono 均为 SIL OFL 1.1 许可，许可原文同目录附带。中文使用系统安装的 Noto Sans CJK SC。不得引用仓库 `assets/fonts/mathtype/` 下的字体。
- 界面与公式素材：论文样张、公式 SVG、真实编辑器截图、三份 docx 均由本仓库构建的 `mathtype-rs` 实际运行生成。
- 旁白：由 `scripts/build_voice_mix.py` 调用 `edge-tts` 合成，音频原件不入库，只提交文本、音色与实测时长。旁白文本是本工程自己的文案。
- 音效：使用 Mixkit Sound Effects Free License 的 8 个音效，按 [sfx-cues.json](assets/audio/sfx/sfx-cues.json) 的 `mixkit_id` 下载后裁到 `duration_s`，峰值归一到 -6 dBFS。按该许可，音频可嵌入成品视频公开发布，独立音频原件不得放进公开仓库供单独下载，因此 `assets/audio/` 下只入库元数据 JSON。
- 事实边界：成片与配文所述能力均对应本仓库实际实现。LaTeX 转 Word 依赖 `pandoc` 负责正文结构转换，公式编号域与正文公式交叉引用需配合 `--preset` 样张版式预设生成，细节见 [docs/cli.md](../docs/cli.md)。

## 已知限制

- 编辑器截图取自 0.9.0 的界面，工具栏面板按钮上的预览大小不一（issue #104）。修完之后跑一次 `capture_edit.py` 与 `capture_edit.py --euler`，再重渲两版即可，脚本不用改。
- 成片是本地文件，PR 里看不到视频，评审只能看静帧、QA 抽帧与代码。
- 旧版竖屏封面页 `cover.html` 与配乐脚本 `build_music.py` 保留在仓库里，现行流程不再使用。
