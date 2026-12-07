#!/usr/bin/env bash
# Remove the MathTypeRs WPS 文字 add-in installed by install-linux.sh.
#
# Removes the two add-in directories, the publish.xml entry for this add-in,
# and the systemd user units. Other add-ins' directories and manifest entries
# are left untouched.
#
# Usage: apps/wps-addin/uninstall-linux.sh [--version VERSION]
set -euo pipefail

ADDIN_NAME=MathTypeRs

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../.." && pwd)
JSADDONS_DIR="$HOME/.local/share/Kingsoft/wps/jsaddons"
UNIT_DIR="$HOME/.config/systemd/user"

# shellcheck source=version.sh
. "$SCRIPT_DIR/version.sh"

usage() {
  awk 'NR==1 {next} /^#/ {sub(/^# ?/, ""); print; next} {exit}' "$0"
}

VERSION=""
while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION=${2:?--version needs a value}; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

VERSION=$(get_addin_version "$VERSION" "$SCRIPT_DIR") || exit 1

systemctl --user disable --now mathtype-rs-bridge.service mathtype-rs-wps-addin.service 2>/dev/null || true
rm -f "$UNIT_DIR/mathtype-rs-bridge.service" "$UNIT_DIR/mathtype-rs-wps-addin.service"
systemctl --user daemon-reload

# The bridge writes its port and token here; a stale file must not outlive the
# installation that produced it. The static server script lives next to it and
# is installed by install-linux.sh, so it goes away with the units.
DATA_BASE="${XDG_DATA_HOME:-}"
case "$DATA_BASE" in
  /*) ;;
  *) DATA_BASE="$HOME/.local/share" ;;
esac
rm -f "$DATA_BASE/mathtype-rs/bridge.json" "$DATA_BASE/mathtype-rs/serve_addin.py"

rm -rf "$JSADDONS_DIR/${ADDIN_NAME}_$VERSION" "$JSADDONS_DIR/${ADDIN_NAME}_"
echo "[uninstall] removed add-in directories for version $VERSION"

python3 - "$JSADDONS_DIR/publish.xml" "$ADDIN_NAME" <<'PY'
import sys, os, xml.etree.ElementTree as ET

path, name = sys.argv[1:3]
if not os.path.exists(path):
    sys.exit(0)
tree = ET.parse(path)
root = tree.getroot()
removed = 0
for node in root.findall(f"jspluginonline[@name='{name}']"):
    root.remove(node)
    removed += 1
if removed == 0:
    sys.exit(0)
if len(list(root)) == 0:
    os.remove(path)
    print(f"[uninstall] removed empty {path}")
else:
    tree.write(path, encoding='utf-8', xml_declaration=True)
    print(f"[uninstall] removed {removed} entry from {path}")
PY

# authaddin.json holds one entry per authorised add-in. Remove only ours, and
# drop its token from the wps namelist; other add-ins (Zotero and the like) stay.
python3 - "$JSADDONS_DIR/authaddin.json" "$ADDIN_NAME" <<'PY'
import sys, os, json, re

path, name = sys.argv[1:3]
if not os.path.exists(path):
    sys.exit(0)
try:
    with open(path, encoding='utf-8') as f:
        data = json.load(f)
except (OSError, ValueError):
    sys.exit(f"leaving {path} alone: it could not be read")

host = data.get('wps')
if not isinstance(host, dict):
    sys.exit(0)

tokens = [k for k, v in host.items()
          if k != 'namelist' and isinstance(v, dict) and v.get('name') == name]
for token in tokens:
    del host[token]

namelist = host.get('namelist', '')
kept = [t for t in re.split(r'[,;\s]+', namelist) if t and t not in tokens]
if kept:
    host['namelist'] = ','.join(kept)
else:
    host.pop('namelist', None)

if not host:
    data.pop('wps', None)

if data:
    with open(path, 'w', encoding='utf-8') as f:
        json.dump(data, f, indent=4, ensure_ascii=False)
else:
    os.remove(path)
print(f"[uninstall] removed '{name}' from {path}")
PY

echo "[uninstall] done. Restart WPS 文字; the MathType-rs tab will be gone."
