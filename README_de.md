# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#lizenz)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## Übersicht

mathtype-rs ist ein Werkzeug zum Lesen und Schreiben von MathType-Formeln. Es bietet einen Desktop-Editor, Add-ins für Word und WPS, eine LibreOffice-Erweiterung und eine Kommandozeile. Formeln werden im nativen MathType-Format zurück in das Dokument geschrieben und lassen sich in beide Richtungen in LaTeX, MathML und OMML umwandeln. Formeln in bestehenden Dokumenten bleiben bearbeitbar, Formelnummern und Querverweise im Fließtext gehen durch das Bearbeiten nicht verloren.

## Anwendungsfälle

### Vorhandene MathType-Formeln in WPS oder unter Linux bearbeiten

Öffnet man ein Dokument in WPS oder unter Linux, passiert beim Doppelklick auf eine MathType-Formel nichts, kein einziges Symbol lässt sich ändern. Nach der Installation von mathtype-rs genügt ein Klick auf „Edit Equation“ in der Symbolleiste. Der Desktop-Editor öffnet die ausgewählte Formel, nach dem Bearbeiten wird sie mit Ctrl+S an die ursprüngliche Stelle zurückgeschrieben. In Word und WPS unter Windows sowie in LibreOffice auf allen drei Systemen öffnet ein Doppelklick auf die Formel zudem direkt den Editor, für Word ist die Installation im vollständigen Modus nötig. Die Linux-Version von WPS hat keinen Mechanismus zur Objektaktivierung, der einzige Einstieg ist die Schaltfläche in der Symbolleiste.

Zurückgeschrieben wird das native MathType-Format, das Objekt wird als `Equation.DSMT4` geschrieben, Vorschaubild, Größe und vertikale Position bleiben unverändert erhalten. Die Nummer wird als MathType-Feld geschrieben, der Verweis als REF-Feld, das auf das Lesezeichen der Nummer zeigt. Wer das Dokument mit MathType öffnet, kann die Formeln weiterhin per Doppelklick bearbeiten.

### Eine in LaTeX geschriebene Arbeit in ein bearbeitbares Word-Dokument umwandeln

Wer eine in LaTeX geschriebene Arbeit als Word-Fassung abgeben muss, muss sie nicht erst nach PDF kompilieren und dann ein Werkzeug für die Umwandlung suchen. mathtype-rs wandelt den LaTeX-Quelltext direkt in docx um, die Formeln sind bearbeitbare MathType-Objekte, Nummerierung und Querverweise bleiben ebenfalls erhalten.

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

Das Layout richtet sich nach der Voreinstellung `school-thesis` oder nach einer INI-Datei, die nur die Abweichungen enthält. `\input` wird rekursiv aufgelöst, die Schlüssel der Voreinstellungen und die konfigurierbaren Einträge stehen in [docs/cli.md](docs/cli.md).

### Weitere Kommandozeilenfunktionen

| Fähigkeit | Befehl oder Einstieg |
| --- | --- |
| Einzelne Formeln umwandeln | `mathtype-rs '\frac{a}{b}' --to omml`, mögliche Ziele sind `latex`, `mathml`, `omml`, `mtef`, `svg`, `png`, `emf` und `eps` |
| Ganze Dokumente stapelweise umwandeln | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| Formelnummerierung und Querverweise | `mathtype-rs number doc.docx --style chapter --side right` und `mathtype-rs crossref doc.docx --to 2` |
| Kapitelumbrüche | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| Formeleinstellungen zurücksetzen | `mathtype-rs format-equations doc.docx --preset compact` |
| Webseite exportieren | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| Austausch über die Zwischenablage | `mathtype-rs clip-copy` und `mathtype-rs clip-paste` |
| Lokaler Umwandlungsdienst | `mathtype-rs --serve`, mit temporärem Port, Discovery-Datei und Token. Das WPS-Add-in und die LibreOffice-Erweiterung rufen ihn auf, das Word-Add-in nur für „Check Conversion Service“, nicht für seine Formelbefehle |

Alle Parameter der Befehle, Standardwerte, Schrifteinstellungen und die Voreinstellungsschlüssel für den Weg von LaTeX nach docx stehen in [docs/cli.md](docs/cli.md).

## Editor und Add-ins

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="Desktop-Editor" width="430"><br>Desktop-Editor</td>
    <td><img src="docs/images/wps-addin.png" alt="WPS-Add-in" width="430"><br>WPS-Add-in, Registerkarte „MathType-rs“ im Menüband</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="LibreOffice-Erweiterung" width="430"><br>LibreOffice-Erweiterung, Menü „MathType-rs“ neben „Extras“</td>
    <td><img src="docs/images/word-addin.png" alt="Word-Add-in" width="430"><br>Word-Add-in, Registerkarte „MathType-rs“ im Menüband</td>
  </tr>
</table>

Die in den Screenshots gezeigten Oberflächen von Microsoft Word, WPS Office und LibreOffice sowie deren Marken gehören den jeweiligen Rechteinhabern und dienen nur dazu, die Position des Add-ins in der Hostanwendung zu zeigen.

## Installation

Laden Sie die Artefakte für Ihre Plattform von [GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases) herunter. Die Installationsschritte für jede Plattform, die Deinstallation und häufige Fragen stehen im [Installationsabschnitt der Projektseite](https://ouyangjiahong26.github.io/mathtype-rs/#install) und im Abschnitt „Installation“ der Release-Hinweise jeder Version, die Quelldateien liegen in [docs/releases](docs/releases). Im Folgenden stehen nur die Einstiege.

| Plattform | Artefakt | Inhalt |
| --- | --- | --- |
| Windows x64 und ARM64 | `mathtype-rs-<Version>-windows-<Arch>-setup.exe`, oder das gleichnamige `.zip`, nach dem Entpacken `install.ps1` ausführen | Editor, Word-Add-in, OLE-Objektserver, WPS-Add-in und LibreOffice-Erweiterung |
| Linux amd64 und arm64 | `mathtype-rs_<Version>_<Arch>.deb`, oder `mathtype-rs-<Version>-linux-<Arch>.tar.gz`, nach dem Entpacken `apps/wps-addin/install-linux.sh` ausführen | Editor, Dateien des WPS-Add-ins, LibreOffice-Erweiterung und User-Unit der Bridge |
| macOS Apple Silicon | `mathtype-rs-<Version>-macos-arm64.tar.gz`, die Schritte stehen in der im Paket enthaltenen `README.txt` | Editor, Kommandozeile und LibreOffice-Erweiterung |

`<Arch>` ist unter Windows `x64` oder `arm64`, unter Linux `amd64` oder `arm64`.

Unter Windows empfiehlt sich die Installation mit einer Zeile in PowerShell. Das Skript lädt das neueste Release-Paket herunter, prüft es gegen `SHA256SUMS` und installiert es, standardmäßig im kompakten Modus:

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

Der kompakte Modus installiert für den aktuellen Benutzer und registriert den OLE-Objektserver nicht, in Word lassen sich Formeln dann weder einfügen noch per Doppelklick bearbeiten. Der vollständige Modus verlangt Administratorrechte, der Parameter wird über einen Skriptblock übergeben:

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

Den Quelltext des Skripts finden Sie unter [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1). Das Installationspaket ist nicht digital signiert, beim manuellen Herunterladen und Ausführen blockiert SmartScreen den Start einmal, die Schritte zur Behandlung stehen auf der Projektseite. Bei der Installation mit einer Zeile lädt das Skript die Dateien direkt herunter, ohne Umweg über den Browser. Zum winget-Kanal siehe [docs/winget.md](docs/winget.md).

Unter Linux per deb:

```bash
sudo apt install ./mathtype-rs_<Version>_<Arch>.deb
mathtype-rs-install-addons   # Registriert das WPS-Add-in und die LibreOffice-Erweiterung für den aktuellen Benutzer
```

Die Installation der Add-ins aus einem ausgecheckten Quellcode, die Plattformunterschiede der einzelnen Hosts und häufige Fragen stehen in [docs/wps-addin-install.md](docs/wps-addin-install.md), [docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md) und [docs/word-addin-install.md](docs/word-addin-install.md).

### Plattformgrenzen

| Punkt | Stand |
| --- | --- |
| Doppelklick öffnet den Editor | In Word und WPS unter Windows sowie in LibreOffice auf allen drei Systemen möglich, für Word ist die Installation im vollständigen Modus nötig. Die Linux-Version von WPS hat weder COM noch einen Mechanismus zur Klassenregistrierung, `ole-server` läuft nur unter Windows, ein Doppelklick öffnet den Editor nicht, der Einstieg ist die Schaltfläche „Edit Equation“ in der Symbolleiste, Testergebnisse stehen in [docs/wps-activation-report.md](docs/wps-activation-report.md) |
| Formeln einfügen | Das Dokument wird nicht geschlossen, ein vorheriges Speichern ist nicht nötig. Das Add-in lässt die Bridge ein docx mit nur einem Absatz erzeugen, das die Hostanwendung anschließend an der Cursorposition einfügt, ungespeicherte Inhalte bleiben unberührt |
| Nummerierung zurücksetzen, Kapitelumbrüche, Querverweise | Die Datei auf der Festplatte wird umgeschrieben, beim Zurückschreiben wird das Dokument kurz geschlossen und wieder geöffnet, es muss gespeichert sein |
| Grafischer Editor | Braucht eine Desktop-Umgebung und OpenGL, unter Linux über Wayland oder X11 |
| Windows ARM64 | Das Installationspaket verlangt Windows 11 ARM64 mit Unterstützung für x64-Emulation. Editor und Bridge sind natives ARM64, Word-Add-in und OLE-Objektserver bleiben x64 und werden von den ARM64EC-Varianten von Office und WPS geladen. Der Editor nutzt OpenGL 3.3 oder neuer, liefert der Gerätetreiber das nicht, installieren Sie das OpenGL/OpenCL/Vulkan-Kompatibilitätspaket von Microsoft. Die Abwägungen stehen in [ADR 0019](docs/adr/0019-arm64-release-artifacts.md) |
| macOS | Word for Mac unterstützt keine COM-Add-ins, Word-Add-in und OLE-Objektserver liegen nicht im Umfang für macOS. Der Einstieg über das JS-Add-in in WPS for Mac ist nicht überprüft, das Paket enthält kein WPS-Add-in. Die Artefakte sind weder signiert noch notarisiert, beim ersten Start folgen Sie den Hinweisen von Gatekeeper, siehe die im Paket enthaltene `README.txt` |

## Aus dem Quellcode bauen

Vorausgesetzt werden Rust 1.85 oder neuer, Edition 2024. Editor und Kommandozeile:

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

Alternativ installiert `cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs` das Programm ins PATH.

Die drei Add-ins werden getrennt gebaut: Word-Add-in und Objektserver müssen unter Windows kompiliert werden, das WPS-Add-in besteht aus Skripten und Menübanddateien in `apps/wps-addin`, die LibreOffice-Erweiterung wird mit `python3 apps/libreoffice-addin/build_oxt.py` verpackt. Installationspaket und deb bauen die drei Verpackungsskripte unter `ci/release/`.

Der Standardbau enthält die Euclid-Schriftvarianten von MathType nicht, die Vorschau fällt auf Latin Modern Math zurück. Wer eine mit MathType übereinstimmende Vorschau braucht, führt `tools/fetch-fonts.sh` aus (unter Windows `tools\fetch-fonts.ps1`), um die Schriften aus der lokalen MathType-Installation zu holen, baut danach mit dem Feature `euclid-fonts` und prüft mit `--font-report` die Herkunft der fünf Schriftvarianten. Das Schriftverzeichnis wird über `MATHTYPE_RS_FONT_DIR` festgelegt, die Verwendung steht am Anfang des Skripts. Die Schriften werden nicht mit dem Repository verteilt, die Abgrenzung steht in [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## Dokumentation

Projektseite, Tutorial und die folgenden Dokumente gibt es bisher nur auf Chinesisch.

| Dokument | Inhalt |
| --- | --- |
| [Projektseite](https://ouyangjiahong26.github.io/mathtype-rs/) | Einstieg ins Produkt, Rückschreiben in vier Schritten, Fähigkeiten und Belege, Installation und Plattformen |
| [Tutorial von LaTeX nach docx](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | Tutorial in vier Phasen, Unterpfad der Projektseite |
| [docs/cli.md](docs/cli.md) | Alle Parameter der Kommandozeile mit Beispielen |
| [docs/architecture.md](docs/architecture.md) | Entwurfsbedingungen, Crate-Übersicht, Austausch zwischen den Formaten, Host-Integration, Objektspeicherung |
| Installationsdokumentation der Add-ins | Manuelle Installation, Prüfung, Deinstallation und häufige Fragen für [WPS (Windows)](docs/wps-addin-install.md), [WPS (Linux)](docs/wps-addin-linux-install.md) und [Word](docs/word-addin-install.md) |
| [docs/testing.md](docs/testing.md) | Prüfbefehle, externe Abhängigkeiten, CI |
| [docs/releases](docs/releases) | Quelldateien der Release-Hinweise jeder Version |
| [docs/adr](docs/adr) | Architekturentscheidungen |
| [docs/templates](docs/templates) | Gerüste für Dokumente, ADRs, Kommentare und Commit-Meldungen |
| [GLOSSARY.md](GLOSSARY.md) | Fachwörter, bei Fachbegriffen ist diese Datei maßgeblich |
| [AGENTS.md](AGENTS.md) | Regeln für Zusammenarbeit und Schreiben |

## Mitwirken

Regeln für Zusammenarbeit und Schreiben stehen in [AGENTS.md](AGENTS.md), Regeln für Issues, PRs und Branches in [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md), Prüfbefehle und CI in [docs/testing.md](docs/testing.md).

## Danksagung

Schriften:

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math): die mathematische Schrift, die `mt-render` mit dem Paket verteilt, den Lizenzwortlaut finden Sie in [third-party-licenses](third-party-licenses/README.md).
- Euclid Math One, Euclid Math Two und Euclid Fraktur von MathType samt den fetten Varianten: Sie liegen weder im Quellrepository noch im Crate-Quellpaket und werden auch nicht einzeln verteilt. Die Release-Builds betten fünf Schriftvarianten ein, die Schriften liegen in einem privaten Repository, Herkunft und Umfang stehen in `assets/fonts/mathtype/NOTICE`, die Abgrenzung in [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk): die von den Tests von `mt-render` verwendete Teilmenge der Han-Schriftzeichen in `crates/mt-render/tests/data/cjk-subset.otf`, unter SIL Open Font License 1.1, Herkunft und Lizenzwortlaut stehen in der `NOTICE` im selben Verzeichnis.

Abhängigkeiten:

- [quick-xml](https://github.com/tafia/quick-xml): `mt-mathml` und `mt-omml` parsen damit nicht vertrauenswürdige XML-Eingaben.
- [cfb](https://github.com/mdsteele/rust-cfb): `mt-mtef` liest und schreibt damit OLE-Compound-File-Container.
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser): liest Glyphenkonturen und Metriken aus Schriftdateien.
- [png](https://github.com/image-rs/image-png): `mt-render` codiert damit PNG.
- [eframe und egui](https://github.com/emilk/egui): Fenster und Immediate-Mode-Oberfläche des Desktop-Editors.
- [windows-rs](https://github.com/microsoft/windows-rs): COM- und OLE-Interoperabilität von `ole-server` und `word-addin`.

## Lizenz

Der Code steht unter MIT OR Apache-2.0, den vollständigen Wortlaut finden Sie in [LICENSE-MIT](LICENSE-MIT) und [LICENSE-APACHE](LICENSE-APACHE). Die Originale liegen unter <https://opensource.org/license/mit> und <https://www.apache.org/licenses/LICENSE-2.0.txt>.

Latin Modern Math wird mit `mt-render` verteilt und steht unter der GUST Font License 1.0 und der LPPL 1.3c. Beide Wortlaute liegen in [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt) und [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt). Die Originale liegen unter <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> und <https://mirrors.ctan.org/macros/latex/base/lppl.txt>.

Die Euclid-Schriften von MathType werden nach der EULA von MathType for Office Tools verwendet. Das PDF mit dem Wortlaut der Vereinbarung liegt in [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf), der [Reintext im selben Verzeichnis](third-party-licenses/MathType-EULA-2026.txt) ist eine zum Durchsuchen bestimmte Kopie, die aus diesem PDF gewonnen wurde. Das Original liegt unter <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement>. Die Schriften liegen weder im Quellrepository noch im Crate-Quellpaket und werden auch nicht einzeln verteilt, sie dürfen nicht verändert werden. Die Release-Builds betten gemäß EULA 2.4.2 fünf Schriftvarianten in die Binärdateien ein, die Schriften liegen in einem privaten Repository, die Abgrenzung steht in [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
