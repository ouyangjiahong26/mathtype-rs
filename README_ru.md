# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#лицензия)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## Введение

mathtype-rs читает и записывает формулы MathType. В его составе настольный редактор, надстройки Word и WPS, расширение LibreOffice и командная строка. Формулы записываются обратно в документ в собственном формате MathType, их также можно конвертировать в LaTeX, MathML и OMML и обратно. Формулы в существующих документах остаются редактируемыми, нумерация формул и перекрёстные ссылки в основном тексте не перестают работать после редактирования.

## Сценарии использования

### Редактирование существующих формул MathType в WPS или в Linux

Когда документ открыт в WPS или в Linux, двойной щелчок по формуле MathType ничего не даёт, изменить не получается ни одного знака. Установите mathtype-rs и нажмите «Edit Equation» на панели инструментов: настольный редактор откроет выделенную формулу. После правки нажмите Ctrl+S, и формула запишется на прежнее место. В Word и WPS на Windows и в LibreOffice на всех трёх системах можно также дважды щёлкнуть формулу, чтобы сразу открыть редактор, для Word нужна установка в полном режиме. В WPS для Linux нет механизма активации объектов, единственным входом служит кнопка на панели инструментов.

Обратно записывается собственный формат MathType: объект сохраняется как `Equation.DSMT4`, а изображение предпросмотра, размер и вертикальное положение остаются прежними. Номера записываются полями MathType, ссылки записываются полями REF, которые указывают на закладку с номером. Пользователь MathType, получивший такой документ, по-прежнему может редактировать формулы двойным щелчком.

### Преобразование статьи LaTeX в редактируемый документ Word

Если статья написана в LaTeX, а сдать нужно версию для Word, не обязательно сначала компилировать PDF и потом искать инструмент для преобразования. mathtype-rs напрямую превращает исходный код LaTeX в docx, формулы становятся редактируемыми объектами MathType, нумерация и перекрёстные ссылки сохраняются вместе с ними.

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

Оформление задаётся предустановкой `school-thesis` или INI-файлом, в котором указаны только отличия, `\input` разворачивается рекурсивно. Ключи предустановок и настраиваемые параметры описаны в [docs/cli.md](docs/cli.md).

### Прочие возможности командной строки

| Возможность | Команда или точка входа |
| --- | --- |
| Преобразование одной формулы | `mathtype-rs '\frac{a}{b}' --to omml`, цель может быть `latex`, `mathml`, `omml`, `mtef`, `svg`, `png`, `emf` или `eps` |
| Пакетное преобразование всего документа | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| Нумерация формул и перекрёстные ссылки | `mathtype-rs number doc.docx --style chapter --side right` и `mathtype-rs crossref doc.docx --to 2` |
| Разрыв главы или раздела | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| Сброс параметров формул | `mathtype-rs format-equations doc.docx --preset compact` |
| Экспорт веб-страниц | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| Обмен через буфер обмена | `mathtype-rs clip-copy` и `mathtype-rs clip-paste` |
| Локальная служба преобразования | `mathtype-rs --serve`, временный порт плюс файл обнаружения и токен. Через неё работают надстройка WPS и расширение LibreOffice, а надстройка Word использует её только для проверки в «Check Conversion Service», но не для команд с формулами |

Все параметры команд, значения по умолчанию, настройки шрифтов и ключи предустановок для преобразования LaTeX в docx описаны в [docs/cli.md](docs/cli.md).

## Редактор и надстройки

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="Настольный редактор" width="430"><br>Настольный редактор</td>
    <td><img src="docs/images/wps-addin.png" alt="Надстройка WPS" width="430"><br>Надстройка WPS, вкладка «MathType-rs» на ленте</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="Расширение LibreOffice" width="430"><br>Расширение LibreOffice, меню «MathType-rs» рядом с «Сервис»</td>
    <td><img src="docs/images/word-addin.png" alt="Надстройка Word" width="430"><br>Надстройка Word, вкладка «MathType-rs» на ленте</td>
  </tr>
</table>

Интерфейсы и товарные знаки Microsoft Word, WPS Office и LibreOffice на скриншотах принадлежат их правообладателям и используются только для того, чтобы показать расположение надстройки в приложении-хозяине.

## Установка

Скачайте артефакты для своей платформы со страницы [GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases). Шаги установки для каждой платформы, удаление и часто задаваемые вопросы описаны в [разделе установки на домашней странице проекта](https://ouyangjiahong26.github.io/mathtype-rs/#install) и в разделе «Установка» примечаний к выпускам каждой версии, их исходные файлы лежат в [docs/releases](docs/releases). Ниже перечислены только точки входа.

| Платформа | Артефакты | Состав |
| --- | --- | --- |
| Windows x64 и ARM64 | `mathtype-rs-<версия>-windows-<архитектура>-setup.exe` или одноимённый `.zip`, после распаковки запустите `install.ps1` | Редактор, надстройка Word, сервер объектов OLE, надстройка WPS и расширение LibreOffice |
| Linux amd64 и arm64 | `mathtype-rs_<версия>_<архитектура>.deb` или `mathtype-rs-<версия>-linux-<архитектура>.tar.gz`, после распаковки запустите `apps/wps-addin/install-linux.sh` | Редактор, файлы надстройки WPS, расширение LibreOffice и пользовательские юниты моста преобразования |
| macOS Apple Silicon | `mathtype-rs-<версия>-macos-arm64.tar.gz`, шаги описаны в `README.txt` внутри пакета | Редактор, командная строка и расширение LibreOffice |

`<архитектура>` в Windows принимает значение `x64` или `arm64`, в Linux принимает значение `amd64` или `arm64`.

В Windows рекомендуется установка одной строкой в PowerShell. Скрипт скачивает последний выпуск, сверяет его по `SHA256SUMS` и устанавливает в компактном режиме по умолчанию:

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

Компактный режим устанавливает для текущего пользователя и не регистрирует сервер объектов OLE, поэтому в Word нельзя вставлять формулы и редактировать их двойным щелчком. Полному режиму нужны права администратора, параметр передаётся через блок сценария:

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

Исходный код скрипта находится в [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1). У установочного пакета нет цифровой подписи, поэтому при ручном запуске скачанного файла SmartScreen один раз его заблокирует, порядок действий описан на домашней странице проекта. Файлы для установки одной строкой скачивает сам скрипт, браузер не участвует. Про канал winget написано в [docs/winget.md](docs/winget.md).

В Linux используется пакет deb:

```bash
sudo apt install ./mathtype-rs_<версия>_<архитектура>.deb
mathtype-rs-install-addons   # Регистрирует надстройку WPS и расширение LibreOffice для текущего пользователя
```

Установка надстроек из рабочей копии исходного кода, различия платформ для каждого приложения-хозяина и часто задаваемые вопросы описаны в [docs/wps-addin-install.md](docs/wps-addin-install.md), [docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md) и [docs/word-addin-install.md](docs/word-addin-install.md).

### Ограничения платформ

| Пункт | Текущее состояние |
| --- | --- |
| Двойной щелчок открывает редактор | Работает в Word и WPS на Windows и в LibreOffice на всех трёх системах, для Word нужна установка в полном режиме. В WPS для Linux нет механизмов COM и регистрации классов, `ole-server` работает только в Windows, поэтому двойной щелчок не открывает редактор, а входом служит кнопка «Edit Equation» на панели инструментов. Результаты проверки приведены в [docs/wps-activation-report.md](docs/wps-activation-report.md) |
| Вставка формул | Документ не закрывается, предварительное сохранение не требуется. Надстройка поручает мосту преобразования создать docx с одним абзацем, затем приложение-хозяин вставляет его в позицию курсора, несохранённое содержимое не затрагивается |
| Сброс нумерации, разрыв главы или раздела, перекрёстные ссылки | Изменения вносятся в файл на диске, при записи документ на короткое время закрывается и открывается снова, документ должен быть сохранён |
| Графический редактор | Нужны рабочее окружение и OpenGL, в Linux используется Wayland или X11 |
| Windows ARM64 | Установочный пакет требует Windows 11 ARM64 с поддержкой эмуляции x64. Редактор и мост преобразования собраны нативно для ARM64, надстройка Word и сервер объектов OLE остаются в x64 и загружаются в Office и WPS на ARM64EC. Редактору нужен OpenGL 3.3 или новее, если драйвер устройства его не предоставляет, установите пакет совместимости OpenGL/OpenCL/Vulkan от Microsoft. Компромиссы описаны в [ADR 0019](docs/adr/0019-arm64-release-artifacts.md) |
| macOS | Word для Mac не поддерживает надстройки COM, надстройка Word и сервер объектов OLE не входят в область macOS. Вход через JS-надстройку в WPS для Mac не проверен, пакет не содержит надстройку WPS. Артефакты не подписаны и не нотаризованы, при первом запуске следуйте подсказкам Gatekeeper, см. `README.txt` внутри пакета |

## Сборка из исходного кода

Нужны Rust 1.85 или новее, edition 2024. Редактор и командная строка:

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

Можно также установить в PATH командой `cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs`.

Три надстройки собираются отдельно: надстройку Word и сервер объектов нужно компилировать в Windows, надстройка WPS состоит из скриптов и файлов ленты в `apps/wps-addin`, расширение LibreOffice упаковывается командой `python3 apps/libreoffice-addin/build_oxt.py`. Установочный пакет и deb собираются тремя скриптами упаковки из `ci/release/`.

Сборка по умолчанию не содержит буквенных гарнитур Euclid из MathType, в предпросмотре используется резервный шрифт Latin Modern Math. Если нужен предпросмотр, совпадающий с MathType, запустите `tools/fetch-fonts.sh` (в Windows `tools\fetch-fonts.ps1`), чтобы взять шрифты из локальной установки MathType, затем соберите с возможностью `euclid-fonts` и проверьте командой `--font-report`, откуда взяты все пять буквенных гарнитур. Каталог шрифтов задаётся переменной `MATHTYPE_RS_FONT_DIR`, её использование описано в начале скрипта. Шрифты не распространяются вместе с репозиторием, границы описаны в [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## Документация

Домашняя страница проекта, руководство и перечисленные ниже документы пока доступны только на китайском языке.

| Документ | Содержание |
| --- | --- |
| [Домашняя страница проекта](https://ouyangjiahong26.github.io/mathtype-rs/) | Вход в продукт, запись обратно в четыре шага, возможности и доказательства, установка и платформы |
| [Руководство по преобразованию LaTeX в docx](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | Руководство из четырёх этапов, подраздел сайта |
| [docs/cli.md](docs/cli.md) | Все параметры командной строки с примерами |
| [docs/architecture.md](docs/architecture.md) | Проектные ограничения, карта crate, взаимное преобразование форматов, интеграция с приложениями-хозяевами, хранение объектов |
| Документация по установке надстроек | Ручная установка, проверка, удаление и часто задаваемые вопросы для [WPS (Windows)](docs/wps-addin-install.md), [WPS (Linux)](docs/wps-addin-linux-install.md) и [Word](docs/word-addin-install.md) |
| [docs/testing.md](docs/testing.md) | Команды проверки, внешние зависимости, CI |
| [docs/releases](docs/releases) | Исходные файлы примечаний к выпускам для каждой версии |
| [docs/adr](docs/adr) | Записи архитектурных решений |
| [docs/templates](docs/templates) | Заготовки для документов, ADR, комментариев и сообщений коммитов |
| [GLOSSARY.md](GLOSSARY.md) | Предметная лексика, при упоминании понятий предметной области ориентируйтесь на этот файл |
| [AGENTS.md](AGENTS.md) | Правила совместной работы и написания текстов |

## Участие в разработке

Правила совместной работы и написания текстов приведены в [AGENTS.md](AGENTS.md), правила для issue, PR и веток в [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md), команды проверки и CI в [docs/testing.md](docs/testing.md).

## Благодарности

Шрифты:

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math): математический шрифт, который `mt-render` распространяет вместе с пакетом, текст лицензии находится в [third-party-licenses](third-party-licenses/README.md).
- Euclid Math One, Euclid Math Two, Euclid Fraktur и жирные варианты из MathType: они не входят ни в репозиторий исходного кода, ни в исходные пакеты crate и не распространяются отдельно. В сборки выпуска встроены пять буквенных гарнитур, шрифты хранятся в закрытом репозитории, происхождение и объём описаны в `assets/fonts/mathtype/NOTICE`, границы описаны в [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk): подмножество CJK-иероглифов, которое `mt-render` использует в тестах, `crates/mt-render/tests/data/cjk-subset.otf`, распространяется по лицензии SIL Open Font License 1.1, происхождение и текст лицензии находятся в `NOTICE` в том же каталоге.

Зависимости:

- [quick-xml](https://github.com/tafia/quick-xml): `mt-mathml` и `mt-omml` используют его для разбора недоверенного XML.
- [cfb](https://github.com/mdsteele/rust-cfb): `mt-mtef` использует его для чтения и записи контейнеров составных файлов OLE.
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser): чтение контуров глифов и метрик из файлов шрифтов.
- [png](https://github.com/image-rs/image-png): `mt-render` использует его для кодирования PNG.
- [eframe и egui](https://github.com/emilk/egui): окно настольного редактора и интерфейс, построенный по принципу immediate mode.
- [windows-rs](https://github.com/microsoft/windows-rs): взаимодействие с COM и OLE в `ole-server` и `word-addin`.

## Лицензия

Код распространяется по лицензии MIT OR Apache-2.0, полные тексты находятся в [LICENSE-MIT](LICENSE-MIT) и [LICENSE-APACHE](LICENSE-APACHE). Оригиналы находятся по адресам <https://opensource.org/license/mit> и <https://www.apache.org/licenses/LICENSE-2.0.txt>.

Latin Modern Math распространяется вместе с `mt-render` по лицензиям GUST Font License 1.0 и LPPL 1.3c. Оба текста хранятся в [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt) и [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt). Оригиналы находятся по адресам <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> и <https://mirrors.ctan.org/macros/latex/base/lppl.txt>.

Шрифты Euclid из MathType используются по соглашению MathType for Office Tools EULA. PDF с оригиналом соглашения хранится в [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf), а [текст в том же каталоге](third-party-licenses/MathType-EULA-2026.txt) представляет собой копию для поиска, извлечённую из этого PDF. Оригинал находится по адресу <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement>. Шрифты не входят в репозиторий исходного кода и в исходные пакеты crate, не распространяются отдельно, изменять их нельзя. Сборки выпуска встраивают пять буквенных гарнитур в бинарные файлы, как разрешает EULA 2.4.2, шрифты хранятся в закрытом репозитории, границы описаны в [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
