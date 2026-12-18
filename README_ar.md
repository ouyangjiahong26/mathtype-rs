# mathtype-rs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner.svg" alt="mathtype-rs" width="100%">
</picture>

[English](README_en.md) | [简体中文](README.md) | [繁體中文](README_zh-TW.md) | [日本語](README_ja.md) | [한국어](README_ko.md) | [Русский](README_ru.md) | [Français](README_fr.md) | [Deutsch](README_de.md) | [Español](README_es.md) | [Português](README_pt.md) | [العربية](README_ar.md)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#الترخيص)
[![CI](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ouyangjiahong26/mathtype-rs/actions/workflows/ci.yml)
![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![Windows x64/ARM64](https://img.shields.io/badge/Windows-x64%20%7C%20ARM64-0078D4)
![Linux amd64/arm64](https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-FCC624)
![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-999999)

## نظرة عامة

mathtype-rs أداة لقراءة معادلات MathType وكتابتها. توفر محرر سطح مكتب، وإضافات Word و WPS، وامتداد LibreOffice، وسطر أوامر. تُكتب المعادلات مرة أخرى في المستند بصيغة MathType الأصلية، ويمكن أيضاً التحويل المتبادل مع LaTeX و MathML و OMML. تبقى المعادلات في المستندات الموجودة قابلة للتحرير، ولا يُبطل التحرير ترقيم المعادلات ولا المراجع المتقاطعة في متن النص.

## سيناريوهات الاستخدام

### تعديل معادلات MathType الموجودة في WPS أو على Linux

عند فتح المستند على WPS أو Linux، لا يحدث شيء عند النقر المزدوج على معادلة MathType، ولا يمكن تغيير رمز واحد. بعد تثبيت mathtype-rs، انقر على زر "Edit Equation" في شريط الأدوات فيفتح محرر سطح المكتب المعادلة المحددة، وبعد التعديل اضغط Ctrl+S للكتابة مرة أخرى في الموضع الأصلي. يمكن أيضاً في Word و WPS على Windows و في LibreOffice على الأنظمة الثلاثة النقر المزدوج على المعادلة للدخول إلى المحرر مباشرة، بشرط تثبيت Word بالوضع الكامل. لا توفر نسخة Linux من WPS آلية لتنشيط الكائنات، فالمدخل الوحيد هو زر شريط الأدوات.

ما يُكتب مرة أخرى هو صيغة MathType الأصلية، ويُكتب الكائن من النوع `Equation.DSMT4`، مع الاحتفاظ بصورة المعاينة والحجم والموضع الرأسي كما هي. يُكتب الترقيم كحقل MathType، وتُكتب المراجع كحقول REF تشير إلى الإشارة المرجعية للترقيم. ومستخدم MathType الذي يستلم المستند يستطيع تعديل المعادلات بالنقر المزدوج كالمعتاد.

### تحويل أطروحة LaTeX إلى مستند Word قابل للتحرير

بعد كتابة الأطروحة بـ LaTeX يلزم تسليم نسخة Word، فلا حاجة إلى تحويلها إلى PDF أولاً ثم البحث عن أداة لتحويله. يحوّل mathtype-rs الشيفرة المصدرية لـ LaTeX إلى docx مباشرة، فتكون المعادلات كائنات MathType قابلة للتحرير، ويُحتفظ بالترقيم والمراجع المتقاطعة معاً.

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

يُنسَّق المستند وفق الإعداد المسبق `school-thesis` أو ملف INI يسجل الفروق فقط، ويُوسَّع `\input` بشكل تكراري، ومفاتيح الإعدادات المسبقة والعناصر القابلة للتهيئة موضحة في [docs/cli.md](docs/cli.md).

### قدرات سطر الأوامر الأخرى

| القدرة | الأمر أو المدخل |
| --- | --- |
| التحويل المتبادل لمعادلة واحدة | `mathtype-rs '\frac{a}{b}' --to omml`، والهدف يمكن أن يكون `latex` أو `mathml` أو `omml` أو `mtef` أو `svg` أو `png` أو `emf` أو `eps` |
| التحويل الدفعي لمستند كامل | `mathtype-rs batch-convert doc.docx --to latex --mode export --out out/` |
| ترقيم المعادلات والمراجع المتقاطعة | `mathtype-rs number doc.docx --style chapter --side right` و `mathtype-rs crossref doc.docx --to 2` |
| فاصل الفصل | `mathtype-rs modify-break doc.docx --at 2 --chapter 5` |
| إعادة ضبط تفضيلات المعادلات | `mathtype-rs format-equations doc.docx --preset compact` |
| تصدير صفحات ويب | `mathtype-rs export-html doc.docx web/ --script=katex --math=mathml` |
| التبادل عبر الحافظة | `mathtype-rs clip-copy` و `mathtype-rs clip-paste` |
| خدمة التحويل المحلية | `mathtype-rs --serve`، بمنفذ مؤقت مع ملف اكتشاف ورمز مميز، وتستدعيها إضافة WPS وامتداد LibreOffice، أما إضافة Word فلا تمر عبرها في أوامر المعادلات، وتتحقق منها فقط في "Check Conversion Service" |

جميع معاملات الأوامر وقيمها الافتراضية وإعدادات الخطوط ومفاتيح الإعدادات المسبقة للتحويل من LaTeX إلى docx موضحة في [docs/cli.md](docs/cli.md).

## المحرر والإضافات

<table>
  <tr>
    <td><img src="docs/images/editor.png" alt="محرر سطح المكتب" width="430"><br>محرر سطح المكتب</td>
    <td><img src="docs/images/wps-addin.png" alt="إضافة WPS" width="430"><br>إضافة WPS، تبويب الشريط "MathType-rs"</td>
  </tr>
  <tr>
    <td><img src="docs/images/libreoffice-addin.png" alt="امتداد LibreOffice" width="430"><br>امتداد LibreOffice، قائمة "MathType-rs" بجوار قائمة "أدوات"</td>
    <td><img src="docs/images/word-addin.png" alt="إضافة Word" width="430"><br>إضافة Word، تبويب الشريط "MathType-rs"</td>
  </tr>
</table>

واجهات Microsoft Word و WPS Office و LibreOffice والعلامات التجارية الظاهرة في لقطات الشاشة مملوكة لأصحاب حقوقها كل على حدة، وتُستخدم هنا فقط لتوضيح موضع الإضافة داخل التطبيق المضيف.

## التثبيت

نزّل ملفات الإصدار الخاصة بمنصتك من [GitHub Release](https://github.com/ouyangjiahong26/mathtype-rs/releases). خطوات التثبيت لكل منصة وإلغاء التثبيت والأسئلة الشائعة موضحة في [قسم التثبيت بصفحة المشروع](https://ouyangjiahong26.github.io/mathtype-rs/#install) وفي قسم "التثبيت" من ملاحظات Release لكل إصدار، وملفات ملاحظات Release المصدرية في [docs/releases](docs/releases). فيما يلي المداخل فقط.

| المنصة | الملف | المحتوى |
| --- | --- | --- |
| Windows x64 و ARM64 | `mathtype-rs-<الإصدار>-windows-<المعمارية>-setup.exe`، أو ملف `.zip` بالاسم نفسه، وبعد فك الضغط شغّل `install.ps1` | المحرر، وإضافة Word، وخادم كائنات OLE، وإضافة WPS، وامتداد LibreOffice |
| Linux amd64 و arm64 | `mathtype-rs_<الإصدار>_<المعمارية>.deb`، أو `mathtype-rs-<الإصدار>-linux-<المعمارية>.tar.gz`، وبعد فك الضغط شغّل `apps/wps-addin/install-linux.sh` | المحرر، وملفات إضافة WPS، وامتداد LibreOffice، ووحدة المستخدم لجسر التحويل |
| macOS Apple Silicon | `mathtype-rs-<الإصدار>-macos-arm64.tar.gz`، والخطوات في `README.txt` داخل الحزمة | المحرر، وسطر الأوامر، وامتداد LibreOffice |

`<المعمارية>` تأخذ القيمة `x64` أو `arm64` على Windows، و `amd64` أو `arm64` على Linux.

يُنصح على Windows بالتثبيت بسطر واحد داخل PowerShell، حيث ينزّل السكربت أحدث حزمة إصدار ويتحقق منها وفق `SHA256SUMS` ثم يثبّتها، والوضع الافتراضي هو الوضع المختصر:

```powershell
irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt | iex
```

يثبّت الوضع المختصر للمستخدم الحالي ولا يسجّل خادم كائنات OLE، فلا يمكن في Word إدراج المعادلات ولا تعديلها بالنقر المزدوج. يتطلب الوضع الكامل صلاحيات المسؤول، ويُمرَّر المعامل عبر كتلة سكربت:

```powershell
& ([scriptblock]::Create((irm https://ouyangjiahong26.github.io/mathtype-rs/install-mathtype-rs.ps1.txt))) -Scope Machine
```

الشيفرة المصدرية للسكربت في [installer/windows/install-mathtype-rs.ps1](installer/windows/install-mathtype-rs.ps1). حزمة التثبيت غير موقّعة رقمياً، فيعترض SmartScreen التشغيل مرة واحدة عند التنزيل والتشغيل يدوياً، وخطوات المعالجة في صفحة المشروع. ملفات التثبيت بسطر واحد ينزّلها السكربت مباشرة ولا تمر عبر المتصفح. قناة winget موضحة في [docs/winget.md](docs/winget.md).

على Linux استخدم حزمة deb:

```bash
sudo apt install ./mathtype-rs_<الإصدار>_<المعمارية>.deb
mathtype-rs-install-addons   # تسجيل إضافة WPS وامتداد LibreOffice للمستخدم الحالي
```

تثبيت الإضافات من نسخة الشيفرة المصدرية، والفروق بين المنصات لكل تطبيق مضيف، والأسئلة الشائعة موضحة في [docs/wps-addin-install.md](docs/wps-addin-install.md) و [docs/wps-addin-linux-install.md](docs/wps-addin-linux-install.md) و [docs/word-addin-install.md](docs/word-addin-install.md).

### حدود المنصات

| البند | الوضع الحالي |
| --- | --- |
| النقر المزدوج للدخول إلى المحرر | متاح في Word و WPS على Windows و في LibreOffice على الأنظمة الثلاثة، بشرط تثبيت Word بالوضع الكامل. لا توفر نسخة Linux من WPS آلية COM ولا تسجيل الأصناف، و `ole-server` يعمل على Windows فقط، فلا يفتح النقر المزدوج المحرر، والمدخل هو زر "Edit Equation" في شريط الأدوات، ونتائج الاختبار الفعلي في [docs/wps-activation-report.md](docs/wps-activation-report.md) |
| إدراج المعادلات | لا يغلق المستند ولا يشترط الحفظ أولاً. تطلب الإضافة من جسر التحويل إنشاء docx من فقرة واحدة، ثم يدرجه التطبيق المضيف عند مؤشر الكتابة، ولا يتأثر المحتوى غير المحفوظ |
| إعادة ضبط الترقيم، وفواصل الفصول، والمراجع المتقاطعة | تُعدَّل في الملف الموجود على القرص، فيُغلق المستند ويُعاد فتحه لبرهة عند الكتابة مرة أخرى، ويشترط أن يكون المستند محفوظاً |
| المحرر الرسومي | يحتاج إلى بيئة سطح مكتب و OpenGL، ويعمل على Linux عبر Wayland أو X11 |
| Windows ARM64 | تتطلب حزمة التثبيت Windows 11 ARM64 مع دعم محاكاة x64. المحرر وجسر التحويل أصليان على ARM64، أما إضافة Word وخادم كائنات OLE فيبقيان على x64 ويُحمَّلان من Office و WPS المبنيين على ARM64EC. يستخدم المحرر OpenGL 3.3 أو أحدث، وإذا لم توفر برامج تشغيل الجهاز ذلك فثبّت حزمة التوافق OpenGL/OpenCL/Vulkan من Microsoft. مبررات الاختيار في [ADR 0019](docs/adr/0019-arm64-release-artifacts.md) |
| macOS | لا يدعم Word for Mac إضافات COM، فإضافة Word وخادم كائنات OLE خارج نطاق macOS. مدخل إضافات JS في WPS for Mac غير مُتحقَّق منه، ولا تتضمن الحزمة إضافة WPS. ملفات الإصدار غير موقّعة ولا مصدَّقة، فاتبع تعليمات Gatekeeper عند أول تشغيل، والتفاصيل في `README.txt` داخل الحزمة |

## البناء من الشيفرة المصدرية

يتطلب Rust 1.85 أو أحدث مع edition 2024. لبناء المحرر وسطر الأوامر:

```bash
cargo build --release -p mathtype-rs
target/release/mathtype-rs --version
```

يمكن أيضاً التثبيت في PATH باستخدام `cargo install --git https://github.com/ouyangjiahong26/mathtype-rs mathtype-rs`.

تُبنى الإضافات الثلاث كل على حدة: إضافة Word وخادم الكائنات يجب تجميعهما على Windows، وإضافة WPS هي سكربتات وملفات الشريط في `apps/wps-addin`، وامتداد LibreOffice يُحزَّم باستخدام `python3 apps/libreoffice-addin/build_oxt.py`. أما حزمة التثبيت وحزمة deb فيبنيهما ثلاثة سكربتات تغليف تحت `ci/release/`.

لا يتضمن البناء الافتراضي وجوه Euclid الأبجدية من MathType، فتعود المعاينة إلى Latin Modern Math. إذا أردت معاينة مطابقة لـ MathType فشغّل `tools/fetch-fonts.sh` (على Windows استخدم `tools\fetch-fonts.ps1`) لجلب الخطوط من تثبيت MathType على الجهاز، ثم ابنِ بميزة `euclid-fonts`، وتحقق من مصدر الوجوه الأبجدية الخمسة بـ `--font-report`. يُحدَّد مجلد الخطوط بـ `MATHTYPE_RS_FONT_DIR`، والاستخدام موضح في أول السكربت. لا تُوزَّع الخطوط مع المستودع، والحدود في [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).

```bash
tools/fetch-fonts.sh
cargo build --release -p mathtype-rs --features euclid-fonts
target/release/mathtype-rs --font-report
```

## التوثيق

صفحة المشروع والدليل التعليمي والمستندات التالية متاحة حالياً بالصينية فقط.

| المستند | المحتوى |
| --- | --- |
| [صفحة المشروع](https://ouyangjiahong26.github.io/mathtype-rs/) | مدخل المنتج، والكتابة الراجعة في أربع خطوات، والقدرات والأدلة، والتثبيت والمنصات |
| [الدليل التعليمي من LaTeX إلى docx](https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/) | دليل من أربع مراحل في مسار فرعي داخل الموقع |
| [docs/cli.md](docs/cli.md) | جميع معاملات سطر الأوامر مع الأمثلة |
| [docs/architecture.md](docs/architecture.md) | قيود التصميم، وخريطة crates، والتبادل بين الصيغ، والتكامل مع التطبيقات المضيفة، وتخزين الكائنات |
| مستندات تثبيت الإضافات | التثبيت اليدوي والتحقق وإلغاء التثبيت والأسئلة الشائعة لـ [WPS (Windows)](docs/wps-addin-install.md) و [WPS (Linux)](docs/wps-addin-linux-install.md) و [Word](docs/word-addin-install.md) |
| [docs/testing.md](docs/testing.md) | أوامر التحقق، والتبعيات الخارجية، و CI |
| [docs/releases](docs/releases) | الملفات المصدرية لملاحظات Release لكل إصدار |
| [docs/adr](docs/adr) | سجلات قرارات البنية |
| [docs/templates](docs/templates) | قوالب المستندات وسجلات ADR والتعليقات ورسائل الإيداع |
| [GLOSSARY.md](GLOSSARY.md) | مصطلحات المجال، وهو المرجع عند ذكر أي مفهوم من المجال |
| [AGENTS.md](AGENTS.md) | اتفاقيات التعاون والكتابة |

## دليل المساهمة

اتفاقيات التعاون والكتابة في [AGENTS.md](AGENTS.md)، وقواعد issue و PR والفروع في [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md)، وأوامر التحقق و CI في [docs/testing.md](docs/testing.md).

## الشكر

الخطوط:

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math): خط الرياضيات الذي توزعه `mt-render` مع الحزمة، ونص الترخيص في [third-party-licenses](third-party-licenses/README.md).
- خطوط Euclid Math One و Euclid Math Two و Euclid Fraktur من MathType مع متغيراتها الغامقة: لا توضع في مستودع الشيفرة المصدرية ولا في حزم مصادر crates، ولا تُوزَّع منفصلة. يضمّن بناء الإصدار الوجوه الأبجدية الخمسة، وتُخزَّن الخطوط في مستودع خاص، والمصدر والنطاق في `assets/fonts/mathtype/NOTICE`، والحدود في [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk): مجموعة جزئية من الأحرف الصينية لاختبارات `mt-render` في `crates/mt-render/tests/data/cjk-subset.otf`، بترخيص SIL Open Font License 1.1، والمصدر ونص الترخيص في `NOTICE` في المجلد نفسه.

التبعيات:

- [quick-xml](https://github.com/tafia/quick-xml): تستخدمه `mt-mathml` و `mt-omml` لتحليل XML غير موثوق.
- [cfb](https://github.com/mdsteele/rust-cfb): يستخدمه `mt-mtef` لقراءة حاويات الملفات المركبة OLE وكتابتها.
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser): يقرأ حدود أشكال الحروف ومقاييسها من ملفات الخطوط.
- [png](https://github.com/image-rs/image-png): يستخدمه `mt-render` لترميز PNG.
- [eframe و egui](https://github.com/emilk/egui): نافذة محرر سطح المكتب وواجهته ذات النمط الفوري.
- [windows-rs](https://github.com/microsoft/windows-rs): التشغيل البيني مع COM و OLE في `ole-server` و `word-addin`.

## الترخيص

الشيفرة مرخصة بـ MIT OR Apache-2.0، والنص الكامل في [LICENSE-MIT](LICENSE-MIT) و [LICENSE-APACHE](LICENSE-APACHE). العنوانان الأصليان <https://opensource.org/license/mit> و <https://www.apache.org/licenses/LICENSE-2.0.txt>.

يوزَّع Latin Modern Math مع `mt-render` بترخيص GUST Font License 1.0 و LPPL 1.3c. النصان الأصليان محفوظان في [third-party-licenses/GUST-FONT-LICENSE.txt](third-party-licenses/GUST-FONT-LICENSE.txt) و [third-party-licenses/LPPL-1.3c.txt](third-party-licenses/LPPL-1.3c.txt). العنوانان الأصليان <https://www.gust.org.pl/fonts/licenses/GUST-FONT-LICENSE.txt> و <https://mirrors.ctan.org/macros/latex/base/lppl.txt>.

تُستخدم خطوط Euclid من MathType وفق اتفاقية MathType for Office Tools EULA. يُحفظ PDF النص الأصلي للاتفاقية في [third-party-licenses/MathType-EULA-2026.pdf](third-party-licenses/MathType-EULA-2026.pdf)، و[النسخة النصية في المجلد نفسه](third-party-licenses/MathType-EULA-2026.txt) نسخة للبحث مستخرجة من ذلك PDF. العنوان الأصلي <https://docs.wiris.com/en_US/mathtype-office-tools/mathtype-for-office-tools-end-user-license-agreement>. لا توضع الخطوط في مستودع الشيفرة المصدرية ولا في حزم مصادر crates، ولا تُوزَّع منفصلة، ولا يجوز تعديلها. يضمّن بناء الإصدار الوجوه الأبجدية الخمسة في الملفات الثنائية وفق EULA 2.4.2، وتُخزَّن الخطوط في مستودع خاص، والحدود في [ADR 0018](docs/adr/0018-euclid-fonts-private-repo-and-embedding.md).
