# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#授權)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## 簡介

mathtype-rs 是 MathType 公式的讀寫工具。它提供桌面編輯器、Word 與 WPS 增益集、LibreOffice 擴充套件和命令列，公式按 MathType 原生格式寫回文件，也能與 LaTeX、MathML、OMML 互轉。現有文件裡的公式保持可編輯，公式編號與內文交叉參照不因編輯而失效。

## 業務情境

### 在 WPS 或 Linux 裡修改現有的 MathType 公式

WPS 或 Linux 上的文件開啟後，雙擊 MathType 公式沒有反應，一個符號都改不了。裝上 mathtype-rs，在工具列點“编辑公式”，桌面編輯器開啟選取的公式，改完按 Ctrl+S 寫回原位置。Windows 上的 Word 與 WPS、三個系統上的 LibreOffice 還可以雙擊公式直接進入編輯器，Word 要以完整模式安裝。Linux 版 WPS 沒有物件啟動機制，入口只有工具列按鈕。

寫回的是 MathType 原生格式，物件寫 `Equation.DSMT4`，預覽圖、尺寸與垂直位置按原樣保留。編號寫的是 MathType 的功能變數，參照寫的是指向編號書籤的 REF 功能變數。MathType 使用者拿到文件照樣雙擊就能改。

### 把 LaTeX 論文轉成可編輯的 Word 文件

用 LaTeX 寫完論文要交 Word 版，不用先編成 PDF 再找工具轉換。mathtype-rs 直接把 LaTeX 原始碼轉成 docx，公式是可編輯的 MathType 物件，編號與交叉參照一併保留。

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

版面按 `school-thesis` 預設或只寫差異的 INI 檔案排，`\input` 遞迴展開，預設鍵與可設定項見 [docs/cli.md](docs/cli.md)。

### 其它命令列能力

| 能力 | 指令或入口 |
| --- | --- |
| 單一公式互轉 | `mathtype-rs '\frac{a}{b}' --to omml`，目標可取 `latex`、`mathml`、`omml`、`mtef`、`svg`、`png`、`emf`、`eps` |
| 整份文件批次轉換 | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| 公式編號與交叉參照 | `mathtype-rs number doc.docx --style chapter --side right` 與 `mathtype-rs crossref doc.docx --to 2` |
| 章節斷點 | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| 重設公式偏好設定 | `mathtype-rs format-equations doc.docx --preset compact` |
| 匯出網頁 | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| 剪貼簿互通 | `mathtype-rs clip-copy` 與 `mathtype-rs clip-paste` |
| 本機轉換服務 | `mathtype-rs --serve`，臨時連接埠加探索檔案與權杖，WPS 增益集與 LibreOffice 擴充套件經它呼叫，Word 增益集的公式指令不經它，只在“检查转换服务”時探活 |

指令的全部參數、預設值、字型設定與 LaTeX 到 docx 的預設鍵見 [docs/cli.md](docs/cli.md)。

## 編輯器與增益集

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="桌面編輯器" width="430"><br>桌面編輯器</td>
    <td><img src="docs/images/wps-addin.png" alt="WPS 增益集" width="430"><br>WPS 增益集，功能區“MathType-rs”</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="LibreOffice 擴充套件" width="430"><br>LibreOffice 擴充套件，“工具”旁的“MathType-rs”功能表</td>
    <td><img src="docs/images/word-addin.png" alt="Word 增益集" width="430"><br>Word 增益集，功能區“MathType-rs”</td>
  </tr>
</table>

截圖中的 Microsoft Word、WPS Office 與 LibreOffice 介面及商標歸各自權利人所有，僅用於說明增益集在宿主中的位置。

## 安裝

從 [GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases) 下載對應平台的產物。各平台的安裝步驟、解除安裝與常見問題見[專案首頁的安裝一節](https://ouyangjiahong26.github.io/mathtype-rs/#install)與各版本 Release 說明的“安裝”部分，來源檔案在 [docs/releases](docs/releases)。下面只列入口。

| 平台 | 產物 | 內容 |
| --- | --- | --- |
| Windows x64 與 ARM64 | `mathtype-rs-<版本>-windows-<架構>-setup.exe`，或同名 `.zip`，解壓縮後執行 `install.ps1` | 編輯器、Word 增益集、OLE 物件伺服器、WPS 增益集與 LibreOffice 擴充套件 |
| Linux amd64 與 arm64 | `mathtype-rs_<版本>_<架構>.deb`，或 `mathtype-rs-<版本>-linux-<架構>.tar.gz`，解壓縮後執行 `apps/wps-addin/install-linux.sh` | 編輯器、WPS 增益集檔案、LibreOffice 擴充套件與轉換橋使用者單元 |
| macOS Apple Silicon | `mathtype-rs-<版本>-macos-arm64.tar.gz`，步驟見套件內 `README.txt` | 編輯器、命令列與 LibreOffice 擴充套件 |

`<架構>` 在 Windows 取 `x64` 或 `arm64`，在 Linux 取 `amd64` 或 `arm64`。

Windows 建議在 PowerShell 裡一行安裝，指令碼下載最新發布套件，按 `SHA256SUMS` 核對後安裝，預設精簡模式：

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

精簡模式按目前使用者安裝，不註冊 OLE 物件伺服器，Word 裡不能插入與雙擊編輯公式。完整模式需要系統管理員權限，參數經指令碼區塊傳入：

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

指令碼原始碼在 [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1)。安裝套件沒有數位簽章，手動下載執行時 SmartScreen 會攔截一次，處理步驟見專案首頁。一行安裝的檔案由指令碼直接下載，不經過瀏覽器。winget 通道見 [docs/winget.md](docs/winget.md)。

Linux 用 deb：

```bash
sudo apt install ./mathtype-rs_<版本>_<架構>.deb
mathtype-rs-install-addons   # 為目前使用者註冊 WPS 增益集與 LibreOffice 擴充套件
```

從原始碼簽出安裝增益集、各宿主的平台差異與常見問題見 [docs/wps-addin-install.md](docs/wps-addin-install.md)、[docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md) 與 [docs/word-addin-install.md](docs/word-addin-install.md)。

### 平台邊界

| 項目 | 現況 |
| --- | --- |
| 雙擊進入編輯器 | Windows 上的 Word 與 WPS、三個系統上的 LibreOffice 都可以，Word 要以完整模式安裝。Linux 版 WPS 沒有 COM 與類別註冊機制，`ole-server` 只在 Windows 執行，雙擊打不開編輯器，入口是工具列的“编辑公式”按鈕，實測見 [docs/wps-activation-report.md](docs/wps-activation-report.md) |
| 插入公式 | 不關閉文件，也不要求先儲存。增益集讓轉換橋生成單段 docx，再由宿主插入游標處，未儲存的內容不受影響 |
| 編號重設、章節斷點、交叉參照 | 依磁碟檔案改寫，寫回時短暫關閉再重新開啟，要求文件已儲存 |
| 圖形編輯器 | 需要桌面環境與 OpenGL，Linux 上走 Wayland 或 X11 |
| Windows ARM64 | 安裝套件要求 Windows 11 ARM64 並支援 x64 模擬。編輯器與轉換橋是原生 ARM64，Word 增益集與 OLE 物件伺服器保持 x64，由 ARM64EC 的 Office 與 WPS 載入。編輯器用 OpenGL 3.3 及以上，裝置驅動程式不提供時安裝微軟的 OpenGL/OpenCL/Vulkan 相容性套件。取捨見 [ADR 0019](docs/adr/0019-arm64-release-artifacts.md) |
| macOS | Word for Mac 不支援 COM 增益集，Word 增益集與 OLE 物件伺服器不在 macOS 範圍內。WPS for Mac 的 JS 增益集入口尚未驗證，套件不含 WPS 增益集。產物未簽署與公證，首次執行時依 Gatekeeper 提示處理，見套件內 `README.txt` |

## 從原始碼編譯

需要 Rust 1.85 及以上，edition 2024。編輯器與命令列：

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

也可以用 `cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs` 安裝到 PATH。

三個增益集分開建置：Word 增益集與物件伺服器要在 Windows 上編譯，WPS 增益集是 `apps/wps-addin` 的指令碼與功能區檔案，LibreOffice 擴充套件用 `python3 apps/libreoffice-addin/build_oxt.py` 封裝。安裝套件與 deb 由 `ci/release/` 下的三個封裝指令碼建置。

預設建置不含 MathType 的 Euclid 字母面，預覽回退到 Latin Modern Math。需要與 MathType 一致的預覽時，執行 `tools/fetch-fonts.sh`（Windows 用 `tools\fetch-fonts.ps1`）從本機 MathType 安裝取得字型，再以 `euclid-fonts` 功能建置，用 `--font-report` 核對五個字母面的來源。字型目錄由 `MATHTYPE_RS_FONT_DIR` 指定，用法見指令碼開頭。字型不隨倉庫散布，邊界見 [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)。

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## 文件

專案首頁、教學與下列文件目前只有中文版。

| 文件 | 內容 |
| --- | --- |
| [專案首頁](https://ouyangjiahong26.github.io/mathtype-rs/) | 產品入口、四步寫回、能力與證據、安裝與平台 |
| [從 LaTeX 到 docx 教學](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | 四階段教學，站內子路徑 |
| [docs/cli.md](docs/cli.md) | 命令列全部參數與範例 |
| [docs/architecture.md](docs/architecture.md) | 設計約束、crate 地圖、格式互通、宿主整合、物件儲存 |
| 增益集安裝文件 | [WPS（Windows）](docs/wps-addin-install.md)、[WPS（Linux）](docs/wps-addin-linux-install.md)、[Word](docs/word-addin-install.md) 的手動安裝、驗證、解除安裝與常見問題 |
| [docs/testing.md](docs/testing.md) | 驗證命令、外部相依套件、CI |
| [docs/releases](docs/releases) | 各版本 Release 說明的來源檔案 |
| [docs/adr](docs/adr) | 架構決策記錄 |
| [docs/templates](docs/templates) | 文件、ADR、註解、提交訊息的骨架 |
| [GLOSSARY.md](GLOSSARY.md) | 領域詞彙，提到領域概念時以它為準 |
| [AGENTS.md](AGENTS.md) | 協作與寫作約定 |

## 貢獻指南

協作與寫作約定見 [AGENTS.md](AGENTS.md)，issue、PR 與分支規則見 [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md)，驗證命令與 CI 見 [docs/testing.md](docs/testing.md)。

## 致謝

字型：

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math)：`mt-render` 隨套件散布的數學字型，授權條款原文見 [third-party-licenses](third-party-licenses/README.md)。
- MathType 的 Euclid Math One、Euclid Math Two、Euclid Fraktur 與粗體變體：不放在原始碼倉庫與 crate 原始碼套件裡，也不單獨散布。發布建置內嵌五個字母面，字型存放於私有倉庫，來源與範圍見 `assets/fonts/mathtype/NOTICE`，邊界見 [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)。
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk)：`mt-render` 測試用的漢字子集 `crates/mt-render/tests/data/cjk-subset.otf`，採用 SIL Open Font License 1.1，來源與授權條款原文見同目錄 `NOTICE`。

相依套件：

- [quick-xml](https://github.com/tafia/quick-xml)：`mt-mathml` 與 `mt-omml` 用它剖析不可信的 XML。
- [cfb](https://github.com/mdsteele/rust-cfb)：`mt-mtef` 用它讀寫 OLE 複合檔案容器。
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser)：從字型檔案讀取字形輪廓與度量。
- [png](https://github.com/image-rs/image-png)：`mt-render` 用它做 PNG 編碼。
- [eframe 與 egui](https://github.com/emilk/egui)：桌面編輯器的視窗與即時模式介面。
- [windows-rs](https://github.com/microsoft/windows-rs)：`ole-server` 與 `word-addin` 的 COM 與 OLE 互通。

## 授權

程式碼採用 MIT OR Apache-2.0，全文見 [LICENSE-MIT](LICENSE-MIT) 與 [LICENSE-APACHE](LICENSE-APACHE)。原始網址為 <https://opensource.org/license/mit> 與 <https://www.apache.org/licenses/LICENSE-2.0.txt>。

Latin Modern Math 隨 `mt-render` 散布，採用 GUST Font License 1.0 與 LPPL 1.3c。兩份原文保存在 [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt) 與 [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt)。原始網址為 <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> 與 <https://mirrors.ctan.org/macros/latex/base/lppl.txt>。

MathType 的 Euclid 字型依 MathType for Office Tools EULA 使用。授權合約原文的 PDF 保存在 [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf)，[同目錄純文字](third-party-licenses/MathType-EULA-2026.txt) 是從該 PDF 擷取的檢索用副本。原始網址為 <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement>。字型不放在原始碼倉庫與 crate 原始碼套件裡，也不單獨散布，不得修改。發布建置按 EULA 2.4.2 隨二進位檔內嵌五個字母面，字型存放於私有倉庫，邊界見 [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)。
