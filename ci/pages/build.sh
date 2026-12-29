#!/usr/bin/env bash
# Assemble the GitHub Pages site into public/.
# Only committed inputs are copied. Pillow, rsvg-convert and other image tools
# are not needed here, derived images live under docs/site/assets/images/.
set -euo pipefail

export LC_ALL=C
export TZ=UTC
umask 022

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
PUBLIC="${ROOT}/public"

copy() {
  local src="$1"
  local dest="$2"
  if [[ ! -f "${src}" ]]; then
    printf 'build.sh: missing input %s\n' "${src}" >&2
    exit 1
  fi
  mkdir -p "$(dirname "${dest}")"
  install -m 0644 "${src}" "${dest}"
}

rm -rf "${PUBLIC}"
mkdir -p "${PUBLIC}"

# Site pages, styles and scripts.
copy "${ROOT}/docs/site/index.html" "${PUBLIC}/index.html"
copy "${ROOT}/docs/site/en/index.html" "${PUBLIC}/en/index.html"
copy "${ROOT}/docs/site/404.html" "${PUBLIC}/404.html"
copy "${ROOT}/docs/site/sitemap.xml" "${PUBLIC}/sitemap.xml"
copy "${ROOT}/docs/site/assets/site.css" "${PUBLIC}/assets/site.css"
copy "${ROOT}/docs/site/assets/site.js" "${PUBLIC}/assets/site.js"

# The one-command installer is published under a .txt name. GitHub Pages returns unknown
# extensions as application/octet-stream, and Invoke-RestMethod would hand that back as bytes.
copy "${ROOT}/installer/windows/install-mathtype-rs.ps1" "${PUBLIC}/install-mathtype-rs.ps1.txt"

# Brand tokens and the selected brand assets.
copy "${ROOT}/docs/brand/tokens.css" "${PUBLIC}/assets/brand/tokens.css"
for name in \
  icon.svg \
  icon-small.svg \
  icon.ico \
  lockup-light.svg \
  lockup-dark.svg \
  mark.svg \
  mark-dark.svg \
  social-preview.png \
  NOTICE
do
  copy "${ROOT}/assets/brand/${name}" "${PUBLIC}/assets/brand/${name}"
done
# Derived site images, committed under docs/site/assets/images/.
for src in "${ROOT}"/docs/site/assets/images/*; do
  if [[ ! -f "${src}" ]]; then
    printf 'build.sh: no site images found in docs/site/assets/images/\n' >&2
    exit 1
  fi
  copy "${src}" "${PUBLIC}/assets/images/$(basename "${src}")"
done

# The tutorial is the only docs page published besides the site pages, in both languages.
copy "${ROOT}/docs/tutorial/latex-to-docx.html" "${PUBLIC}/tutorial/latex-to-docx/index.html"
copy "${ROOT}/docs/tutorial/en/latex-to-docx.html" "${PUBLIC}/en/tutorial/latex-to-docx/index.html"

# Fixed timestamps make repeated assemblies byte-for-byte comparable.
find "${PUBLIC}" -exec touch -t 200001010000.00 {} +

printf 'build.sh: assembled %s files in %s\n' \
  "$(find "${PUBLIC}" -type f | wc -l | tr -d ' ')" "${PUBLIC}"
