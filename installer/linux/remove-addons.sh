#!/bin/sh
# 移除当前用户的 WPS 加载项与 LibreOffice 扩展。
set -e

/usr/share/mathtype-rs/apps/wps-addin/uninstall-linux.sh

if command -v unopkg >/dev/null 2>&1; then
    if unopkg list 2>/dev/null | grep -q 'org.cislunarspace.mathtyper.addin'; then
        unopkg remove org.cislunarspace.mathtyper.addin
    fi
fi

data_dir=""
if [ -n "${XDG_DATA_HOME:-}" ] && [ "${XDG_DATA_HOME#/}" != "$XDG_DATA_HOME" ]; then
    data_dir="$XDG_DATA_HOME/mathtype-rs"
elif [ -n "${HOME:-}" ]; then
    data_dir="$HOME/.local/share/mathtype-rs"
fi
if [ -n "$data_dir" ]; then
    rm -f "$data_dir/install.json"
fi
