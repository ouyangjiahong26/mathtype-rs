# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#licence)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## Présentation

mathtype-rs lit et écrit les équations MathType. Il fournit un éditeur de bureau, des compléments pour Word et WPS, une extension LibreOffice et une ligne de commande. Les équations sont réécrites dans le document au format natif de MathType et peuvent aussi être converties depuis et vers LaTeX, MathML et OMML. Les équations des documents existants restent modifiables, et la numérotation des équations comme les renvois du corps du texte ne sont pas invalidés quand une équation est modifiée.

## Cas d’utilisation

### Modifier des équations MathType existantes dans WPS ou sous Linux

Quand un document est ouvert dans WPS ou sous Linux, un double-clic sur une équation MathType ne fait rien et pas un seul symbole ne peut être modifié. Installez mathtype-rs, cliquez sur « Edit Equation » dans la barre d’outils, l’éditeur de bureau ouvre l’équation sélectionnée, et une fois la modification faite, Ctrl+S la réécrit à son emplacement d’origine. Word et WPS sous Windows ainsi que LibreOffice sur les trois systèmes peuvent aussi ouvrir l’éditeur par un double-clic sur l’équation, ce qui exige pour Word une installation en mode complet. WPS pour Linux n’a pas de mécanisme d’activation d’objets, le bouton de la barre d’outils est donc le seul point d’entrée.

Ce qui est réécrit est le format natif de MathType, l’objet est écrit sous `Equation.DSMT4`, et l’image d’aperçu, la taille et la position verticale sont conservées telles quelles. Les numéros sont écrits dans des champs de MathType, et les renvois sous forme de champs REF qui pointent vers les signets de numérotation. Les utilisateurs de MathType qui reçoivent le document peuvent toujours double-cliquer pour modifier.

### Transformer un mémoire LaTeX en document Word modifiable

Quand un mémoire écrit en LaTeX doit être remis au format Word, inutile de le compiler d’abord en PDF puis de chercher un outil de conversion. mathtype-rs convertit directement le code source LaTeX en docx, les équations sont des objets MathType modifiables, et la numérotation et les renvois sont conservés au passage.

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

La mise en page suit le préréglage `school-thesis` ou un fichier INI qui ne liste que les différences, `\input` est développé récursivement, et les clés de préréglage ainsi que les options configurables sont documentés dans [docs/cli.md](docs/cli.md).

### Autres capacités de la ligne de commande

| Capacité | Commande ou point d’entrée |
| --- | --- |
| Conversion d’une seule équation dans les deux sens | `mathtype-rs '\frac{a}{b}' --to omml`. La cible peut être `latex`, `mathml`, `omml`, `mtef`, `svg`, `png`, `emf` ou `eps` |
| Conversion par lot d’un document entier | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| Numérotation des équations et renvois | `mathtype-rs number doc.docx --style chapter --side right` et `mathtype-rs crossref doc.docx --to 2` |
| Sauts de chapitre | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| Réinitialisation des préférences des équations | `mathtype-rs format-equations doc.docx --preset compact` |
| Export de pages web | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| Échange par le presse-papiers | `mathtype-rs clip-copy` et `mathtype-rs clip-paste` |
| Service de conversion local | `mathtype-rs --serve`, un port temporaire, un fichier de découverte et un jeton. Le complément WPS et l’extension LibreOffice l’appellent, le complément Word ne l’utilise pas pour ses commandes d’équation et le sonde seulement dans « Check Conversion Service » |

Tous les paramètres des commandes, les valeurs par défaut, les réglages de polices et les clés de préréglage de LaTeX vers docx sont documentés dans [docs/cli.md](docs/cli.md).

## Éditeur et compléments

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="Éditeur de bureau" width="430"><br>Éditeur de bureau</td>
    <td><img src="docs/images/wps-addin.png" alt="Complément WPS" width="430"><br>Complément WPS, onglet « MathType-rs » du ruban</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="Extension LibreOffice" width="430"><br>Extension LibreOffice, menu « MathType-rs » à côté de « Outils »</td>
    <td><img src="docs/images/word-addin.png" alt="Complément Word" width="430"><br>Complément Word, onglet « MathType-rs » du ruban</td>
  </tr>
</table>

Les interfaces et marques de Microsoft Word, WPS Office et LibreOffice visibles dans les captures d’écran appartiennent à leurs propriétaires respectifs et ne servent qu’à indiquer où les compléments se situent dans leur hôte.

## Installation

Téléchargez les artefacts de votre plateforme depuis [GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases). Les étapes d’installation de chaque plateforme, la désinstallation et les questions fréquentes figurent dans [la section Installation de la page d’accueil du projet](https://ouyangjiahong26.github.io/mathtype-rs/#install) et dans la partie « Installation » des notes de version de chaque publication, dont les fichiers source sont dans [docs/releases](docs/releases). Seuls les points d’entrée sont listés ci-dessous.

| Plateforme | Artefacts | Contenu |
| --- | --- | --- |
| Windows x64 et ARM64 | `mathtype-rs-<version>-windows-<arch>-setup.exe`, ou le `.zip` du même nom, puis lancer `install.ps1` après extraction | Éditeur, complément Word, serveur d’objets OLE, complément WPS et extension LibreOffice |
| Linux amd64 et arm64 | `mathtype-rs_<version>_<arch>.deb`, ou `mathtype-rs-<version>-linux-<arch>.tar.gz`, puis lancer `apps/wps-addin/install-linux.sh` après extraction | Éditeur, fichiers du complément WPS, extension LibreOffice et unités utilisateur systemd de la passerelle de conversion |
| macOS Apple Silicon | `mathtype-rs-<version>-macos-arm64.tar.gz`, les étapes sont dans `README.txt` dans le paquet | Éditeur, ligne de commande et extension LibreOffice |

`<arch>` vaut `x64` ou `arm64` sous Windows, et `amd64` ou `arm64` sous Linux.

Sous Windows, la voie recommandée est l’installation en une ligne dans PowerShell : le script télécharge le paquet de la dernière version, le vérifie avec `SHA256SUMS`, puis l’installe en mode compact par défaut.

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

Le mode compact installe pour l’utilisateur courant et n’enregistre pas le serveur d’objets OLE, donc impossible dans Word d’insérer des équations ou de les modifier par double-clic. Le mode complet demande des droits d’administrateur, et l’argument est passé via un bloc de script :

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

Le code source du script est dans [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1). Le programme d’installation n’a pas de signature numérique, SmartScreen le bloque donc une fois quand on lance une copie téléchargée manuellement, et la marche à suivre figure sur la page d’accueil du projet. Les fichiers de l’installation en une ligne sont téléchargés directement par le script, sans passer par un navigateur. Pour le canal winget, voir [docs/winget.md](docs/winget.md).

Sous Linux, utilisez le paquet deb :

```bash
sudo apt install ./mathtype-rs_<version>_<arch>.deb
mathtype-rs-install-addons   # Enregistre le complément WPS et l’extension LibreOffice pour l’utilisateur courant
```

L’installation des compléments depuis un checkout des sources, les différences de plateforme entre hôtes et les questions fréquentes sont couvertes dans [docs/wps-addin-install.md](docs/wps-addin-install.md), [docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md) et [docs/word-addin-install.md](docs/word-addin-install.md).

### Limites par plateforme

| Point | État actuel |
| --- | --- |
| Double-clic pour ouvrir l’éditeur | Fonctionne dans Word et WPS sous Windows et dans LibreOffice sur les trois systèmes. Word exige une installation en mode complet. WPS pour Linux n’a ni COM ni mécanisme d’enregistrement de classes et `ole-server` ne tourne que sous Windows. Le double-clic n’ouvre donc pas l’éditeur, le point d’entrée est le bouton « Edit Equation » de la barre d’outils. Les résultats des tests sont dans [docs/wps-activation-report.md](docs/wps-activation-report.md) |
| Insertion d’équations | Ne ferme pas le document et n’exige pas d’enregistrement préalable. Le complément fait générer à la passerelle un docx d’un seul paragraphe, que l’hôte insère ensuite à l’emplacement du curseur, le contenu non enregistré n’est pas affecté |
| Réinitialisation de la numérotation, sauts de chapitre, renvois | Réécrit le fichier sur disque, en le fermant puis en le rouvrant brièvement au moment de l’écriture, et exige que le document soit enregistré |
| Éditeur graphique | Nécessite un environnement de bureau et OpenGL. Sous Linux, il fonctionne avec Wayland ou X11 |
| Windows ARM64 | Le programme d’installation exige Windows 11 ARM64 avec prise en charge de l’émulation x64. L’éditeur et la passerelle sont en ARM64 natif, tandis que le complément Word et le serveur d’objets OLE restent en x64 et sont chargés par les versions ARM64EC d’Office et de WPS. L’éditeur utilise OpenGL 3.3 ou une version ultérieure. Si le pilote du périphérique ne le fournit pas, installez le pack de compatibilité OpenGL/OpenCL/Vulkan de Microsoft. Pour les compromis, voir [ADR 0019](docs/adr/0019-arm64-release-artifacts.md) |
| macOS | Word for Mac ne prend pas en charge les compléments COM, le complément Word et le serveur d’objets OLE sont donc hors périmètre sous macOS. Le point d’entrée du complément JS de WPS for Mac n’est pas vérifié, et le paquet n’inclut pas le complément WPS. Les artefacts ne sont ni signés ni notariés. Suivez les invites de Gatekeeper au premier lancement, voir `README.txt` dans le paquet |

## Compiler depuis les sources

Nécessite Rust 1.85 ou une version ultérieure, édition 2024. Éditeur et ligne de commande :

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

Vous pouvez aussi l’installer dans le PATH avec `cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs`.

Les trois compléments se construisent séparément : le complément Word et le serveur d’objets doivent être compilés sous Windows, le complément WPS se compose des scripts et des fichiers de ruban dans `apps/wps-addin`, et l’extension LibreOffice est empaquetée avec `python3 apps/libreoffice-addin/build_oxt.py`. Le programme d’installation et le paquet deb sont construits par les trois scripts d’empaquetage sous `ci/release/`.

Le build par défaut n’inclut pas les fontes alphabétiques Euclid de MathType et l’aperçu se rabat sur Latin Modern Math. Quand un aperçu identique à celui de MathType est nécessaire, lancez `tools/fetch-fonts.sh` (`tools\fetch-fonts.ps1` sous Windows) pour prendre les polices dans l’installation MathType de la machine, puis compilez avec la fonctionnalité `euclid-fonts` et utilisez `--font-report` pour vérifier la provenance des cinq fontes alphabétiques. Le répertoire des polices est fixé par `MATHTYPE_RS_FONT_DIR`, son usage est expliqué en tête du script. Les polices ne sont pas distribuées avec le dépôt, le périmètre est décrit dans [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## Documentation

La page d’accueil du projet, le tutoriel et les documents ci-dessous n’existent pour l’instant qu’en chinois.

| Document | Contenu |
| --- | --- |
| [Page d’accueil du projet](https://ouyangjiahong26.github.io/mathtype-rs/) | Point d’entrée du produit, réécriture en quatre étapes, capacités et preuves, installation et plateformes |
| [Tutoriel de LaTeX vers docx](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | Tutoriel en quatre étapes, sous-chemin du site |
| [docs/cli.md](docs/cli.md) | Tous les paramètres de la ligne de commande et des exemples |
| [docs/architecture.md](docs/architecture.md) | Contraintes de conception, carte des crates, conversion entre formats, intégration aux hôtes, stockage des objets |
| Documentation d’installation des compléments | Installation manuelle, vérification, désinstallation et questions fréquentes pour [WPS (Windows)](docs/wps-addin-install.md), [WPS (Linux)](docs/wps-addin-linux-install.md) et [Word](docs/word-addin-install.md) |
| [docs/testing.md](docs/testing.md) | Commandes de vérification, dépendances externes, CI |
| [docs/releases](docs/releases) | Fichiers source des notes de version de chaque publication |
| [docs/adr](docs/adr) | Registre des décisions d’architecture |
| [docs/templates](docs/templates) | Squelettes des documents, ADR, commentaires et messages de commit |
| [GLOSSARY.md](GLOSSARY.md) | Vocabulaire du domaine, fait autorité dès qu’un concept du domaine est mentionné |
| [AGENTS.md](AGENTS.md) | Conventions de collaboration et de rédaction |

## Contribuer

Les conventions de collaboration et de rédaction sont dans [AGENTS.md](AGENTS.md), les règles pour les issues, les PR et les branches dans [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md), et les commandes de vérification et la CI dans [docs/testing.md](docs/testing.md).

## Remerciements

Polices :

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math) : la police mathématique que `mt-render` distribue avec son paquet. Le texte de la licence est dans [third-party-licenses](third-party-licenses/README.md).
- Euclid Math One, Euclid Math Two, Euclid Fraktur de MathType et leurs variantes en gras : elles ne figurent ni dans le dépôt des sources ni dans les paquets source des crates, et ne sont pas distribuées séparément. Les builds de publication embarquent les cinq fontes alphabétiques, les polices sont conservées dans un dépôt privé, leur origine et leur portée sont dans `assets/fonts/mathtype/NOTICE`, le périmètre est décrit dans [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk) : le sous-ensemble de caractères chinois `crates/mt-render/tests/data/cjk-subset.otf` utilisé par les tests de `mt-render`, sous SIL Open Font License 1.1. L’origine et le texte de la licence sont dans `NOTICE` dans le même répertoire.

Dépendances :

- [quick-xml](https://github.com/tafia/quick-xml) : utilisé par `mt-mathml` et `mt-omml` pour analyser du XML non fiable.
- [cfb](https://github.com/mdsteele/rust-cfb) : utilisé par `mt-mtef` pour lire et écrire les conteneurs de fichiers composés OLE.
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser) : lit les contours de glyphes et les métriques des fichiers de police.
- [png](https://github.com/image-rs/image-png) : utilisé par `mt-render` pour l’encodage PNG.
- [eframe et egui](https://github.com/emilk/egui) : la fenêtre et l’interface en mode immédiat de l’éditeur de bureau.
- [windows-rs](https://github.com/microsoft/windows-rs) : interopérabilité COM et OLE pour `ole-server` et `word-addin`.

## Licence

Le code est sous MIT OR Apache-2.0, les textes complets sont dans [LICENSE-MIT](LICENSE-MIT) et [LICENSE-APACHE](LICENSE-APACHE). Les textes originaux se trouvent à <https://opensource.org/license/mit> et <https://www.apache.org/licenses/LICENSE-2.0.txt>.

Latin Modern Math est distribué avec `mt-render` sous GUST Font License 1.0 et LPPL 1.3c. Les deux textes sont conservés dans [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt) et [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt). Les textes originaux se trouvent à <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> et <https://mirrors.ctan.org/macros/latex/base/lppl.txt>.

Les polices Euclid de MathType sont utilisées selon les termes de la MathType for Office Tools EULA. Un PDF du texte du contrat est conservé dans [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf), et [le texte brut du même répertoire](third-party-licenses/MathType-EULA-2026.txt) est une copie de recherche extraite de ce PDF. Le texte original se trouve à <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement>. Les polices ne figurent ni dans le dépôt des sources ni dans les paquets source des crates, ne sont pas distribuées séparément et ne doivent pas être modifiées. Les builds de publication embarquent les cinq fontes alphabétiques dans les binaires comme l’autorise la clause 2.4.2 de l’EULA, les polices sont conservées dans un dépôt privé, le périmètre est décrit dans [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
