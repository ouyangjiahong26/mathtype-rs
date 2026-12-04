#!/bin/sh
# 为当前用户注册 WPS 加载项与 LibreOffice 扩展。deb 只放文件，用户级注册由这条
# 命令完成，避免以 root 身份改写用户目录。
set -e

/usr/share/mathtype-rs/apps/wps-addin/install-linux.sh --binary /usr/bin/mathtype-rs

if command -v unopkg >/dev/null 2>&1; then
    unopkg add -f /usr/share/mathtype-rs/apps/libreoffice-addin/mathtype-rs-libreoffice-addin.oxt
fi
