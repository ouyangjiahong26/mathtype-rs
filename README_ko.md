# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#라이선스)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## 소개

mathtype-rs는 MathType 수식을 읽고 쓰는 도구입니다. 데스크톱 편집기, Word와 WPS 추가 기능, LibreOffice 확장 기능, 명령줄을 제공하며, 수식을 MathType 네이티브 형식으로 문서에 다시 쓰고 LaTeX, MathML, OMML 사이의 상호 변환도 지원합니다. 기존 문서의 수식은 편집 가능한 상태로 유지되고, 수식 번호와 본문의 상호 참조는 편집으로 인해 깨지지 않습니다.

## 활용 사례

### WPS 또는 Linux에서 기존 MathType 수식 수정

WPS 또는 Linux에서는 문서를 연 뒤 MathType 수식을 두 번 클릭해도 아무 반응이 없어 기호 하나도 고칠 수 없습니다. mathtype-rs를 설치하고 도구 모음에서 "Edit Equation"을 누르면 데스크톱 편집기가 선택한 수식을 열고, 고친 뒤 Ctrl+S를 누르면 원래 위치에 다시 씁니다. Windows의 Word와 WPS, 세 운영체제의 LibreOffice에서는 수식을 두 번 클릭해 바로 편집기로 들어갈 수도 있으며, Word는 전체 모드로 설치해야 합니다. Linux용 WPS에는 개체 활성화 메커니즘이 없어 진입점은 도구 모음 버튼뿐입니다.

다시 쓰는 결과는 MathType 네이티브 형식이고 개체는 `Equation.DSMT4`로 기록되며, 미리보기 이미지, 크기, 세로 위치는 그대로 유지됩니다. 번호는 MathType의 필드로, 참조는 번호 책갈피를 가리키는 REF 필드로 기록합니다. MathType 사용자는 문서를 받아서도 그대로 두 번 클릭하면 고칠 수 있습니다.

### LaTeX 논문을 편집 가능한 Word 문서로 변환

LaTeX으로 논문을 다 쓴 뒤 Word 버전을 제출해야 한다면, 먼저 PDF를 만든 뒤 변환 도구를 찾을 필요가 없습니다. mathtype-rs는 LaTeX 소스를 그대로 docx 문서로 변환하고, 수식은 편집 가능한 MathType 개체이며 번호와 상호 참조도 함께 유지됩니다.

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

레이아웃은 `school-thesis` 프리셋 또는 차이만 적은 INI 파일에 따라 맞추고, `\input`은 재귀적으로 펼치며, 프리셋 키와 설정 가능한 항목은 [docs/cli.md](docs/cli.md)에 있습니다.

### 기타 명령줄 기능

| 기능 | 명령 또는 진입점 |
| --- | --- |
| 단일 수식 상호 변환 | `mathtype-rs '\frac{a}{b}' --to omml`, 대상은 `latex`, `mathml`, `omml`, `mtef`, `svg`, `png`, `emf`, `eps` 중에서 고를 수 있습니다 |
| 문서 전체 일괄 변환 | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| 수식 번호와 상호 참조 | `mathtype-rs number doc.docx --style chapter --side right`과 `mathtype-rs crossref doc.docx --to 2` |
| 장/절 구분 | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| 수식 기본 설정 재설정 | `mathtype-rs format-equations doc.docx --preset compact` |
| 웹 페이지 내보내기 | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| 클립보드 연동 | `mathtype-rs clip-copy`와 `mathtype-rs clip-paste` |
| 로컬 변환 서비스 | `mathtype-rs --serve`, 임시 포트, 디스커버리 파일, 토큰을 두어 WPS 추가 기능과 LibreOffice 확장 기능이 이를 거쳐 호출하며 Word 추가 기능은 수식 명령에서는 거치지 않고 "Check Conversion Service"에서만 확인합니다 |

명령의 모든 인자, 기본값, 글꼴 설정과 LaTeX에서 docx 문서로 변환할 때 쓰는 프리셋 키는 [docs/cli.md](docs/cli.md)에 있습니다.

## 편집기와 추가 기능

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="데스크톱 편집기" width="430"><br>데스크톱 편집기</td>
    <td><img src="docs/images/wps-addin.png" alt="WPS 추가 기능" width="430"><br>WPS 추가 기능, 리본의 "MathType-rs"</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="LibreOffice 확장 기능" width="430"><br>LibreOffice 확장 기능, "도구" 옆의 "MathType-rs" 메뉴</td>
    <td><img src="docs/images/word-addin.png" alt="Word 추가 기능" width="430"><br>Word 추가 기능, 리본의 "MathType-rs"</td>
  </tr>
</table>

스크린샷에 보이는 Microsoft Word, WPS Office, LibreOffice 인터페이스와 상표는 각 권리자에게 있으며, 추가 기능이 호스트 애플리케이션에서 놓이는 위치를 설명하는 용도로만 씁니다.

## 설치

[GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases)에서 플랫폼에 맞는 산출물을 내려받습니다. 플랫폼별 설치 단계, 제거 방법과 자주 묻는 질문은 [프로젝트 홈페이지의 설치 섹션](https://ouyangjiahong26.github.io/mathtype-rs/#install)과 각 버전 Release 설명의 "설치" 부분에 있고, 원본 파일은 [docs/releases](docs/releases)에 있습니다. 아래에는 진입점만 적습니다.

| 플랫폼 | 산출물 | 내용 |
| --- | --- | --- |
| Windows x64와 ARM64 | `mathtype-rs-<버전>-windows-<아키텍처>-setup.exe` 또는 같은 이름의 `.zip`, 압축을 풀고 `install.ps1` 실행 | 편집기, Word 추가 기능, OLE 개체 서버, WPS 추가 기능과 LibreOffice 확장 기능 |
| Linux amd64와 arm64 | `mathtype-rs_<버전>_<아키텍처>.deb` 또는 `mathtype-rs-<버전>-linux-<아키텍처>.tar.gz`, 압축을 풀고 `apps/wps-addin/install-linux.sh` 실행 | 편집기, WPS 추가 기능 파일, LibreOffice 확장 기능과 변환 브리지 사용자 유닛 |
| macOS Apple Silicon | `mathtype-rs-<버전>-macos-arm64.tar.gz`, 단계는 패키지 안의 `README.txt`에 있습니다 | 편집기, 명령줄과 LibreOffice 확장 기능 |

`<아키텍처>`는 Windows에서 `x64` 또는 `arm64`, Linux에서 `amd64` 또는 `arm64`입니다.

Windows는 PowerShell에서 한 줄로 설치하는 것을 권장합니다. 스크립트가 최신 배포 패키지를 내려받아 `SHA256SUMS`와 대조한 뒤 설치하며, 기본값은 간편 모드입니다.

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

간편 모드는 현재 사용자 계정으로 설치되고 OLE 개체 서버를 등록하지 않아 Word에서 수식을 삽입하거나 두 번 클릭해 편집할 수 없습니다. 전체 모드는 관리자 권한이 필요하며 인자를 스크립트 블록으로 넘깁니다.

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

스크립트 소스는 [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1)에 있습니다. 설치 패키지에는 디지털 서명이 없어 직접 내려받아 실행하면 SmartScreen이 한 번 막으며, 처리 단계는 프로젝트 홈페이지에 있습니다. 한 줄 설치의 파일은 스크립트가 직접 내려받아 브라우저를 거치지 않습니다. winget 채널은 [docs/winget.md](docs/winget.md)에 있습니다.

Linux에서는 deb를 씁니다:

```bash
sudo apt install ./mathtype-rs_<버전>_<아키텍처>.deb
mathtype-rs-install-addons   # 현재 사용자를 위해 WPS 추가 기능과 LibreOffice 확장 기능을 등록합니다
```

소스 체크아웃에서 추가 기능 설치, 호스트 애플리케이션별 플랫폼 차이와 자주 묻는 질문은 [docs/wps-addin-install.md](docs/wps-addin-install.md), [docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md), [docs/word-addin-install.md](docs/word-addin-install.md)에 있습니다.

### 플랫폼 경계

| 항목 | 현재 상태 |
| --- | --- |
| 두 번 클릭으로 편집기 진입 | Windows의 Word와 WPS, 세 운영체제의 LibreOffice에서 가능하며 Word는 전체 모드로 설치해야 합니다. Linux용 WPS에는 COM과 클래스 등록 메커니즘이 없고 `ole-server`는 Windows에서만 실행되므로 두 번 클릭으로 편집기를 열 수 없으며, 진입점은 도구 모음의 "Edit Equation" 버튼입니다. 실측 결과는 [docs/wps-activation-report.md](docs/wps-activation-report.md)에 있습니다 |
| 수식 삽입 | 문서를 닫지 않으며 먼저 저장하도록 요구하지도 않습니다. 추가 기능이 변환 브리지에 단일 문단 docx 문서를 만들게 하면 호스트 애플리케이션이 커서 위치에 삽입하므로, 저장하지 않은 내용은 영향을 받지 않습니다 |
| 번호 초기화, 장/절 구분, 상호 참조 | 디스크의 파일을 기준으로 다시 쓰며, 쓸 때 잠시 닫았다가 다시 열므로 문서가 저장되어 있어야 합니다 |
| 그래픽 편집기 | 데스크톱 환경과 OpenGL이 필요하며 Linux에서는 Wayland 또는 X11을 씁니다 |
| Windows ARM64 | 설치 패키지는 Windows 11 ARM64와 x64 에뮬레이션 지원을 요구합니다. 편집기와 변환 브리지는 네이티브 ARM64이고 Word 추가 기능과 OLE 개체 서버는 x64를 유지하며, ARM64EC인 Office와 WPS가 로드합니다. 편집기는 OpenGL 3.3 이상을 쓰고, 장치 드라이버가 제공하지 않으면 Microsoft의 OpenGL/OpenCL/Vulkan 호환 패키지를 설치합니다. 선택 이유는 [ADR 0019](docs/adr/0019-arm64-release-artifacts.md)를 참조합니다 |
| macOS | Word for Mac은 COM 추가 기능을 지원하지 않아 Word 추가 기능과 OLE 개체 서버는 macOS 범위에 들어가지 않습니다. WPS for Mac의 JS 추가 기능 진입점은 검증하지 않았고 패키지에 WPS 추가 기능을 넣지 않습니다. 산출물은 서명과 공증을 거치지 않았으므로 처음 실행할 때는 Gatekeeper 안내에 따라 처리하며, 자세한 내용은 패키지 안의 `README.txt`를 참조합니다 |

## 소스에서 빌드

Rust 1.85 이상과 edition 2024가 필요합니다. 편집기와 명령줄:

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

`cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs` 명령으로 PATH에 설치할 수도 있습니다.

세 가지 추가 기능은 따로 빌드합니다. Word 추가 기능과 개체 서버는 Windows에서 컴파일해야 하고, WPS 추가 기능은 `apps/wps-addin`의 스크립트와 리본 파일이며, LibreOffice 확장 기능은 `python3 apps/libreoffice-addin/build_oxt.py`로 패키징합니다. 설치 패키지와 deb는 `ci/release/` 아래의 세 패키징 스크립트가 빌드합니다.

기본 빌드에는 MathType의 Euclid 알파벳 글꼴이 들어가지 않아 미리보기는 Latin Modern Math를 쓰게 됩니다. MathType과 같은 미리보기가 필요하면 `tools/fetch-fonts.sh`(Windows에서는 `tools\fetch-fonts.ps1`)를 실행해 이 컴퓨터의 MathType 설치에서 글꼴을 가져온 뒤 `euclid-fonts` 기능으로 빌드하고, `--font-report`를 실행해 알파벳 글꼴 다섯 개의 출처를 확인합니다. 글꼴 디렉터리는 `MATHTYPE_RS_FONT_DIR`로 지정하며 사용법은 스크립트 처음 부분에 있습니다. 글꼴은 저장소와 함께 배포하지 않으며 경계는 [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)을 참조합니다.

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## 문서

프로젝트 홈페이지, 튜토리얼과 아래 문서는 현재 중국어판만 있습니다.

| 문서 | 내용 |
| --- | --- |
| [프로젝트 홈페이지](https://ouyangjiahong26.github.io/mathtype-rs/) | 제품 진입점, 네 단계로 다시 쓰기, 기능과 근거, 설치와 플랫폼 |
| [LaTeX에서 docx 문서로 변환하는 튜토리얼](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | 네 단계 튜토리얼, 사이트 안의 하위 경로 |
| [docs/cli.md](docs/cli.md) | 명령줄의 모든 인자와 예시 |
| [docs/architecture.md](docs/architecture.md) | 설계 제약, crate 지도, 형식 간 상호 운용, 호스트 애플리케이션 통합, 개체 저장 |
| 추가 기능 설치 문서 | [WPS(Windows)](docs/wps-addin-install.md), [WPS(Linux)](docs/wps-addin-linux-install.md), [Word](docs/word-addin-install.md)의 수동 설치, 검증, 제거와 자주 묻는 질문 |
| [docs/testing.md](docs/testing.md) | 검증 명령, 외부 의존성, CI |
| [docs/releases](docs/releases) | 각 버전 Release 설명의 원본 파일 |
| [docs/adr](docs/adr) | 아키텍처 결정 기록 |
| [docs/templates](docs/templates) | 문서, ADR, 주석, 커밋 메시지의 골격 |
| [GLOSSARY.md](GLOSSARY.md) | 도메인 용어이며 도메인 개념을 언급할 때 기준으로 삼습니다 |
| [AGENTS.md](AGENTS.md) | 협업과 작성 규약 |

## 기여 안내

협업과 작성 규약은 [AGENTS.md](AGENTS.md)에, issue, PR과 브랜치 규칙은 [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md)에, 검증 명령과 CI는 [docs/testing.md](docs/testing.md)에 있습니다.

## 감사의 말

글꼴:

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math): `mt-render`가 패키지와 함께 배포하는 수학 글꼴이며, 라이선스 원문은 [third-party-licenses](third-party-licenses/README.md)에 있습니다.
- MathType의 Euclid Math One, Euclid Math Two, Euclid Fraktur와 그 굵은 변형: 소스 저장소와 crate 소스 패키지에 넣지 않고 따로 배포하지도 않습니다. 배포 빌드에는 알파벳 글꼴 다섯 개가 들어가고 글꼴은 비공개 저장소에 두며, 출처와 범위는 `assets/fonts/mathtype/NOTICE`에, 경계는 [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)을 참조합니다.
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk): `mt-render` 테스트에 쓰는 한자 서브셋 글꼴 `crates/mt-render/tests/data/cjk-subset.otf`이며, SIL Open Font License 1.1을 따르고 출처와 라이선스 원문은 같은 디렉터리의 `NOTICE`에 있습니다.

의존성:

- [quick-xml](https://github.com/tafia/quick-xml): `mt-mathml`과 `mt-omml`이 신뢰할 수 없는 XML을 파싱할 때 쓰는 라이브러리입니다.
- [cfb](https://github.com/mdsteele/rust-cfb): `mt-mtef`가 OLE 복합 파일 컨테이너를 읽고 쓸 때 쓰는 라이브러리입니다.
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser): 글꼴 파일에서 글리프 윤곽과 메트릭을 읽습니다.
- [png](https://github.com/image-rs/image-png): `mt-render`가 PNG 인코딩에 쓰는 라이브러리입니다.
- [eframe과 egui](https://github.com/emilk/egui): 데스크톱 편집기의 창과 즉시 모드 인터페이스를 맡습니다.
- [windows-rs](https://github.com/microsoft/windows-rs): `ole-server`와 `word-addin`의 COM과 OLE 상호 운용에 쓰는 라이브러리입니다.

## 라이선스

코드는 MIT OR Apache-2.0를 따르며 전문은 [LICENSE-MIT](LICENSE-MIT)와 [LICENSE-APACHE](LICENSE-APACHE)에 있습니다. 원본 주소는 <https://opensource.org/license/mit>과 <https://www.apache.org/licenses/LICENSE-2.0.txt>입니다.

Latin Modern Math는 `mt-render`와 함께 배포되며 GUST Font License 1.0과 LPPL 1.3c를 따릅니다. 두 원문은 [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt)과 [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt)에 보관되어 있습니다. 원본 주소는 <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt>과 <https://mirrors.ctan.org/macros/latex/base/lppl.txt>입니다.

MathType의 Euclid 글꼴은 MathType for Office Tools EULA에 따라 사용합니다. 협약 원문의 PDF는 [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf)에 보관되어 있고, [같은 디렉터리의 일반 텍스트](third-party-licenses/MathType-EULA-2026.txt)는 그 PDF에서 추출한 검색용 사본입니다. 원본 주소는 <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement>입니다. 글꼴은 소스 저장소와 crate 소스 패키지에 넣지 않고 따로 배포하지도 않으며 수정할 수 없습니다. 배포 빌드는 EULA 2.4.2에 따라 바이너리에 알파벳 글꼴 다섯 개를 포함하고 글꼴은 비공개 저장소에 두며, 경계는 [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md)을 참조합니다.
