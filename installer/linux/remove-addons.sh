#!/bin/sh
# 移除当前用户的 WPS 加载项与 LibreOffice 扩展。
set -e

/usr/share/mathtype-rs/apps/wps-addin/uninstall-linux.sh

if command -v unopkg >/dev/null 2>&1; then
    if unopkg list 2>/dev/null | grep -q 'org.cislunarspace.mathtyper.addin'; then
        unopkg remove org.cislunarspace.mathtyper.addin
    fi
fi
