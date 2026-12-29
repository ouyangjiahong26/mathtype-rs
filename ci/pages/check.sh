#!/usr/bin/env bash
# Check the assembled GitHub Pages site in public/.
# Uses python3 standard library and shell only.
set -euo pipefail

export LC_ALL=C

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
PUBLIC="${ROOT}/public"

if [[ ! -d "${PUBLIC}" ]]; then
  printf 'check.sh: public/ does not exist. Run bash ci/pages/build.sh first.\n' >&2
  exit 1
fi

python3 - "${PUBLIC}" <<'PY'
import json
import os
import re
import sys
import xml.etree.ElementTree as ET
from html.parser import HTMLParser
from pathlib import Path

public = Path(sys.argv[1]).resolve()
errors = []


def fail(message):
    errors.append(message)


def rel(path):
    return path.relative_to(public).as_posix()


# Required outputs.
required = [
    "index.html",
    "404.html",
    "sitemap.xml",
    "tutorial/latex-to-docx/index.html",
    "en/index.html",
    "en/tutorial/latex-to-docx/index.html",
    "assets/site.css",
    "assets/site.js",
    "install-mathtype-rs.ps1.txt",
    "assets/brand/tokens.css",
    "assets/brand/icon.svg",
    "assets/brand/lockup-light.svg",
    "assets/brand/lockup-dark.svg",
    "assets/brand/social-preview.png",
    "assets/brand/NOTICE",
    "assets/images/editor-start-900.png",
    "assets/images/editor-start-900.webp",
    "assets/images/editor-start-900.avif",
    "assets/images/editor-start-1800.png",
    "assets/images/editor-start-1800.webp",
    "assets/images/editor-start-1800.avif",
    "assets/images/editor-final-900.png",
    "assets/images/editor-final-900.webp",
    "assets/images/editor-final-900.avif",
    "assets/images/editor-final-1800.png",
    "assets/images/editor-final-1800.webp",
    "assets/images/editor-final-1800.avif",
    "assets/images/editor-hero-900.png",
    "assets/images/editor-hero-900.webp",
    "assets/images/editor-hero-900.avif",
    "assets/images/editor-hero-1800.png",
    "assets/images/editor-hero-1800.webp",
    "assets/images/editor-hero-1800.avif",
    "assets/images/wps-addin.png",
    "assets/images/wps-addin.webp",
    "assets/images/wps-addin.avif",
    "assets/images/wps-addin-640.png",
    "assets/images/wps-addin-640.webp",
    "assets/images/wps-addin-640.avif",
    "assets/images/wps-ribbon.png",
    "assets/images/libreoffice-addin.png",
    "assets/images/libreoffice-addin.webp",
    "assets/images/libreoffice-addin.avif",
    "assets/images/libreoffice-addin-600.png",
    "assets/images/libreoffice-addin-600.webp",
    "assets/images/libreoffice-addin-600.avif",
    "assets/images/word-addin.png",
    "assets/images/word-addin.webp",
    "assets/images/word-addin.avif",
    "assets/images/word-addin-640.png",
    "assets/images/word-addin-640.webp",
    "assets/images/word-addin-640.avif",
    "assets/images/paper-page-900.png",
    "assets/images/paper-page-900.webp",
    "assets/images/paper-page-900.avif",
    "assets/images/paper-page-1800.png",
    "assets/images/paper-page-1800.webp",
    "assets/images/paper-page-1800.avif",
    "assets/images/eq31-before.svg",
    "assets/images/eq31-after.svg",
    "assets/images/eq31-before-dark.svg",
    "assets/images/eq31-after-dark.svg",
    "assets/images/eq-3.1-euler.png",
    "assets/images/eq-3.1-euler-dark.png",
    "assets/images/eq-3.1-omml.png",
    "assets/images/eq-3.1-omml-dark.png",
]
for item in required:
    if not (public / item).is_file():
        fail(f"missing required output: {item}")

# Invoke-RestMethod decodes the published installer as UTF-8, while Windows PowerShell 5.1
# reads a BOM-less file as the ANSI code page. Only plain ASCII reaches both paths unchanged.
installer = public / "install-mathtype-rs.ps1.txt"
if installer.is_file():
    installer_bytes = installer.read_bytes()
    if installer_bytes.startswith(b"\xef\xbb\xbf") or not installer_bytes.isascii():
        fail("install-mathtype-rs.ps1.txt must be plain ASCII without a BOM")

# Only allow the file types and files the site needs.
allowed_suffixes = {
    ".html", ".css", ".js", ".svg", ".avif", ".webp", ".png",
    ".jpg", ".ico", ".txt", ".xml", ".json",
}
forbidden_names = {
    "brag.jpg",
    "word-docx.png",
    "thesis-school.docx",
    "thesis-euler.docx",
    "thesis-euler-pandoc.docx",
    "thesis-page.html",
    "ribbon-edit-group.svg",
    "main.tex",
    "InterVariable.ttf",
    "Inter-LICENSE.txt",
    "eumat1.ttf",
    "eumat1b.ttf",
    "eumat2.ttf",
    "eufrak.ttf",
    "eufrakb.ttf",
    "edit-01-window.png",
    "edit-05-window.png",
}
for path in sorted(public.rglob("*")):
    if path.is_dir():
        continue
    name = path.name
    if name == "NOTICE":
        pass
    elif path.suffix.lower() not in allowed_suffixes:
        fail(f"file type not allowed in public/: {rel(path)}")
    if name in forbidden_names:
        fail(f"forbidden file in public/: {rel(path)}")
    if "promo" in path.relative_to(public).parts:
        fail(f"promo files must not be published: {rel(path)}")
    if path.relative_to(public).parts[0] == "docs":
        fail(f"docs files must not be published: {rel(path)}")

# Image files must be non-empty and carry the signature of their format. An empty or corrupt
# file that only exists would otherwise pass the link check and break in the browser.
image_magic = {
    ".png": lambda data: data.startswith(b"\x89PNG\r\n\x1a\n"),
    ".webp": lambda data: data[:4] == b"RIFF" and data[8:12] == b"WEBP",
    ".avif": lambda data: data[4:8] == b"ftyp" and data[8:12] in (b"avif", b"avis", b"mif1"),
    ".jpg": lambda data: data.startswith(b"\xff\xd8\xff"),
    ".jpeg": lambda data: data.startswith(b"\xff\xd8\xff"),
    ".ico": lambda data: data.startswith(b"\x00\x00\x01\x00"),
    ".svg": lambda data: b"<svg" in data[:512],
}
for path in sorted(public.rglob("*")):
    suffix = path.suffix.lower()
    if path.is_file() and suffix in image_magic:
        data = path.read_bytes()
        if len(data) < 64:
            fail(f"image is empty or too small: {rel(path)} ({len(data)} bytes)")
        elif not image_magic[suffix](data):
            fail(f"image does not match its format: {rel(path)}")

# Read every text file once for phrase, colour and CDN scans.
text_suffixes = {".html", ".css", ".js", ".svg", ".txt", ".xml", ".json"}
texts = {}
for path in sorted(public.rglob("*")):
    if path.is_file() and (path.suffix.lower() in text_suffixes or path.name == "NOTICE"):
        texts[rel(path)] = path.read_text(encoding="utf-8", errors="replace")
all_text = "\n".join(texts.values())

forbidden_phrases = [
    "发布二进制尚未提供",
    "Euclid 字母面不随发布包分发",
    "强大",
    "一键搞定",
    "公式在哪",
    "开源免费",
    "照样能接着改",
    "照样能改",
]
for phrase in forbidden_phrases:
    if phrase in all_text:
        fail(f"forbidden phrase found in public/: {phrase}")

for colour in ("7c3aed", "a78bfa"):
    if colour in all_text.lower():
        fail(f"old purple colour found in public/: {colour}")

if "@font-face" in all_text.lower():
    fail("public/ must not contain @font-face")

cdn_hosts = [
    "fonts.googleapis.com",
    "fonts.gstatic.com",
    "cdn.jsdelivr.net",
    "unpkg.com",
    "cdnjs.cloudflare.com",
    "use.typekit.net",
    "fast.fonts.net",
]
for host in cdn_hosts:
    if host in all_text.lower():
        fail(f"CDN or web-font host found in public/: {host}")

# Site pages and styles must not use gradients or shadows for hierarchy or decoration.
for name, text in texts.items():
    if not name.endswith((".html", ".css", ".js")):
        continue
    for needle in ("linear-gradient", "radial-gradient", "box-shadow", "text-shadow"):
        if needle in text.lower():
            fail(f"gradient or shadow found in {name}: {needle}")

# Download links and prose must not pin a release version; the buttons go to releases/latest.
for pattern in (r"releases/tag/", r"releases/download/", r"\bv\d+\.\d+\.\d+\b"):
    if re.search(pattern, all_text):
        fail(f"hardcoded release reference found in public/: {pattern}")

# Raw root-absolute references are not allowed in site pages or CSS.
root_patterns = [
    r'(?:href|src|srcset|poster|action)\s*=\s*["\']\s*/',
    r'url\(\s*["\']?\s*/',
]
for name, text in texts.items():
    if not name.endswith((".html", ".css")):
        continue
    for pattern in root_patterns:
        if re.search(pattern, text, flags=re.IGNORECASE):
            fail(f"root-absolute reference in {name}: {pattern}")


def parse_srcset(value):
    urls = []
    for part in value.split(","):
        part = part.strip()
        if not part:
            continue
        urls.append(part.split()[0])
    return urls


class Document(HTMLParser):
    def __init__(self, name):
        super().__init__(convert_charrefs=True)
        self.name = name
        self.refs = []
        self.anchors = []
        self.images = []
        self.ids = set()
        self.metas = {}
        self.links = []
        self.h1 = 0
        self.lang = None
        self.landmarks = set()
        self.skip = False
        self.title_parts = []
        self.in_title = False
        self.styles = []
        self.in_style = False
        self.jsonld = []
        self.in_jsonld = False
        self.style_attrs = []
        self.raw = ""

    def handle_starttag(self, tag, attrs):
        self._start(tag, attrs)

    def handle_startendtag(self, tag, attrs):
        self._start(tag, attrs)

    def _start(self, tag, attrs):
        data = dict(attrs)
        if "id" in data:
            self.ids.add(data["id"])
        if tag == "a" and "name" in data:
            self.ids.add(data["name"])
        if tag == "html":
            self.lang = data.get("lang")
        if tag in ("header", "nav", "main", "footer"):
            self.landmarks.add(tag)
        if tag == "h1":
            self.h1 += 1
        if tag == "title":
            self.in_title = True
        if tag == "style":
            self.in_style = True
        if tag == "script":
            self.in_jsonld = data.get("type", "").lower() == "application/ld+json"
        if tag == "img":
            self.images.append(data)
        if tag == "meta":
            key = data.get("name") or data.get("property")
            if key:
                self.metas[key.lower()] = data.get("content", "")
        if tag == "link":
            self.links.append(data)
        if tag == "a":
            self.anchors.append(data)
            classes = (data.get("class") or "").split()
            if "skip-link" in classes and (data.get("href") or "").startswith("#"):
                self.skip = True
        for attr in ("href", "src", "poster", "action"):
            if attr in data and data[attr] is not None:
                self.refs.append((tag, attr, data[attr], data.get("rel", "")))
        if "srcset" in data and data["srcset"]:
            for url in parse_srcset(data["srcset"]):
                self.refs.append((tag, "srcset", url, data.get("rel", "")))
        if "style" in data and data["style"]:
            self.style_attrs.append(data["style"])

    def handle_endtag(self, tag):
        if tag == "title":
            self.in_title = False
        if tag == "style":
            self.in_style = False
        if tag == "script":
            self.in_jsonld = False

    def handle_data(self, data):
        if self.in_title:
            self.title_parts.append(data)
        if self.in_style:
            self.styles.append(data)
        if self.in_jsonld:
            self.jsonld.append(data)

    @property
    def title(self):
        return " ".join("".join(self.title_parts).split())


documents = {}
for path in sorted(public.rglob("*.html")):
    name = rel(path)
    raw = path.read_text(encoding="utf-8")
    doc = Document(name)
    doc.raw = raw
    doc.feed(raw)
    doc.close()
    documents[name] = doc

ids_by_file = {name: doc.ids for name, doc in documents.items()}

SITE = "https://ouyangjiahong26.github.io/mathtype-rs"

LANG_BY_PAGE = {
    "index.html": "zh-CN",
    "en/index.html": "en",
    "404.html": "zh-CN",
    "tutorial/latex-to-docx/index.html": "zh-CN",
    "en/tutorial/latex-to-docx/index.html": "en",
}
OG_LOCALE = {"zh-CN": "zh_CN", "en": "en_US"}
CANONICAL = {
    "index.html": f"{SITE}/",
    "en/index.html": f"{SITE}/en/",
    "tutorial/latex-to-docx/index.html": f"{SITE}/tutorial/latex-to-docx/",
    "en/tutorial/latex-to-docx/index.html": f"{SITE}/en/tutorial/latex-to-docx/",
    "404.html": f"{SITE}/404.html",
}
PAIRS = [
    ("index.html", "en/index.html", f"{SITE}/", f"{SITE}/en/"),
    (
        "tutorial/latex-to-docx/index.html",
        "en/tutorial/latex-to-docx/index.html",
        f"{SITE}/tutorial/latex-to-docx/",
        f"{SITE}/en/tutorial/latex-to-docx/",
    ),
]
HOME_SECTIONS = ["roundtrip", "hosts", "compare", "evidence", "latex-to-docx", "install", "install-windows", "more"]
TUTORIAL_SECTIONS = ["command", "stages", "not-ours", "artifact", "open", "fonts", "limits", "verify"]
REQUIRED_IDS = {
    "index.html": HOME_SECTIONS,
    "en/index.html": HOME_SECTIONS,
    "tutorial/latex-to-docx/index.html": TUTORIAL_SECTIONS,
    "en/tutorial/latex-to-docx/index.html": TUTORIAL_SECTIONS,
}


def resolve_reference(source, value):
    value = value.strip()
    if not value:
        return None
    lower = value.lower()
    if lower.startswith(("mailto:", "tel:", "data:", "javascript:", "blob:")):
        return None
    if lower.startswith(("http://", "https://")):
        return ("external", value)
    if value.startswith("//"):
        return ("external", value)
    if value.startswith("/"):
        return ("root", value)
    path_part, _, fragment = value.partition("#")
    path_part = path_part.split("?", 1)[0]
    source_path = public / source
    if not path_part:
        return ("same", source, fragment)
    target = Path(os.path.normpath(str(source_path.parent / path_part)))
    try:
        target.relative_to(public)
    except ValueError:
        return ("outside", value)
    if path_part.endswith("/") or target.is_dir():
        target = target / "index.html"
    return ("local", target, fragment)


for name, doc in documents.items():
    expected_lang = LANG_BY_PAGE.get(name)
    if expected_lang is None:
        fail(f"{name}: unexpected HTML page")
    elif doc.lang != expected_lang:
        fail(f"{name}: html lang must be {expected_lang}")
    if expected_lang and doc.metas.get("og:locale") != OG_LOCALE[expected_lang]:
        fail(f"{name}: og:locale must be {OG_LOCALE[expected_lang]}")
    if not doc.title:
        fail(f"{name}: missing title")
    if doc.h1 != 1:
        fail(f"{name}: expected exactly one h1, found {doc.h1}")
    for landmark in ("header", "nav", "main", "footer"):
        if landmark not in doc.landmarks:
            fail(f"{name}: missing {landmark} landmark")
    if not doc.skip:
        fail(f"{name}: missing skip link to body content")
    for required_id in REQUIRED_IDS.get(name, []):
        if required_id not in doc.ids:
            fail(f"{name}: missing section id {required_id}")
    for zh_name, en_name, zh_url, en_url in PAIRS:
        if name not in (zh_name, en_name):
            continue
        alternates = {}
        for link in doc.links:
            rel_value = (link.get("rel") or "").lower().split()
            if "alternate" in rel_value and link.get("hreflang"):
                alternates[link["hreflang"]] = link.get("href", "")
        expected_alternates = {"zh-CN": zh_url, "en": en_url, "x-default": zh_url}
        if alternates != expected_alternates:
            fail(f"{name}: hreflang alternates must be {expected_alternates}, found {alternates}")
    for image in doc.images:
        if "alt" not in image:
            fail(f"{name}: img without alt: {image.get('src', '')}")
        if "width" not in image or "height" not in image:
            fail(f"{name}: img without width/height: {image.get('src', '')}")
    for tag, attr, value, link_rel in doc.refs:
        resolved = resolve_reference(name, value)
        if resolved is None:
            continue
        kind = resolved[0]
        if kind == "root":
            fail(f"{name}: root-absolute {attr}: {value}")
            continue
        if kind == "outside":
            fail(f"{name}: reference escapes public/: {value}")
            continue
        if kind == "external":
            if tag == "a":
                continue
            if tag == "link" and link_rel.lower() in ("canonical", "alternate"):
                continue
            fail(f"{name}: external {attr} must not load a third-party resource: {value}")
            continue
        if kind in ("local", "same"):
            if kind == "local":
                target = resolved[1]
                if not target.exists():
                    fail(f"{name}: missing target for {attr}: {value}")
                    continue
                target_name = rel(target)
                fragment = resolved[2]
            else:
                target_name = resolved[1]
                fragment = resolved[2]
            if fragment and target_name.endswith(".html"):
                if fragment not in ids_by_file.get(target_name, set()):
                    fail(f"{name}: missing anchor #{fragment} in {target_name}")

    # Inline style url() targets.
    for style in doc.styles + doc.style_attrs:
        for match in re.finditer(r"url\(\s*['\"]?([^'\")]+)", style, flags=re.IGNORECASE):
            value = match.group(1).strip()
            if value.lower().startswith(("data:", "http://", "https://")):
                continue
            if value.startswith("/"):
                fail(f"{name}: root-absolute url() in inline style: {value}")
                continue
            target = Path(os.path.normpath(str((public / name).parent / value.split("#")[0])))
            try:
                target.relative_to(public)
            except ValueError:
                fail(f"{name}: inline style url() escapes public/: {value}")
                continue
            if not target.exists():
                fail(f"{name}: inline style url() missing target: {value}")

# CSS url() and feature checks.
css_path = public / "assets/site.css"
css = css_path.read_text(encoding="utf-8")
for match in re.finditer(r"url\(\s*['\"]?([^'\")]+)", css, flags=re.IGNORECASE):
    value = match.group(1).strip()
    if value.lower().startswith(("data:", "http://", "https://")):
        fail(f"assets/site.css: external url() in CSS: {value}")
    elif value.startswith("/"):
        fail(f"assets/site.css: root-absolute url() in CSS: {value}")
    else:
        target = Path(os.path.normpath(str(css_path.parent / value.split("#")[0])))
        if not target.exists():
            fail(f"assets/site.css: missing url() target: {value}")

for needle in [
    "prefers-color-scheme",
    "prefers-reduced-motion",
    "prefers-contrast",
    "forced-colors",
    ":focus-visible",
    "scroll-margin-top",
    "@media print",
    "@view-transition",
    "animation-timeline",
    "container-type",
    "var(--font-ui)",
    "var(--font-read)",
    "var(--font-code)",
    "var(--font-math)",
    "--content: 72rem",
    "--prose: 54rem",
]:
    if needle not in css:
        fail(f"assets/site.css: missing required feature {needle}")

for forbidden in ("box-shadow", "linear-gradient", "radial-gradient"):
    if forbidden in css:
        fail(f"assets/site.css: forbidden style {forbidden}")

if re.search(r"@import", css, flags=re.IGNORECASE):
    fail("assets/site.css: @import is not allowed")

# No raw hex in the home pages, 404 page or site stylesheet.
for name in ("index.html", "en/index.html", "404.html", "assets/site.css", "assets/site.js"):
    text = texts.get(name, "")
    for match in re.finditer(r"#[0-9a-fA-F]{3,8}\b", text):
        fail(f"{name}: raw hex colour {match.group(0)}")

# Every page carries the same metadata floor.
for name, doc in documents.items():
    if not doc.metas.get("description"):
        fail(f"{name}: missing meta description")
    for key in (
        "og:title",
        "og:description",
        "og:image",
        "og:image:alt",
        "og:url",
        "og:type",
        "og:locale",
        "twitter:card",
        "theme-color",
    ):
        if not doc.metas.get(key):
            fail(f"{name}: missing meta {key}")
    canonical = ""
    for link in doc.links:
        if (link.get("rel") or "").lower() == "canonical":
            canonical = link.get("href", "")
    if not canonical:
        fail(f"{name}: missing canonical link")
    elif canonical != CANONICAL.get(name):
        fail(f"{name}: wrong canonical {canonical!r}")
    if doc.metas.get("og:url") != canonical:
        fail(f"{name}: og:url must match canonical")

# Language switch links and bilingual section parity.
def resolved_page(source, href):
    resolved = resolve_reference(source, href)
    if not resolved or resolved[0] != "local":
        return None
    target = resolved[1]
    if not target.exists():
        return None
    return rel(target)


def image_targets(name):
    targets = set()
    for tag, attr, value, _ in documents[name].refs:
        if tag not in ("img", "source") or attr not in ("src", "srcset"):
            continue
        target = resolved_page(name, value)
        targets.add(target if target is not None else value)
    return targets


for zh_name, en_name, _, _ in PAIRS:
    if ids_by_file.get(zh_name) != ids_by_file.get(en_name):
        missing = sorted(ids_by_file.get(zh_name, set()) - ids_by_file.get(en_name, set()))
        extra = sorted(ids_by_file.get(en_name, set()) - ids_by_file.get(zh_name, set()))
        fail(f"{en_name}: id set differs from {zh_name}: missing {missing}, extra {extra}")
    zh_images = image_targets(zh_name)
    en_images = image_targets(en_name)
    if zh_images != en_images:
        fail(
            f"{en_name}: image references differ from {zh_name}: "
            f"missing {sorted(zh_images - en_images)}, extra {sorted(en_images - zh_images)}"
        )
    for name in (zh_name, en_name):
        doc = documents[name]
        seen = {"zh-CN": [], "en": []}
        for attrs in doc.anchors:
            lang_code = attrs.get("hreflang")
            if lang_code in seen:
                seen[lang_code].append((resolved_page(name, attrs.get("href", "")), attrs.get("aria-current")))
        expected_targets = {"zh-CN": zh_name, "en": en_name}
        for lang_code, target_name in expected_targets.items():
            if not seen[lang_code]:
                fail(f"{name}: missing language switch link for {lang_code}")
                continue
            for target, current in seen[lang_code]:
                if target != target_name:
                    fail(f"{name}: language switch link {lang_code} must point to {target_name}, found {target}")
                if lang_code == doc.lang and current != "true":
                    fail(f"{name}: current language switch link must set aria-current=true")
                if lang_code != doc.lang and current == "true":
                    fail(f"{name}: non-current language switch link must not set aria-current")

# Home page metadata and content.
for home_name in ("index.html", "en/index.html"):
    home = documents[home_name]
    if home.metas.get("og:image") != f"{SITE}/assets/brand/social-preview.png":
        fail(f"{home_name}: og:image must be the absolute social preview URL")
    download_links = [
        value
        for tag, attr, value, _ in home.refs
        if tag == "a" and "releases/latest" in value
    ]
    if len(download_links) < 2:
        fail(f"{home_name}: expected Windows and Linux download links to releases/latest")
    if "releases/tag/" in home.raw or "releases/download/" in home.raw:
        fail(f"{home_name}: download links must not pin a tag or asset URL")
    for needle in [
        'srcset=',
        'sizes=',
        'loading=',
        'decoding=',
        'fetchpriority=',
        "<details",
        "<summary",
        "<dialog",
        "<math",
        'rel="stylesheet"',
    ]:
        if needle not in home.raw:
            fail(f"{home_name}: missing required markup {needle}")
    for script in home.jsonld:
        try:
            data = json.loads(script)
        except json.JSONDecodeError as error:
            fail(f"{home_name}: invalid JSON-LD: {error}")
            continue
        if data.get("@type") != "SoftwareApplication":
            fail(f"{home_name}: JSON-LD must use SoftwareApplication")
        if str(data.get("offers", {}).get("price")) != "0":
            fail(f"{home_name}: JSON-LD price must be 0")
        if "releases/latest" not in data.get("downloadUrl", ""):
            fail(f"{home_name}: JSON-LD downloadUrl must point to releases/latest")
        if data.get("inLanguage") != home.lang:
            fail(f"{home_name}: JSON-LD inLanguage must be {home.lang}")
        for field in (
            "name",
            "description",
            "applicationCategory",
            "operatingSystem",
            "codeRepository",
            "license",
        ):
            if not data.get(field):
                fail(f"{home_name}: JSON-LD is missing {field}")

if "--font-math" not in css:
    fail("assets/site.css: math examples must use --font-math")

site_js = (public / "assets/site.js").read_text(encoding="utf-8")
for needle in ("document.documentElement.lang", "已复制", "Copied"):
    if needle not in site_js:
        fail(f"assets/site.js: missing bilingual copy support {needle}")

# 404 page metadata.
not_found = documents["404.html"]
if "noindex" not in not_found.metas.get("robots", ""):
    fail("404.html: missing noindex robots meta")
if not not_found.metas.get("description"):
    fail("404.html: missing description")
if "404.html" not in not_found.metas.get("og:url", ""):
    fail("404.html: missing og:url")
home_links = [
    value
    for tag, attr, value, _ in not_found.refs
    if tag == "a" and value.endswith("/mathtype-rs/")
]
tutorial_links = [
    value
    for tag, attr, value, _ in not_found.refs
    if tag == "a" and value.endswith("/mathtype-rs/tutorial/latex-to-docx/")
]
readme_links = [
    value
    for tag, attr, value, _ in not_found.refs
    if tag == "a" and "README.md" in value
]
if not home_links:
    fail("404.html: missing link to the project home")
if not tutorial_links:
    fail("404.html: missing link to the tutorial subpath")
en_home_links = [
    value
    for tag, attr, value, _ in not_found.refs
    if tag == "a" and value.endswith("/mathtype-rs/en/")
]
en_tutorial_links = [
    value
    for tag, attr, value, _ in not_found.refs
    if tag == "a" and value.endswith("/mathtype-rs/en/tutorial/latex-to-docx/")
]
if not en_home_links:
    fail("404.html: missing link to the English home page")
if not en_tutorial_links:
    fail("404.html: missing link to the English tutorial")
if 'lang="en"' not in not_found.raw:
    fail("404.html: missing English text")
if not readme_links:
    fail("404.html: missing link to README")
if "location.pathname" not in not_found.raw:
    fail("404.html: missing script that derives the site root from location.pathname")

# Tutorial structure.
for tutorial_name in (
    "tutorial/latex-to-docx/index.html",
    "en/tutorial/latex-to-docx/index.html",
):
    tutorial = documents[tutorial_name]
    if "--csl /path/to/gb-t-7714-2015-numeric.csl" not in tutorial.raw:
        fail(f"{tutorial_name}: --csl example must use a reader-provided path")
    if "assets/site.js" not in tutorial.raw:
        fail(f"{tutorial_name}: missing site.js script for the language switch")

# Sitemap must contain exactly the four absolute URLs.
sitemap_path = public / "sitemap.xml"
try:
    tree = ET.parse(sitemap_path)
except ET.ParseError as error:
    fail(f"sitemap.xml: invalid XML: {error}")
else:
    namespace = "{http://www.sitemaps.org/schemas/sitemap/0.9}"
    locations = [node.text.strip() for node in tree.getroot().iter(namespace + "loc") if node.text]
    expected = [
        "https://ouyangjiahong26.github.io/mathtype-rs/",
        "https://ouyangjiahong26.github.io/mathtype-rs/en/",
        "https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/",
        "https://ouyangjiahong26.github.io/mathtype-rs/en/tutorial/latex-to-docx/",
    ]
    if locations != expected:
        fail(f"sitemap.xml: expected exactly {expected}, found {locations}")
if sitemap_path.read_text(encoding="utf-8").count("<loc>") != 4:
    fail("sitemap.xml: expected exactly four <loc> entries")

if errors:
    print("check.sh: site check failed", file=sys.stderr)
    for error in errors:
        print(f"  - {error}", file=sys.stderr)
    sys.exit(1)

print(f"check.sh: checked {len(documents)} HTML pages and {len(texts)} text assets, all checks passed")
PY
