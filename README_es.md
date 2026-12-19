# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#licencia)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## Introducción

mathtype-rs es una herramienta para leer y escribir ecuaciones de MathType. Ofrece un editor de escritorio, complementos para Word y WPS, una extensión de LibreOffice y una línea de comandos. Las ecuaciones se escriben de nuevo en el documento en el formato nativo de MathType y también se pueden convertir hacia y desde LaTeX, MathML y OMML. Las ecuaciones de los documentos existentes siguen siendo editables y la numeración de ecuaciones y las referencias cruzadas del texto no dejan de funcionar al editarlas.

## Casos de uso

### Editar ecuaciones MathType existentes en WPS o en Linux

Al abrir un documento en WPS o en Linux, el doble clic sobre una ecuación MathType no hace nada y no se puede cambiar ni un solo símbolo. Con mathtype-rs instalado, pulse «Edit Equation» en la barra de herramientas, el editor de escritorio abre la ecuación seleccionada y, tras editarla, Ctrl+S la escribe de nuevo en su posición original. En Word y WPS sobre Windows, y en LibreOffice sobre los tres sistemas operativos, también se puede entrar directamente en el editor con un doble clic sobre la ecuación, aunque Word requiere la instalación en modo completo. La versión de WPS para Linux no tiene mecanismo de activación de objetos, así que la única entrada es el botón de la barra de herramientas.

Lo que se escribe de nuevo es el formato nativo de MathType, el objeto se escribe como `Equation.DSMT4` y la imagen de vista previa, el tamaño y la posición vertical se conservan tal cual. El número se escribe como un campo de MathType y la referencia como un campo REF que apunta al marcador del número. Quien use MathType recibe el documento y puede seguir editando con un doble clic.

### Convertir una tesis de LaTeX en un documento Word editable

Si la tesis se escribió en LaTeX y hay que entregar una versión en Word, no hace falta compilarla primero a PDF y luego buscar una herramienta que la convierta. mathtype-rs convierte directamente el código fuente de LaTeX en docx, las ecuaciones son objetos MathType editables y la numeración y las referencias cruzadas se conservan.

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

La maquetación sigue el preajuste `school-thesis` o un archivo INI que solo indica las diferencias, `\input` se expande de forma recursiva y las claves de preajuste y las opciones configurables se explican en [docs/cli.md](docs/cli.md).

### Otras capacidades de la línea de comandos

| Capacidad | Comando o punto de entrada |
| --- | --- |
| Conversión de una sola ecuación entre formatos | `mathtype-rs '\frac{a}{b}' --to omml`, el destino puede ser `latex`, `mathml`, `omml`, `mtef`, `svg`, `png`, `emf` o `eps` |
| Conversión por lotes de un documento completo | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| Numeración de ecuaciones y referencias cruzadas | `mathtype-rs number doc.docx --style chapter --side right` y `mathtype-rs crossref doc.docx --to 2` |
| Salto de capítulo o sección | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| Restablecer las preferencias de las ecuaciones | `mathtype-rs format-equations doc.docx --preset compact` |
| Exportar a página web | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| Intercambio por el portapapeles | `mathtype-rs clip-copy` y `mathtype-rs clip-paste` |
| Servicio de conversión local | `mathtype-rs --serve`, con un puerto temporal, un archivo de descubrimiento y un token. El complemento de WPS y la extensión de LibreOffice pasan por él y el complemento de Word solo para «Check Conversion Service», no para sus comandos de ecuaciones |

Todos los parámetros de los comandos, sus valores predeterminados, la configuración de fuentes y las claves de preajuste de LaTeX a docx se explican en [docs/cli.md](docs/cli.md).

## Editor y complementos

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="Editor de escritorio" width="430"><br>Editor de escritorio</td>
    <td><img src="docs/images/wps-addin.png" alt="Complemento de WPS" width="430"><br>Complemento de WPS, pestaña «MathType-rs» de la cinta de opciones</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="Extensión de LibreOffice" width="430"><br>Extensión de LibreOffice, menú «MathType-rs» junto a «Herramientas»</td>
    <td><img src="docs/images/word-addin.png" alt="Complemento de Word" width="430"><br>Complemento de Word, pestaña «MathType-rs» de la cinta de opciones</td>
  </tr>
</table>

Las interfaces de Microsoft Word, WPS Office y LibreOffice que aparecen en las capturas, así como sus marcas registradas, pertenecen a sus respectivos titulares y solo se usan para mostrar dónde se ubica el complemento dentro de la aplicación anfitriona.

## Instalación

Descargue de [GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases) el artefacto correspondiente a su plataforma. Los pasos de instalación, la desinstalación y las preguntas frecuentes de cada plataforma están en [la sección de instalación de la página del proyecto](https://ouyangjiahong26.github.io/mathtype-rs/#install) y en la sección «Instalación» de las notas de cada Release, cuyos archivos fuente están en [docs/releases](docs/releases). A continuación solo se enumeran los puntos de entrada.

| Plataforma | Artefacto | Contenido |
| --- | --- | --- |
| Windows x64 y ARM64 | `mathtype-rs-<versión>-windows-<arquitectura>-setup.exe`, o el `.zip` del mismo nombre, descomprímalo y ejecute `install.ps1` | Editor, complemento de Word, servidor de objetos OLE, complemento de WPS y extensión de LibreOffice |
| Linux amd64 y arm64 | `mathtype-rs_<versión>_<arquitectura>.deb`, o `mathtype-rs-<versión>-linux-<arquitectura>.tar.gz`, descomprímalo y ejecute `apps/wps-addin/install-linux.sh` | Editor, archivos del complemento de WPS, extensión de LibreOffice y unidad de usuario del puente de conversión |
| macOS Apple Silicon | `mathtype-rs-<versión>-macos-arm64.tar.gz`, los pasos están en el `README.txt` del paquete | Editor, línea de comandos y extensión de LibreOffice |

`<arquitectura>` toma el valor `x64` o `arm64` en Windows, y `amd64` o `arm64` en Linux.

En Windows se recomienda la instalación con una sola línea en PowerShell. El script descarga el paquete de la última versión, lo comprueba con `SHA256SUMS` y lo instala, por defecto en modo compacto:

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

El modo compacto instala para el usuario actual y no registra el servidor de objetos OLE, por lo que en Word no se pueden insertar ecuaciones ni editarlas con doble clic. El modo completo requiere privilegios de administrador y el parámetro se pasa mediante un bloque de script:

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

El código fuente del script está en [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1). El instalador no tiene firma digital, así que al descargarlo y ejecutarlo a mano SmartScreen lo bloqueará una vez, y los pasos para resolverlo están en la página del proyecto. En la instalación con una sola línea el script descarga los archivos directamente, sin pasar por el navegador. El canal winget se describe en [docs/winget.md](docs/winget.md).

En Linux se usa el deb:

```bash
sudo apt install ./mathtype-rs_<versión>_<arquitectura>.deb
mathtype-rs-install-addons   # Registra el complemento de WPS y la extensión de LibreOffice para el usuario actual
```

La instalación de los complementos desde una copia del código fuente, las diferencias de plataforma de cada aplicación anfitriona y las preguntas frecuentes se explican en [docs/wps-addin-install.md](docs/wps-addin-install.md), [docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md) y [docs/word-addin-install.md](docs/word-addin-install.md).

### Límites por plataforma

| Tema | Estado actual |
| --- | --- |
| Doble clic para abrir el editor | Posible en Word y WPS sobre Windows y en LibreOffice sobre los tres sistemas operativos, aunque Word requiere la instalación en modo completo. La versión de WPS para Linux no tiene COM ni mecanismo de registro de clases, `ole-server` solo funciona en Windows y el doble clic no abre el editor. La entrada es el botón «Edit Equation» de la barra de herramientas, y el resultado de las pruebas reales se documenta en [docs/wps-activation-report.md](docs/wps-activation-report.md) |
| Inserción de ecuaciones | No cierra el documento ni exige guardarlo antes. El complemento pide al puente de conversión que genere un docx de un solo párrafo y luego la aplicación anfitriona lo inserta en la posición del cursor, el contenido sin guardar no se ve afectado |
| Reinicio de numeración, saltos de capítulo o sección y referencias cruzadas | Reescriben el archivo en disco y al escribir lo cierran y lo vuelven a abrir por un instante, por lo que el documento debe estar guardado |
| Editor gráfico | Requiere un entorno de escritorio y OpenGL, en Linux funciona con Wayland o X11 |
| Windows ARM64 | El instalador requiere Windows 11 ARM64 con compatibilidad con la emulación x64. El editor y el puente de conversión son ARM64 nativo, el complemento de Word y el servidor de objetos OLE siguen siendo x64 y los cargan Office y WPS bajo ARM64EC. El editor usa OpenGL 3.3 o superior, si el controlador del dispositivo no lo ofrece instale el paquete de compatibilidad OpenGL/OpenCL/Vulkan de Microsoft. Las contrapartidas de esta decisión se explican en [ADR 0019](docs/adr/0019-arm64-release-artifacts.md) |
| macOS | Word for Mac no admite complementos COM, por lo que el complemento de Word y el servidor de objetos OLE quedan fuera del ámbito de macOS. La entrada del complemento JS de WPS for Mac no se ha verificado y el paquete no incluye el complemento de WPS. Los artefactos no están firmados ni notarizados, en la primera ejecución siga las indicaciones de Gatekeeper, consulte el `README.txt` del paquete |

## Compilar desde el código fuente

Se necesita Rust 1.85 o superior, edition 2024. Editor y línea de comandos:

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

También puede instalarlo en PATH con `cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs`.

Los tres complementos se compilan por separado: el complemento de Word y el servidor de objetos deben compilarse en Windows, el complemento de WPS consiste en los scripts y los archivos de la cinta de opciones de `apps/wps-addin` y la extensión de LibreOffice se empaqueta con `python3 apps/libreoffice-addin/build_oxt.py`. El instalador y el deb los generan los tres scripts de empaquetado de `ci/release/`.

La compilación predeterminada no incluye los tipos de letra Euclid de MathType y la vista previa recurre a Latin Modern Math. Si necesita una vista previa idéntica a la de MathType, ejecute `tools/fetch-fonts.sh` (en Windows, `tools\fetch-fonts.ps1`) para tomar las fuentes de la instalación local de MathType, compile después con la característica `euclid-fonts` y use `--font-report` para comprobar el origen de los cinco tipos de letra. El directorio de fuentes se indica con `MATHTYPE_RS_FONT_DIR`, el uso se explica al principio del script. Las fuentes no se distribuyen con el repositorio, los límites se explican en [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## Documentación

La página del proyecto, el tutorial y los documentos siguientes solo están disponibles en chino por ahora.

| Documento | Contenido |
| --- | --- |
| [Página del proyecto](https://ouyangjiahong26.github.io/mathtype-rs/) | Punto de entrada del producto, escritura en cuatro pasos, capacidades y evidencias, instalación y plataformas |
| [Tutorial de LaTeX a docx](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | Tutorial en cuatro etapas, subruta dentro del sitio |
| [docs/cli.md](docs/cli.md) | Todos los parámetros de la línea de comandos con ejemplos |
| [docs/architecture.md](docs/architecture.md) | Restricciones de diseño, mapa de crates, conversión entre formatos, integración con las aplicaciones anfitrionas, almacenamiento de objetos |
| Documentación de instalación de los complementos | Instalación manual, verificación, desinstalación y preguntas frecuentes de [WPS (Windows)](docs/wps-addin-install.md), [WPS (Linux)](docs/wps-addin-linux-install.md) y [Word](docs/word-addin-install.md) |
| [docs/testing.md](docs/testing.md) | Comandos de verificación, dependencias externas, CI |
| [docs/releases](docs/releases) | Archivos fuente de las notas de cada Release |
| [docs/adr](docs/adr) | Registros de decisiones de arquitectura |
| [docs/templates](docs/templates) | Esqueletos de documentos, ADR, comentarios y mensajes de commit |
| [GLOSSARY.md](GLOSSARY.md) | Vocabulario del dominio, es la referencia al mencionar conceptos del dominio |
| [AGENTS.md](AGENTS.md) | Convenciones de colaboración y escritura |

## Guía de contribución

Las convenciones de colaboración y escritura están en [AGENTS.md](AGENTS.md), las reglas de issues, PR y ramas en [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md) y los comandos de verificación y la CI en [docs/testing.md](docs/testing.md).

## Agradecimientos

Fuentes:

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math): la fuente matemática que `mt-render` distribuye con el paquete, el texto de la licencia está en [third-party-licenses](third-party-licenses/README.md).
- Euclid Math One, Euclid Math Two, Euclid Fraktur de MathType y sus variantes en negrita: no están en el repositorio de código fuente ni en el paquete fuente del crate, ni se distribuyen por separado. La compilación de publicación incorpora los cinco tipos de letra, las fuentes se guardan en un repositorio privado, el origen y el alcance se indican en `assets/fonts/mathtype/NOTICE` y los límites se explican en [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk): el subconjunto de caracteres chinos `crates/mt-render/tests/data/cjk-subset.otf` que usan las pruebas de `mt-render`, bajo SIL Open Font License 1.1, el origen y el texto de la licencia están en el `NOTICE` del mismo directorio.

Dependencias:

- [quick-xml](https://github.com/tafia/quick-xml): `mt-mathml` y `mt-omml` lo usan para analizar XML no confiable.
- [cfb](https://github.com/mdsteele/rust-cfb): `mt-mtef` lo usa para leer y escribir contenedores de archivos compuestos OLE.
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser): lee contornos de glifos y métricas de los archivos de fuentes.
- [png](https://github.com/image-rs/image-png): `mt-render` lo usa para codificar PNG.
- [eframe y egui](https://github.com/emilk/egui): la ventana del editor de escritorio y su interfaz de modo inmediato.
- [windows-rs](https://github.com/microsoft/windows-rs): interoperabilidad COM y OLE de `ole-server` y `word-addin`.

## Licencia

El código se publica bajo MIT OR Apache-2.0, el texto completo está en [LICENSE-MIT](LICENSE-MIT) y [LICENSE-APACHE](LICENSE-APACHE). Las direcciones originales son <https://opensource.org/license/mit> y <https://www.apache.org/licenses/LICENSE-2.0.txt>.

Latin Modern Math se distribuye con `mt-render` bajo GUST Font License 1.0 y LPPL 1.3c. Los dos textos originales se conservan en [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt) y [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt). Las direcciones originales son <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> y <https://mirrors.ctan.org/macros/latex/base/lppl.txt>.

Las fuentes Euclid de MathType se usan según la EULA de MathType for Office Tools. El PDF del texto original del acuerdo se conserva en [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf) y el [texto plano del mismo directorio](third-party-licenses/MathType-EULA-2026.txt) es una copia extraída de ese PDF para búsquedas. La dirección original es <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement>. Las fuentes no están en el repositorio de código fuente ni en el paquete fuente del crate, no se distribuyen por separado y no deben modificarse. La compilación de publicación incorpora los cinco tipos de letra en los binarios conforme a la cláusula 2.4.2 de la EULA, las fuentes se guardan en un repositorio privado y los límites se explican en [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
