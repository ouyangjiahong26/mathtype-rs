# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#ライセンス)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## 概要

mathtype-rs は MathType 数式の読み書きツールです。デスクトップエディタ、Word と WPS のアドイン、LibreOffice 拡張機能、コマンドラインを提供し、数式は MathType ネイティブ形式で文書に書き戻され、LaTeX、MathML、OMML との相互変換もできます。既存の文書の数式は編集可能なまま保たれ、数式番号と本文の相互参照も編集によって失効しません。

## 利用シーン

### WPS や Linux で既存の MathType 数式を編集する

WPS や Linux では文書を開いても MathType 数式をダブルクリックしても何も起こらず、記号一つも変更できません。mathtype-rs をインストールし、ツールバーの「Edit Equation」をクリックすると、デスクトップエディタが選択中の数式を開き、編集後に Ctrl+S を押すと元の位置に書き戻されます。Windows 上の Word と WPS、3 つの OS 上の LibreOffice では、数式をダブルクリックして直接エディタを開くこともできます。Word はフルモードでインストールする必要があります。Linux 版 WPS にはオブジェクトのアクティベーション機構がなく、入口はツールバーのボタンのみです。

書き戻されるのは MathType ネイティブ形式で、オブジェクトには `Equation.DSMT4` を書き込み、プレビュー画像、サイズ、垂直位置は元のまま保たれます。番号は MathType のフィールドとして書き込み、参照は番号のブックマークを指す REF フィールドとして書き込みます。MathType ユーザーがその文書を受け取っても、これまでどおりダブルクリックで編集できます。

### LaTeX の論文を編集可能な Word 文書に変換する

LaTeX で書いた論文を Word 版で提出するとき、いったん PDF にコンパイルしてから変換ツールを探す必要はありません。mathtype-rs は LaTeX ソースを直接 docx に変換し、数式は編集可能な MathType オブジェクトになり、番号と相互参照も併せて保たれます。

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

組み方は `school-thesis` プリセット、または差分のみを記述した INI ファイルに従います。`\input` は再帰的に展開されます。プリセットのキーと設定可能な項目は [docs/cli.md](docs/cli.md) を参照してください。

### その他のコマンドライン機能

| 機能 | コマンドまたは入口 |
| --- | --- |
| 単一の数式の相互変換 | `mathtype-rs '\frac{a}{b}' --to omml`。変換先は `latex`、`mathml`、`omml`、`mtef`、`svg`、`png`、`emf`、`eps` から選べます |
| 文書全体の一括変換 | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| 数式番号と相互参照 | `mathtype-rs number doc.docx --style chapter --side right` と `mathtype-rs crossref doc.docx --to 2` |
| 章・節の区切り | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| 数式の書式設定の再適用 | `mathtype-rs format-equations doc.docx --preset compact` |
| Web ページのエクスポート | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| クリップボードの連携 | `mathtype-rs clip-copy` と `mathtype-rs clip-paste` |
| ローカル変換サービス | `mathtype-rs --serve`。一時ポートに加えて検出ファイルとトークンを使います。WPS アドインと LibreOffice 拡張機能はこれを経由して呼び出し、Word アドインは数式コマンドでは経由せず、「Check Conversion Service」でのみ確認します |

コマンドの全引数、既定値、フォント設定、LaTeX から docx への変換のプリセットキーは [docs/cli.md](docs/cli.md) を参照してください。

## エディタとアドイン

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="デスクトップエディタ" width="430"><br>デスクトップエディタ</td>
    <td><img src="docs/images/wps-addin.png" alt="WPS アドイン" width="430"><br>WPS アドイン、リボンの「MathType-rs」タブ</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="LibreOffice 拡張機能" width="430"><br>LibreOffice 拡張機能、「ツール」の横の「MathType-rs」メニュー</td>
    <td><img src="docs/images/word-addin.png" alt="Word アドイン" width="430"><br>Word アドイン、リボンの「MathType-rs」タブ</td>
  </tr>
</table>

スクリーンショットに写っている Microsoft Word、WPS Office、LibreOffice のインターフェースと商標は各権利者に帰属します。アドインがホストアプリケーションのどこに配置されるかを示すためだけに使用しています。

## インストール

[GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases) から利用するプラットフォームの成果物をダウンロードします。各プラットフォームのインストール手順、アンインストール、よくある質問は[プロジェクトホームページのインストールの節](https://ouyangjiahong26.github.io/mathtype-rs/#install)と各バージョンの Release ノートの「インストール」の部分を参照してください。ソースファイルは [docs/releases](docs/releases) にあります。以下には入口のみを示します。

| プラットフォーム | 成果物 | 内容 |
| --- | --- | --- |
| Windows x64 と ARM64 | `mathtype-rs-<バージョン>-windows-<アーキテクチャ>-setup.exe`、または同名の `.zip`。展開後に `install.ps1` を実行します | エディタ、Word アドイン、OLE オブジェクトサーバー、WPS アドイン、LibreOffice 拡張機能 |
| Linux amd64 と arm64 | `mathtype-rs_<バージョン>_<アーキテクチャ>.deb`、または `mathtype-rs-<バージョン>-linux-<アーキテクチャ>.tar.gz`。展開後に `apps/wps-addin/install-linux.sh` を実行します | エディタ、WPS アドインのファイル、LibreOffice 拡張機能、変換ブリッジの systemd ユーザー unit |
| macOS Apple Silicon | `mathtype-rs-<バージョン>-macos-arm64.tar.gz`。手順はパッケージ内の `README.txt` を参照してください | エディタ、コマンドライン、LibreOffice 拡張機能 |

`<アーキテクチャ>` は Windows では `x64` または `arm64`、Linux では `amd64` または `arm64` になります。

Windows では PowerShell で 1 行だけでインストールする方法を推奨します。スクリプトが最新のリリースパッケージをダウンロードし、`SHA256SUMS` で検証してからインストールします。既定はコンパクトモードです。

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

コンパクトモードは現在のユーザー向けにインストールし、OLE オブジェクトサーバーを登録しないため、Word で数式を挿入したり、ダブルクリックで編集したりすることはできません。フルモードには管理者権限が必要で、引数はスクリプトブロック経由で渡します。

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

スクリプトのソースは [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1) にあります。インストーラーにはデジタル署名がないため、手動でダウンロードして実行すると SmartScreen に一度ブロックされます。対処手順はプロジェクトホームページを参照してください。1 行インストールで使うファイルはスクリプトが直接ダウンロードし、ブラウザーを経由しません。winget のチャンネルは [docs/winget.md](docs/winget.md) を参照してください。

Linux では deb を使います。

```bash
sudo apt install ./mathtype-rs_<バージョン>_<アーキテクチャ>.deb
mathtype-rs-install-addons   # 現在のユーザーに WPS アドインと LibreOffice 拡張機能を登録します
```

ソースのチェックアウトからアドインをインストールする方法、各ホストのプラットフォームごとの差異、よくある質問は [docs/wps-addin-install.md](docs/wps-addin-install.md)、[docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md)、[docs/word-addin-install.md](docs/word-addin-install.md) を参照してください。

### プラットフォームの境界

| 項目 | 現状 |
| --- | --- |
| ダブルクリックでエディタを開く | Windows 上の Word と WPS、3 つの OS 上の LibreOffice で可能です。Word はフルモードでインストールする必要があります。Linux 版 WPS には COM とクラス登録の仕組みがなく、`ole-server` は Windows でのみ動作するため、ダブルクリックではエディタを開けません。入口はツールバーの「Edit Equation」ボタンです。実測結果は [docs/wps-activation-report.md](docs/wps-activation-report.md) を参照してください |
| 数式の挿入 | 文書を閉じず、先に保存する必要もありません。アドインが変換ブリッジに 1 段落だけの docx を生成させ、ホストがそれをカーソル位置に挿入します。未保存の内容には影響しません |
| 番号のリセット、章・節の区切り、相互参照 | ディスク上のファイルを書き換えます。書き戻すときに文書を一度閉じて開き直すため、文書が保存済みである必要があります |
| GUI エディタ | デスクトップ環境と OpenGL が必要です。Linux では Wayland または X11 を使います |
| Windows ARM64 | インストーラーは Windows 11 ARM64 と x64 エミュレーションのサポートを要求します。エディタと変換ブリッジはネイティブ ARM64 で、Word アドインと OLE オブジェクトサーバーは x64 のままで、ARM64EC の Office と WPS から読み込まれます。エディタは OpenGL 3.3 以上を使い、デバイスドライバーが提供していない場合は Microsoft の OpenGL/OpenCL/Vulkan 互換パッケージをインストールします。判断の経緯は [ADR 0019](docs/adr/0019-arm64-release-artifacts.md) を参照してください |
| macOS | Word for Mac は COM アドインに対応していないため、Word アドインと OLE オブジェクトサーバーは macOS の範囲外です。WPS for Mac の JS アドインの入口は検証しておらず、パッケージに WPS アドインは同梱しません。成果物は署名も公証もされていないため、初回実行時は Gatekeeper の指示に従ってください。詳しくはパッケージ内の `README.txt` を参照してください |

## ソースからビルド

Rust 1.85 以上と edition 2024 が必要です。エディタとコマンドラインは次のようにビルドします。

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

`cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs` で PATH の通った場所にインストールすることもできます。

3 つのアドインは別々にビルドします。Word アドインとオブジェクトサーバーは Windows 上でコンパイルする必要があります。WPS アドインは `apps/wps-addin` のスクリプトとリボンのファイルで、LibreOffice 拡張機能は `python3 apps/libreoffice-addin/build_oxt.py` でパッケージングします。インストーラーと deb は `ci/release/` 配下の 3 つのパッケージングスクリプトでビルドします。

既定のビルドには MathType の Euclid アルファベットフェイスが含まれず、プレビューは Latin Modern Math にフォールバックします。MathType と同じプレビューが必要な場合は、`tools/fetch-fonts.sh`（Windows では `tools\fetch-fonts.ps1`）を実行してこのコンピューターの MathType インストールからフォントを取得し、`euclid-fonts` feature を有効にしてビルドし、`--font-report` で 5 つのアルファベットフェイスの入手元を確認します。フォントディレクトリは `MATHTYPE_RS_FONT_DIR` で指定します。使い方はスクリプトの先頭を参照してください。フォントはリポジトリと一緒には配布されません。境界は [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md) を参照してください。

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## ドキュメント

プロジェクトホームページ、チュートリアル、および以下のドキュメントは現在中国語版のみです。

| ドキュメント | 内容 |
| --- | --- |
| [プロジェクトホームページ](https://ouyangjiahong26.github.io/mathtype-rs/) | 製品の入口、4 ステップの書き戻し、機能と根拠、インストールとプラットフォーム |
| [LaTeX から docx へのチュートリアル](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | 4 段階構成のチュートリアル。サイト内のサブパスにあります |
| [docs/cli.md](docs/cli.md) | コマンドラインの全引数と使用例 |
| [docs/architecture.md](docs/architecture.md) | 設計上の制約、crate マップ、フォーマット間の相互変換、ホストへの統合、オブジェクトの格納 |
| アドインのインストールドキュメント | [WPS（Windows）](docs/wps-addin-install.md)、[WPS（Linux）](docs/wps-addin-linux-install.md)、[Word](docs/word-addin-install.md) の手動インストール、検証、アンインストール、よくある質問 |
| [docs/testing.md](docs/testing.md) | 検証コマンド、外部依存、CI |
| [docs/releases](docs/releases) | 各バージョンの Release ノートのソースファイル |
| [docs/adr](docs/adr) | アーキテクチャ決定記録 |
| [docs/templates](docs/templates) | ドキュメント、ADR、コメント、コミットメッセージの雛形 |
| [GLOSSARY.md](GLOSSARY.md) | ドメイン用語。ドメイン概念に言及するときはこれを正とします |
| [AGENTS.md](AGENTS.md) | 共同作業と文章作成の規約 |

## コントリビューション

共同作業と文章作成の規約は [AGENTS.md](AGENTS.md)、issue、PR、ブランチの規則は [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md)、検証コマンドと CI は [docs/testing.md](docs/testing.md) を参照してください。

## 謝辞

フォントは次のとおりです。

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math)。`mt-render` がパッケージに同梱して配布する数式フォントです。ライセンスの原文は [third-party-licenses](third-party-licenses/README.md) を参照してください。
- MathType の Euclid Math One、Euclid Math Two、Euclid Fraktur とそのボールド体。ソースリポジトリと crate のソースパッケージには置かず、単体でも配布しません。リリースビルドには 5 つのアルファベットフェイスが埋め込まれ、フォントは非公開リポジトリに保管しています。入手元と範囲は `assets/fonts/mathtype/NOTICE`、境界は [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md) を参照してください。
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk)。`mt-render` のテストで使う漢字サブセット `crates/mt-render/tests/data/cjk-subset.otf` で、SIL Open Font License 1.1 を採用しています。入手元とライセンスの原文は同ディレクトリの `NOTICE` を参照してください。

依存関係は次のとおりです。

- [quick-xml](https://github.com/tafia/quick-xml)。`mt-mathml` と `mt-omml` が信頼できない XML の解析に使います。
- [cfb](https://github.com/mdsteele/rust-cfb)。`mt-mtef` が OLE 複合ファイルコンテナーの読み書きに使います。
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser)。フォントファイルからグリフの輪郭とメトリクスを読み取ります。
- [png](https://github.com/image-rs/image-png)。`mt-render` が PNG のエンコードに使います。
- [eframe と egui](https://github.com/emilk/egui)。デスクトップエディタのウィンドウと即時モードのインターフェースです。
- [windows-rs](https://github.com/microsoft/windows-rs)。`ole-server` と `word-addin` の COM と OLE の相互運用に使います。

## ライセンス

コードは MIT OR Apache-2.0 を採用します。全文は [LICENSE-MIT](LICENSE-MIT) と [LICENSE-APACHE](LICENSE-APACHE) を参照してください。原本の所在は <https://opensource.org/license/mit> と <https://www.apache.org/licenses/LICENSE-2.0.txt> です。

Latin Modern Math は `mt-render` と一緒に配布し、GUST Font License 1.0 と LPPL 1.3c を採用します。2 つの原文は [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt) と [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt) に保存しています。原本の所在は <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> と <https://mirrors.ctan.org/macros/latex/base/lppl.txt> です。

MathType の Euclid フォントは MathType for Office Tools EULA に従って使用します。契約原文の PDF は [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf) に保存し、[同ディレクトリのプレーンテキスト](third-party-licenses/MathType-EULA-2026.txt) はその PDF から抽出した検索用のコピーです。原本の所在は <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement> です。フォントはソースリポジトリと crate のソースパッケージには置かず、単体でも配布せず、改変もできません。リリースビルドは EULA 2.4.2 に基づき 5 つのアルファベットフェイスをバイナリに埋め込み、フォントは非公開リポジトリに保管しています。境界は [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md) を参照してください。
