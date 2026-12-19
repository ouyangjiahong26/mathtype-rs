# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#licença)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## Introdução

O mathtype-rs é uma ferramenta de leitura e escrita de fórmulas do MathType. Ele oferece um editor de desktop, suplementos para Word e WPS, uma extensão para o LibreOffice e uma linha de comando. As fórmulas são gravadas de volta no documento no formato nativo do MathType e também podem ser convertidas de e para LaTeX, MathML e OMML. As fórmulas de documentos já existentes continuam editáveis, e a numeração das fórmulas e as referências cruzadas do texto não deixam de funcionar por causa de uma edição.

## Casos de uso

### Editar fórmulas MathType já existentes no WPS ou no Linux

Em um documento aberto no WPS ou no Linux, o duplo clique numa fórmula MathType não tem resposta e nenhum símbolo pode ser alterado. Com o mathtype-rs instalado, clique em “Edit Equation” na barra de ferramentas, o editor de desktop abre a fórmula selecionada e, depois de editar, pressione Ctrl+S para gravá-la de volta na posição original. No Word e no WPS no Windows, e no LibreOffice nos três sistemas, o duplo clique na fórmula também abre o editor diretamente, e o Word exige a instalação em modo completo. O WPS para Linux não tem mecanismo de ativação de objetos, e a única entrada é o botão da barra de ferramentas.

O que é gravado de volta é o formato nativo do MathType, com o objeto escrito como `Equation.DSMT4`, e a imagem de pré-visualização, o tamanho e a posição vertical são preservados como estavam. A numeração é gravada como campos do MathType, e as referências como campos REF que apontam para o indicador da numeração. Usuários do MathType que receberem o documento continuam podendo editar com um duplo clique.

### Converter uma tese em LaTeX em um documento Word editável

Quem escreve a tese em LaTeX e precisa entregar uma versão em Word não precisa primeiro compilar em PDF e procurar uma ferramenta para converter. O mathtype-rs converte o código-fonte LaTeX diretamente em docx, com as fórmulas como objetos MathType editáveis, e a numeração e as referências cruzadas são preservadas juntas.

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

O layout segue o preset `school-thesis` ou um arquivo INI que só lista as diferenças, `\input` é expandido de forma recursiva, e as chaves de preset e os itens configuráveis estão em [docs/cli.md](docs/cli.md).

### Outros recursos da linha de comando

| Capacidade | Comando ou entrada |
| --- | --- |
| Conversão de uma única fórmula | `mathtype-rs '\frac{a}{b}' --to omml`, o destino pode ser `latex`, `mathml`, `omml`, `mtef`, `svg`, `png`, `emf` ou `eps` |
| Conversão em lote de um documento inteiro | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| Numeração de fórmulas e referências cruzadas | `mathtype-rs number doc.docx --style chapter --side right` e `mathtype-rs crossref doc.docx --to 2` |
| Quebras de capítulo | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| Redefinição das preferências das fórmulas | `mathtype-rs format-equations doc.docx --preset compact` |
| Exportação para a web | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| Integração com a área de transferência | `mathtype-rs clip-copy` e `mathtype-rs clip-paste` |
| Serviço local de conversão | `mathtype-rs --serve`, com porta temporária, arquivo de descoberta e token, chamado pelo suplemento do WPS e pela extensão do LibreOffice, mas pelo suplemento do Word apenas em "Check Conversion Service", não em seus comandos de fórmula |

Todos os parâmetros dos comandos, os valores padrão, as configurações de fonte e as chaves de preset de LaTeX para docx estão em [docs/cli.md](docs/cli.md).

## Editor e suplementos

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="Editor de desktop" width="430"><br>Editor de desktop</td>
    <td><img src="docs/images/wps-addin.png" alt="Suplemento do WPS" width="430"><br>Suplemento do WPS, faixa de opções “MathType-rs”</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="Extensão do LibreOffice" width="430"><br>Extensão do LibreOffice, menu “MathType-rs” ao lado de “Ferramentas”</td>
    <td><img src="docs/images/word-addin.png" alt="Suplemento do Word" width="430"><br>Suplemento do Word, faixa de opções “MathType-rs”</td>
  </tr>
</table>

As interfaces e as marcas do Microsoft Word, do WPS Office e do LibreOffice mostradas nas capturas de tela pertencem aos seus respectivos titulares e servem apenas para mostrar onde o suplemento fica no aplicativo host.

## Instalação

Baixe em [GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases) o artefato da sua plataforma. Os passos de instalação de cada plataforma, a desinstalação e as perguntas frequentes estão na [seção de instalação da página do projeto](https://ouyangjiahong26.github.io/mathtype-rs/#install) e na parte “Instalação” das notas de Release de cada versão, cujos arquivos-fonte estão em [docs/releases](docs/releases). Abaixo são listadas apenas as entradas.

| Plataforma | Artefato | Conteúdo |
| --- | --- | --- |
| Windows x64 e ARM64 | `mathtype-rs-<versão>-windows-<arquitetura>-setup.exe`, ou o `.zip` de mesmo nome, execute `install.ps1` após descompactar | Editor, suplemento do Word, servidor de objetos OLE, suplemento do WPS e extensão do LibreOffice |
| Linux amd64 e arm64 | `mathtype-rs_<versão>_<arquitetura>.deb`, ou `mathtype-rs-<versão>-linux-<arquitetura>.tar.gz`, execute `apps/wps-addin/install-linux.sh` após descompactar | Editor, arquivos do suplemento do WPS, extensão do LibreOffice e unidade de usuário da ponte de conversão |
| macOS Apple Silicon | `mathtype-rs-<versão>-macos-arm64.tar.gz`, os passos estão no `README.txt` do pacote | Editor, linha de comando e extensão do LibreOffice |

`<arquitetura>` é `x64` ou `arm64` no Windows, e `amd64` ou `arm64` no Linux.

No Windows, a instalação recomendada é feita com uma única linha no PowerShell. O script baixa o pacote da versão mais recente, confere o arquivo com `SHA256SUMS` e então instala, por padrão em modo compacto:

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

O modo compacto instala para o usuário atual e não registra o servidor de objetos OLE, portanto no Word não é possível inserir fórmulas nem editá-las com duplo clique. O modo completo exige privilégios de administrador, e o parâmetro é passado por meio de um bloco de script:

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

O código-fonte do script está em [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1). O instalador não tem assinatura digital, e ao baixar e executá-lo manualmente o SmartScreen bloqueia uma vez, os passos para resolver estão na página do projeto. Na instalação de uma linha, os arquivos são baixados diretamente pelo script, sem passar pelo navegador. O canal winget está descrito em [docs/winget.md](docs/winget.md).

No Linux, use o deb:

```bash
sudo apt install ./mathtype-rs_<versão>_<arquitetura>.deb
mathtype-rs-install-addons   # registra o suplemento do WPS e a extensão do LibreOffice para o usuário atual
```

A instalação dos suplementos a partir de um checkout do código-fonte, as diferenças de plataforma de cada host e as perguntas frequentes estão em [docs/wps-addin-install.md](docs/wps-addin-install.md), [docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md) e [docs/word-addin-install.md](docs/word-addin-install.md).

### Limites por plataforma

| Item | Situação atual |
| --- | --- |
| Duplo clique para abrir o editor | Possível no Word e no WPS no Windows e no LibreOffice nos três sistemas, e o Word exige instalação em modo completo. O WPS para Linux não tem COM nem mecanismo de registro de classes, o `ole-server` só roda no Windows, o duplo clique não abre o editor, e a entrada é o botão “Edit Equation” da barra de ferramentas. O teste na prática está documentado em [docs/wps-activation-report.md](docs/wps-activation-report.md) |
| Inserção de fórmulas | O documento não é fechado e não é preciso salvá-lo antes. O suplemento faz a ponte de conversão gerar um docx de parágrafo único, que o host insere na posição do cursor, e o conteúdo ainda não salvo não é afetado |
| Reinício da numeração, quebras de capítulo e referências cruzadas | Reescritos a partir do arquivo em disco, com um breve fechamento e reabertura ao gravar, e o documento precisa estar salvo |
| Editor gráfico | Requer ambiente de desktop e OpenGL, e no Linux funciona por Wayland ou X11 |
| Windows ARM64 | O instalador exige o Windows 11 ARM64 com suporte à emulação x64. O editor e a ponte de conversão são ARM64 nativos, e o suplemento do Word e o servidor de objetos OLE permanecem x64, carregados pelo Office e pelo WPS ARM64EC. O editor usa OpenGL 3.3 ou superior, e se o driver do dispositivo não o fornecer, instale o pacote de compatibilidade OpenGL/OpenCL/Vulkan da Microsoft. Os prós e contras estão em [ADR 0019](docs/adr/0019-arm64-release-artifacts.md) |
| macOS | O Word for Mac não suporta suplementos COM, e o suplemento do Word e o servidor de objetos OLE não fazem parte do escopo no macOS. A entrada de suplementos JS do WPS for Mac não foi verificada, e o pacote não inclui o suplemento do WPS. O artefato não é assinado nem notarizado, e na primeira execução siga as orientações do Gatekeeper, conforme o `README.txt` do pacote |

## Compilação a partir do código-fonte

Requer Rust 1.85 ou superior, edition 2024. Editor e linha de comando:

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

Também é possível instalar no PATH com `cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs`.

Os três suplementos são construídos separadamente: o suplemento do Word e o servidor de objetos precisam ser compilados no Windows, o suplemento do WPS consiste nos scripts e nos arquivos da faixa de opções em `apps/wps-addin`, e a extensão do LibreOffice é empacotada com `python3 apps/libreoffice-addin/build_oxt.py`. O instalador e o deb são construídos pelos três scripts de empacotamento em `ci/release/`.

A build padrão não inclui as faces de letras Euclid do MathType, e a pré-visualização volta para Latin Modern Math. Quando for preciso uma pré-visualização idêntica à do MathType, execute `tools/fetch-fonts.sh` (`tools\fetch-fonts.ps1` no Windows) para extrair as fontes da instalação local do MathType, depois compile com a feature `euclid-fonts` e use `--font-report` para conferir a origem das cinco faces de letras. O diretório das fontes é definido por `MATHTYPE_RS_FONT_DIR`, e o uso está no início do script. As fontes não são distribuídas com o repositório, e os limites estão em [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## Documentação

A página do projeto, o tutorial e os documentos abaixo estão disponíveis por enquanto apenas em chinês.

| Documento | Conteúdo |
| --- | --- |
| [Página do projeto](https://ouyangjiahong26.github.io/mathtype-rs/) | Entrada do produto, escrita de volta em quatro passos, capacidades e evidências, instalação e plataformas |
| [Tutorial de LaTeX para docx](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | Tutorial em quatro etapas, em um subcaminho do site |
| [docs/cli.md](docs/cli.md) | Todos os parâmetros da linha de comando e exemplos |
| [docs/architecture.md](docs/architecture.md) | Restrições de design, mapa de crates, interoperabilidade de formatos, integração com os hosts, armazenamento de objetos |
| Documentação de instalação dos suplementos | Instalação manual, verificação, desinstalação e perguntas frequentes do [WPS (Windows)](docs/wps-addin-install.md), do [WPS (Linux)](docs/wps-addin-linux-install.md) e do [Word](docs/word-addin-install.md) |
| [docs/testing.md](docs/testing.md) | Comandos de verificação, dependências externas, CI |
| [docs/releases](docs/releases) | Arquivos-fonte das notas de Release de cada versão |
| [docs/adr](docs/adr) | Registro de decisões de arquitetura |
| [docs/templates](docs/templates) | Esqueletos de documentos, ADRs, comentários e mensagens de commit |
| [GLOSSARY.md](GLOSSARY.md) | Vocabulário do domínio, é a referência quando um conceito do domínio é mencionado |
| [AGENTS.md](AGENTS.md) | Convenções de colaboração e escrita |

## Como contribuir

As convenções de colaboração e escrita estão em [AGENTS.md](AGENTS.md), as regras para issues, PRs e branches em [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md), e os comandos de verificação e a CI em [docs/testing.md](docs/testing.md).

## Agradecimentos

Fontes:

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math): a fonte matemática que o `mt-render` distribui com o pacote, e o texto da licença está em [third-party-licenses](third-party-licenses/README.md).
- Euclid Math One, Euclid Math Two, Euclid Fraktur do MathType e suas variantes em negrito: não ficam no repositório de código-fonte nem no pacote de código-fonte do crate, e não são distribuídas separadamente. A build de lançamento incorpora cinco faces de letras, as fontes ficam em um repositório privado, e a origem e o escopo estão em `assets/fonts/mathtype/NOTICE`, com os limites em [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk): o subconjunto de caracteres chineses `crates/mt-render/tests/data/cjk-subset.otf` usado nos testes do `mt-render`, distribuído sob a SIL Open Font License 1.1, com a origem e o texto da licença no `NOTICE` do mesmo diretório.

Dependências:

- [quick-xml](https://github.com/tafia/quick-xml): usado por `mt-mathml` e `mt-omml` para analisar XML não confiável.
- [cfb](https://github.com/mdsteele/rust-cfb): usado por `mt-mtef` para ler e gravar o contêiner de arquivos compostos OLE.
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser): lê contornos de glifos e métricas de arquivos de fonte.
- [png](https://github.com/image-rs/image-png): usado por `mt-render` para a codificação de PNG.
- [eframe e egui](https://github.com/emilk/egui): janela e interface em modo imediato do editor de desktop.
- [windows-rs](https://github.com/microsoft/windows-rs): interoperabilidade COM e OLE do `ole-server` e do `word-addin`.

## Licença

O código é licenciado sob MIT OR Apache-2.0, e o texto completo está em [LICENSE-MIT](LICENSE-MIT) e [LICENSE-APACHE](LICENSE-APACHE). Os endereços originais são <https://opensource.org/license/mit> e <https://www.apache.org/licenses/LICENSE-2.0.txt>.

A Latin Modern Math é distribuída com o `mt-render` sob a GUST Font License 1.0 e a LPPL 1.3c. Os dois textos originais estão guardados em [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt) e [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt). Os endereços originais são <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> e <https://mirrors.ctan.org/macros/latex/base/lppl.txt>.

As fontes Euclid do MathType são usadas conforme a EULA do MathType for Office Tools. O PDF do texto original do acordo está guardado em [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf), e o [texto puro no mesmo diretório](third-party-licenses/MathType-EULA-2026.txt) é uma cópia para busca extraída desse PDF. O endereço original é <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement>. As fontes não ficam no repositório de código-fonte nem no pacote de código-fonte do crate, não são distribuídas separadamente e não podem ser modificadas. A build de lançamento incorpora as cinco faces de letras nos binários conforme a EULA 2.4.2, as fontes ficam em um repositório privado, e os limites estão em [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
