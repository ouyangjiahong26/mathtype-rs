# mathtype-rs 宣传片工程

本目录存放 mathtype-rs 的可复现宣传片工程。两版共享同一个开头，后半段按渠道重写：

- 竖屏版 1080 × 1920，20.00 s，主题“一个公式的往返”。
- 横屏版 1920 × 1080，28.00 s，主题“和导师的聊天”。前半段保留 WPS 里双击公式没反应的痛点，后半段用一段真实的论文指导对话，引出 LaTeX 转 Word 后公式仍是 MathType 对象这件事。

横屏版按标识体系的深色角色重排，产品名一律使用 `assets/brand/lockup-dark.svg`。竖屏沿用《Cat Walk》底轨；横屏撤掉音乐，只保留拟音。

## 交付件

位于 [dist/](dist/) 目录：

- `dist/brag.jpg`：1080 × 1920 竖屏正式封面，经 2 倍超采样渲染并缩回，已通过安全区校验。
- `dist/share-copy.txt`：竖屏可直接发布的中文宣传配文。
- `dist/mathtype-rs-promo.mp4`：由 `npm run final` 在本地渲染生成（1080 × 1920 竖屏成片，60 fps、1200 帧、20.00 s，H.264 High、BT.709、TV 范围、`yuv420p`、`moov` 前置，48 kHz 立体声 AAC，整合响度 -14.0 LUFS，真峰值低于 -1.0 dBTP，第 0 帧写入竖屏封面）。
- `dist/brag-landscape.jpg`：1920 × 1080 横屏封面，取横屏版 26.2 s 的收束画面。
- `dist/share-copy-landscape.txt`：横屏可直接发布的中文宣传配文。
- `dist/mathtype-rs-promo-landscape.mp4`：由 `npm run final:landscape` 在本地渲染生成（1920 × 1080 横屏成片，60 fps、1680 帧、28.00 s，封装与色域同竖屏版，第 0 帧写入横屏封面，无音乐底轨，整合响度 -18.0 LUFS）。

按仓库约定，`.mp4` 文件不纳入 Git 跟踪（已由 `promo/.gitignore` 忽略）。

## 目录结构

```text
promo/
├── README.md           # 工程说明、重渲染命令与许可边界
├── .gitignore          # 忽略本地环境、中间渲染、独立音频原件与 mp4 视频
├── package.json        # Node 渲染依赖（playwright-core）与竖屏、横屏快捷脚本
├── package-lock.json
├── index.html          # 竖屏单页渲染工程（window.seek(t) 逐帧计算）
├── landscape.html      # 横屏单页渲染工程（1920 × 1080，28 s，聊天与 LaTeX 直转 Word）
├── cover.html          # 竖屏封面单页渲染工程
├── timeline.json       # 竖屏 20 s 分镜、120 BPM 网格、编辑态、音效时间点
├── timeline-landscape.json # 横屏 28 s 分镜、聊天节点、音效时间点，无音乐底轨
├── assets/
│   ├── audio/          # 节拍与音效元数据（music-measure.json、sfx/sfx-cues.json）
│   ├── editor/         # 真实编辑器 5 态窗口截图与 edit-meta.json
│   ├── fonts/          # Inter、JetBrains Mono 字体与 SIL OFL 许可
│   ├── formulas/       # 修改前后的正态分布公式 SVG 与 TeX 源码
│   ├── thesis/         # 按 docx 参数重排的论文页、公式预览图、main.tex、thesis-school.docx
│   └── ui/             # 加载项按钮 SVG、LaTeX 与 Word 格式标志、NOTICE
├── scripts/
│   ├── render.js       # 静帧、QA、30 fps 草稿、180 fps 子帧混合 60 fps 成片渲染
│   ├── render_cover.js # 竖屏封面 2 倍超采样渲染与安全区校验
│   ├── build_music.py  # 竖屏配乐剪辑、120 BPM 拉伸、节拍校准
│   ├── build_mix.py    # 拟音派生与混音，可指定时间线、底轨、时长和响度
│   ├── make_assets.py  # 由 mathtype-rs 生成公式 SVG 与加载项按钮矢量
│   ├── capture_edit.py # 在 Xvfb 上驱动真实编辑器截取 5 个编辑态
│   ├── draw_icons.py   # 加载项矢量图标定义
│   ├── xvfb_editor.py  # 私有 Xvfb 虚拟显示与 XTEST 按键驱动
│   └── verify_final.py # 通用成片核验，按尺寸、帧数与切点切换横竖屏
└── dist/               # 交付件（封面与配文入库，mp4 成片本地生成且被 Git 忽略）
```

标识图形来自仓库根目录的 `assets/brand/`，色板角色见 `docs/brand/tokens.css`。渲染脚本以 `/brand/` 路由直接提供成品 SVG，不把图形复制进 `promo/`。

## 分镜摘要

### 竖屏版

全片时长 20.00 s，按 120 BPM（每拍 0.5 s，每小节 2.0 s）踩拍编排，完整时间点见 [timeline.json](timeline.json)：

| 镜头 | 时间 | 画面内容 |
| --- | --- | --- |
| 1 卡住 | 0.0～3.5 s | 论文页推近至公式 (3.1)，在 WPS 与 Linux 语境下双击公式无响应、褪灰 |
| 2 黑场间隔 | 3.5～4.0 s | 音乐下潜收束，制造前后反差 |
| 3 产品与三大亮点 | 4.0～7.0 s | 揭示 `mathtype-rs`，依次展示独立可视化编辑、LaTeX 直转 Word（不用先转 PDF）、原样写回 MathType 三张亮点卡 |
| 4 点一下 能改了 | 7.0～9.0 s | 回到论文页，展开加载项工具栏并点击“编辑公式”，公式离纸抬起 |
| 5 真实编辑器直接改 | 9.0～11.0 s | 切入真实编辑器窗口，按拍逐键将 `f(x)` 修改为 `f(x; μ, σ)` 并保存 |
| 6 原样写回 | 11.0～14.0 s | 改好的公式落回原位槽，编号 (3.1) 与正文引用同步高亮，标注原样写回 |
| 7 平台推切 | 14.0～16.0 s | 逐拍推切 Windows、Linux、WPS |
| 8 收束与标语 | 16.0～20.0 s | 公式描边填充收束为产品名与标语，末尾淡出至页底色 |

### 横屏版

横屏版 28.00 s，改用第二个业务场景：学生把论文初稿 PDF 发给导师，导师要求用 Word 交格式稿，并且公式必须是 MathType 格式。学生嘴上答应，心里却没底，随后由 `mathtype-rs` 接住这个任务。完整音效时间点见 [timeline-landscape.json](timeline-landscape.json)。

| 镜头 | 时间 | 画面内容 |
| --- | --- | --- |
| 1 卡住 | 0.0～3.5 s | 沿用竖屏第一幕：WPS 里双击公式没反应，正文与公式一起褪灰 |
| 2 间歇 | 3.5～4.0 s | 0.5 s 无声呼吸口 |
| 3 和导师的聊天 | 4.0～13.5 s | 右侧聊天窗口：先发 PDF，再发“报告老师，我已经将论文初稿写好，请您审阅”；导师回复“用 Word 调好格式发给我，公式要用 MathType 格式的，不要用 Word 自带公式格式，PDF 批注不太方便”；学生回复“明白，老师，我去处理一下。”随后聊天压暗，左侧浮出内心独白“LaTeX 转 Word 可以，公式怎么变成 MathType 格式？” |
| 4 LaTeX 直转 Word | 13.5～16.0 s | 产品名与“公式，还是 MathType”落定，右侧流程卡用官方 LaTeX 字标与 Word 文件图标说明 `main.tex` 转成 `论文.docx`，公式仍是可编辑的 MathType 对象 |
| 5 编辑器直接改 | 16.0～19.0 s | 切入真实编辑器窗口，按拍逐键将 `f(x)` 修改为 `f(x; μ, σ)` 并保存 |
| 6 原样写回 | 19.0～21.5 s | 改好的公式飞回论文页原位槽，编号 (3.1) 与正文引用同步高亮，标注原样写回 |
| 7 平台推切 | 21.5～23.5 s | 逐拍推切 Windows、Linux、WPS |
| 8 收束与标语 | 23.5～28.0 s | 公式描边收束为横排暗色组合、标语与平台行，末尾淡出至页底色 |

聊天段的四条文本按真实对话保留：

- 学生：“报告老师，我已经将论文初稿写好，请您审阅”
- 导师：“用 Word 调好格式发给我，公式要用 MathType 格式的，不要用 Word 自带公式格式，PDF 批注不太方便”
- 学生：“明白，老师，我去处理一下。”
- 内心：“LaTeX 转 Word 可以，公式怎么变成 MathType 格式？”

横屏版的构图规则：

- 第 1、6 镜为左侧文字、右侧论文页。纸面在面板内推近，左缘用页底色渐变收边，避免硬切正文。正文是小四 12 pt，公式也按 12 pt 排版，不按 133.6 pt 的嵌入框宽度缩放，否则公式只剩 10.55 pt。
- 第 3 镜聊天窗口固定在右侧，消息按真实顺序逐条出现。导师长消息停留约 3.2 s，保证能读完。内心独白出现在左侧，与压暗的聊天窗口并置。
- 第 4 镜直接使用横排暗色组合。LaTeX 字标由 TeX Live 的 `\LaTeX` 排版后转路径，Word 使用 Microsoft Fluent 的 `docx_64x64` 文件图标。两枚标志只用于说明格式，来源与商标边界见 [assets/ui/NOTICE](assets/ui/NOTICE)。
- 第 5 镜编辑器窗口占满标题安全区，按拍逐键替换五张真实窗口截图。
- 第 7 镜左侧是大号平台名，右侧裁取论文页的上部，保留公式与编号。
- 第 8 镜先以描边公式引入，再收束到横排暗色组合、标语与平台行。成品画面不出现公式与标识同权重的叠放。

横屏版的颜色只使用深色角色：页底 `#0B1220`、面 `#141C2B`、墨 `#E9EFF4`、次级 `#9AA7B4`、线 `#22303F`；纸面为 `#FBFAF7`，公式墨色为 `#032550`。银色只出现在标识记号的渐变里。编号核验使用通过色 `#6FBF8E`，不再使用旧紫色。

横屏版没有音乐底轨，只保留 8 组拟音：无效双击、聊天窗口、消息、输入、翻页、落纸、平台推切、结尾重音。混音目标为 -18.0 LUFS，真峰值低于 -1.0 dBTP。

## 本地重渲染

### 环境要求

- Node.js 与 `playwright-core`（在 `promo/` 下执行 `npm ci` 或 `npm install`），以及本机 Chrome（默认 `/usr/bin/google-chrome`，可用环境变量 `CHROME_PATH` 覆盖）。
- 系统需安装 `Noto Sans CJK SC` 字体（默认读取 `/usr/share/fonts/opentype/noto`，可用 `SYS_FONTS_DIR` 覆盖）。
- Python 3.12 及依赖（`numpy`、`scipy`、`librosa`、`soundfile`、`pillow`、`imageio-ffmpeg`、`python-xlib`），以及带 `libx264` 与 `rubberband` 的 FFmpeg（可用 `FFMPEG_BIN` 覆盖，脚本也会自动查找 `promo/.venv` 或系统 `PATH`）。
- 横屏版需要仓库根目录的 `assets/brand/lockup-dark.svg` 与 `docs/brand/tokens.css`。

### 常用命令

以下命令在 `promo/` 目录下运行：

```bash
# 重新渲染竖屏封面并做安全区校验
npm run cover

# 抽取竖屏定调静帧并做安全区审计（输出到 out/stills/）
npm run stills

# 抽取竖屏全片 QA 关键帧与安全区报告（输出到 out/qa/）
npm run qa

# 渲染 30 fps 竖屏草稿视频（输出到 out/draft-30fps.mp4）
npm run draft

# 180 fps 子帧运动模糊渲染 60 fps 竖屏成片并写入封面为第 0 帧
npm run final

# 核验 dist/mathtype-rs-promo.mp4 的封装、解码、响度、首末帧
python3 scripts/verify_final.py
```

横屏版：

```bash
# 重建横屏拟音混音（无音乐底轨，28 s，-18.0 LUFS）
npm run audio:landscape

# 渲染横屏封面 dist/brag-landscape.jpg
npm run cover:landscape

# 抽取横屏定调静帧并做 5% 标题安全区审计（输出到 out/stills-landscape/）
npm run stills:landscape

# 抽取横屏全片 QA 关键帧（输出到 out/qa-landscape/）
npm run qa:landscape

# 渲染 30 fps 横屏草稿视频（输出到 out/draft-landscape-30fps.mp4）
npm run draft:landscape

# 180 fps 子帧运动模糊渲染 60 fps 横屏成片
npm run final:landscape

# 核验横屏成片的封装、解码、响度、首末帧与切点
npm run verify:landscape
```

`npm run final:landscape` 读取 `dist/brag-landscape.jpg` 作为第 0 帧，所以先运行 `npm run cover:landscape`。横屏的草稿与成片脚本显式读取 `assets/audio/mix-master-landscape.wav`；音频缺失时成片渲染会失败，不会自动退回竖屏混音。

如需在本地重做视觉素材或重混音轨：

```bash
# 需先在仓库根目录构建 target/release/mathtype-rs
python3 scripts/make_assets.py
python3 scripts/capture_edit.py

# 竖屏底轨与混音（需先放好 Mixkit #371 原件）
.venv/bin/python scripts/build_music.py
.venv/bin/python scripts/build_mix.py

# 横屏拟音混音（无音乐底轨）
.venv/bin/python scripts/build_mix.py --timeline timeline-landscape.json --duration 28 --music none --lufs -18 --out assets/audio/mix-master-landscape.wav
```

## 素材来源与许可边界

- 标识：横屏版直接引用 `assets/brand/lockup-dark.svg`，记号与字标都已转路径，不依赖查看者安装字体；颜色按 `docs/brand/tokens.css` 的角色取值。标记不重画、不改渐变次序、不加投影。
- 格式标志：`assets/ui/latex-logo.svg` 由 TeX Live 的 `\LaTeX` 排版后经 `pdftocairo` 转成路径；`assets/ui/word-docx.png` 取自 Microsoft Fluent 文件类型图标 `docx_64x64.png`。两枚标志只用于说明 LaTeX 与 Word 文档格式，不用于标识 mathtype-rs 自身，也不表示 LaTeX Project 或 Microsoft 对产品的背书，权利归各自所有者，来源与边界见 [assets/ui/NOTICE](assets/ui/NOTICE)。
- 字体：`assets/fonts/` 下的 Inter 与 JetBrains Mono 均为 SIL OFL 1.1 许可，许可原文已同目录附带。中文使用系统安装的 Noto Sans CJK SC。不得引用仓库 `assets/fonts/mathtype/` 下的字体。
- 界面与公式素材：论文样张、公式 SVG、真实编辑器截图均由本仓库构建的 `mathtype-rs` 实际运行生成。
- 音频素材：竖屏底轨是 Mixkit #371《Cat Walk》（Arulo），原件放在 `assets/audio/cat-walk-src.mp3`，下载地址为 `https://assets.mixkit.co/music/371/371.mp3`。横屏不使用音乐底轨。两版音效使用 Mixkit Sound Effects Free License 的 8 个音效，按 [sfx-cues.json](assets/audio/sfx/sfx-cues.json) 的 `mixkit_id` 下载后裁到 `duration_s`，把峰值归一到 -6 dBFS，再放入 `assets/audio/sfx/`。按 Mixkit 免费许可要求，音频可嵌入成品视频公开发布，但独立音频原件不得放进公开仓库供单独下载，因此 `assets/audio/` 下仅入库元数据 JSON，所有 `.mp3` 与 `.wav` 文件由 `promo/.gitignore` 忽略。
- 事实边界：成片与配文所述能力均对应本仓库实际实现。其中 LaTeX 转 Word 依赖 `pandoc` 负责正文结构转换，公式编号域与正文公式交叉引用需配合 `--preset` 样张版式预设生成，细节见 [docs/cli.md](../docs/cli.md)。
