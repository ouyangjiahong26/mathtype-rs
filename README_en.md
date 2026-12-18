# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## Introduction

mathtype-rs reads and writes MathType equations. It provides a desktop editor, Word and WPS add-ins, a LibreOffice extension, and a command line. Equations are written back to the document in MathType's native format, and they can be converted to and from LaTeX, MathML, and OMML. Equations in existing documents stay editable, and equation numbering and cross-references in the body text do not break when an equation is edited.

## Use Cases

### Edit existing MathType equations in WPS or on Linux

When a document is opened in WPS or on Linux, double-clicking a MathType equation does nothing, and not a single symbol can be changed. Install mathtype-rs, click "Edit Equation" on the toolbar, and the desktop editor opens the selected equation. Press Ctrl+S after editing to write it back to the original position. Word and WPS on Windows and LibreOffice on all three systems can also open the editor by double-clicking an equation, which for Word requires a full mode install. WPS for Linux has no object activation mechanism, so the toolbar button is the only entry point.

What is written back is MathType's native format, the object is written as `Equation.DSMT4`, and the preview image, size, and vertical position are kept as they were. Numbers are written in MathType fields, and references are written as REF fields that point to the numbering bookmarks. MathType users who receive the document can still double-click to edit.

### Turn a LaTeX paper into an editable Word document

When a paper written in LaTeX has to be delivered as a Word file, there is no need to compile it to PDF first and then look for a tool to convert it. mathtype-rs converts LaTeX source directly into docx, the equations are editable MathType objects, and numbering and cross-references are preserved along the way.

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

Layout follows the `school-thesis` preset or an INI file that lists only the differences, `\input` is expanded recursively, and the preset keys and configurable options are documented in [docs/cli.md](docs/cli.md).

### Other command-line capabilities

| Capability | Command or entry point |
| --- | --- |
| Convert a single equation | `mathtype-rs '\frac{a}{b}' --to omml`. The target can be `latex`, `mathml`, `omml`, `mtef`, `svg`, `png`, `emf`, or `eps` |
| Convert a whole document in batch | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| Equation numbering and cross-references | `mathtype-rs number doc.docx --style chapter --side right` and `mathtype-rs crossref doc.docx --to 2` |
| Chapter breaks | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| Reset equation preferences | `mathtype-rs format-equations doc.docx --preset compact` |
| Export web pages | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| Clipboard interchange | `mathtype-rs clip-copy` and `mathtype-rs clip-paste` |
| Local conversion service | `mathtype-rs --serve`, a temporary port plus a discovery file and a token. The WPS add-in and the LibreOffice extension call it, the Word add-in does not use it for equation commands and only probes it in "Check Conversion Service" |

All command parameters, default values, font settings, and the preset keys for LaTeX to docx are documented in [docs/cli.md](docs/cli.md).

## Editor and add-ins

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="Desktop editor" width="430"><br>Desktop editor</td>
    <td><img src="docs/images/wps-addin.png" alt="WPS add-in" width="430"><br>WPS add-in, the "MathType-rs" ribbon tab</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="LibreOffice extension" width="430"><br>LibreOffice extension, the "MathType-rs" menu next to "Tools"</td>
    <td><img src="docs/images/word-addin.png" alt="Word add-in" width="430"><br>Word add-in, the "MathType-rs" ribbon tab</td>
  </tr>
</table>

The Microsoft Word, WPS Office, and LibreOffice interfaces and trademarks in the screenshots belong to their respective owners and are shown only to indicate where the add-ins sit in their hosts.

## Installation

Download the artifacts for your platform from [GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases). Installation steps for each platform, uninstallation, and common questions are covered in [the installation section of the project home page](https://ouyangjiahong26.github.io/mathtype-rs/#install) and the "Installation" section of the Release notes for each version, whose source files are in [docs/releases](docs/releases). Only the entry points are listed below.

| Platform | Artifacts | Contents |
| --- | --- | --- |
| Windows x64 and ARM64 | `mathtype-rs-<version>-windows-<arch>-setup.exe`, or the `.zip` with the same name, then run `install.ps1` after extracting | Editor, Word add-in, OLE object server, WPS add-in, and LibreOffice extension |
| Linux amd64 and arm64 | `mathtype-rs_<version>_<arch>.deb`, or `mathtype-rs-<version>-linux-<arch>.tar.gz`, then run `apps/wps-addin/install-linux.sh` after extracting | Editor, WPS add-in files, LibreOffice extension, and bridge user units |
| macOS Apple Silicon | `mathtype-rs-<version>-macos-arm64.tar.gz`, steps are in `README.txt` inside the package | Editor, command line, and LibreOffice extension |

`<arch>` is `x64` or `arm64` on Windows, and `amd64` or `arm64` on Linux.

On Windows the recommended path is the one-line install in PowerShell: the script downloads the latest release package, verifies it against `SHA256SUMS`, and installs it in compact mode by default.

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

Compact mode installs for the current user and does not register the OLE object server, so equations cannot be inserted or edited by double-clicking in Word. Full mode requires administrator privileges, and the argument is passed in through a script block:

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

The script source is in [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1). The installer is not digitally signed, so SmartScreen blocks it once when a manually downloaded copy is run, and the steps to handle this are on the project home page. The files for the one-line install are downloaded directly by the script and do not go through a browser. For the winget channel see [docs/winget.md](docs/winget.md).

On Linux, use the deb package:

```bash
sudo apt install ./mathtype-rs_<version>_<arch>.deb
mathtype-rs-install-addons   # Registers the WPS add-in and LibreOffice extension for the current user
```

Installing the add-ins from a source checkout, platform differences between hosts, and common questions are covered in [docs/wps-addin-install.md](docs/wps-addin-install.md), [docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md), and [docs/word-addin-install.md](docs/word-addin-install.md).

### Platform boundaries

| Item | Status |
| --- | --- |
| Double-click to open the editor | Works in Word and WPS on Windows and in LibreOffice on all three systems. Word requires a full mode install. WPS for Linux has no COM or class registration mechanism, `ole-server` runs only on Windows, so double-clicking does not open the editor and the entry point is the "Edit Equation" toolbar button. Test results are in [docs/wps-activation-report.md](docs/wps-activation-report.md) |
| Equation insertion | Does not close the document and does not require saving first. The add-in has the bridge generate a single-paragraph docx, which the host then inserts at the cursor, so unsaved content is not affected |
| Numbering reset, chapter breaks, cross-references | Rewrites the file on disk, briefly closing and reopening it when writing back, and requires the document to be saved |
| Graphical editor | Requires a desktop environment and OpenGL. On Linux it runs on Wayland or X11 |
| Windows ARM64 | The installer requires Windows 11 ARM64 with x64 emulation support. The editor and the bridge are native ARM64, while the Word add-in and the OLE object server remain x64 and are loaded by the ARM64EC builds of Office and WPS. The editor uses OpenGL 3.3 or later. If the device driver does not provide it, install Microsoft's OpenGL/OpenCL/Vulkan compatibility pack. For the trade-offs see [ADR 0019](docs/adr/0019-arm64-release-artifacts.md) |
| macOS | Word for Mac does not support COM add-ins, so the Word add-in and the OLE object server are out of scope on macOS. The JS add-in entry point of WPS for Mac is unverified, and the package does not include the WPS add-in. The artifacts are not signed or notarized. Follow the Gatekeeper prompts on first run, and see `README.txt` inside the package |

## Building from source

Requires Rust 1.85 or later, edition 2024. Editor and command line:

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

You can also install it onto your PATH with `cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs`.

The three add-ins are built separately: the Word add-in and the object server must be compiled on Windows, the WPS add-in consists of the scripts and ribbon files in `apps/wps-addin`, and the LibreOffice extension is packaged with `python3 apps/libreoffice-addin/build_oxt.py`. The installer and the deb are built by the three packaging scripts under `ci/release/`.

The default build does not include MathType's Euclid letter faces, and the preview falls back to Latin Modern Math. When you need a preview that matches MathType, run `tools/fetch-fonts.sh` (`tools\fetch-fonts.ps1` on Windows) to take the fonts from the local MathType installation, then build with the `euclid-fonts` feature and use `--font-report` to check where the five letter faces come from. The font directory is set by `MATHTYPE_RS_FONT_DIR`, and its usage is explained at the top of the script. The fonts are not distributed with the repository. The boundary is described in [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## Documentation

The project home page, the tutorial, and the documents below are currently available in Chinese only.

| Document | Contents |
| --- | --- |
| [Project home page](https://ouyangjiahong26.github.io/mathtype-rs/) | Product entry point, the four-step write-back, capabilities and evidence, installation and platforms |
| [LaTeX to docx tutorial](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | A four-stage tutorial on a subpath of the site |
| [docs/cli.md](docs/cli.md) | All command-line parameters and examples |
| [docs/architecture.md](docs/architecture.md) | Design constraints, crate map, format conversion, host integration, object storage |
| Add-in installation docs | Manual installation, verification, uninstallation, and common questions for [WPS (Windows)](docs/wps-addin-install.md), [WPS (Linux)](docs/wps-addin-linux-install.md), and [Word](docs/word-addin-install.md) |
| [docs/testing.md](docs/testing.md) | Verification commands, external dependencies, CI |
| [docs/releases](docs/releases) | Source files of the Release notes for each version |
| [docs/adr](docs/adr) | Architecture decision records |
| [docs/templates](docs/templates) | Skeletons for documents, ADRs, comments, and commit messages |
| [GLOSSARY.md](GLOSSARY.md) | Domain vocabulary, the authority on domain concepts |
| [AGENTS.md](AGENTS.md) | Collaboration and writing conventions |

## Contributing

Collaboration and writing conventions are in [AGENTS.md](AGENTS.md), rules for issues, PRs, and branches are in [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md), and verification commands and CI are in [docs/testing.md](docs/testing.md).

## Acknowledgments

Fonts:

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math): the math font that `mt-render` distributes with its package. The license text is in [third-party-licenses](third-party-licenses/README.md).
- MathType's Euclid Math One, Euclid Math Two, Euclid Fraktur, and their bold variants: not included in the source repository or in crate source packages, and not distributed separately. Release builds embed the five letter faces, the fonts are kept in a private repository, their origin and scope are documented in `assets/fonts/mathtype/NOTICE`, and the boundary is described in [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk): the CJK subset `crates/mt-render/tests/data/cjk-subset.otf` used by the `mt-render` tests, licensed under SIL Open Font License 1.1. The origin and license text are in `NOTICE` in the same directory.

Dependencies:

- [quick-xml](https://github.com/tafia/quick-xml): used by `mt-mathml` and `mt-omml` to parse untrusted XML.
- [cfb](https://github.com/mdsteele/rust-cfb): used by `mt-mtef` to read and write OLE compound file containers.
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser): reads glyph outlines and metrics from font files.
- [png](https://github.com/image-rs/image-png): used by `mt-render` for PNG encoding.
- [eframe and egui](https://github.com/emilk/egui): the window and immediate-mode interface of the desktop editor.
- [windows-rs](https://github.com/microsoft/windows-rs): COM and OLE interop for `ole-server` and `word-addin`.

## License

The code is licensed under MIT OR Apache-2.0. The full texts are in [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE). The original texts are at <https://opensource.org/license/mit> and <https://www.apache.org/licenses/LICENSE-2.0.txt>.

Latin Modern Math is distributed with `mt-render` under the GUST Font License 1.0 and LPPL 1.3c. Both texts are kept in [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt) and [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt). The original texts are at <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> and <https://mirrors.ctan.org/macros/latex/base/lppl.txt>.

MathType's Euclid fonts are used under the MathType for Office Tools EULA. A PDF of the agreement is kept in [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf), and the [plain text in the same directory](third-party-licenses/MathType-EULA-2026.txt) is a search copy extracted from that PDF. The original is at <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement>. The fonts are not included in the source repository or in crate source packages, are not distributed separately, and must not be modified. Release builds embed the five letter faces in the binaries as allowed by EULA 2.4.2, the fonts are kept in a private repository, and the boundary is described in [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
