#!/bin/sh
# 为当前用户注册 WPS 加载项与 LibreOffice 扩展。deb 只放文件，用户级注册由这条
# 命令完成，避免以 root 身份改写用户目录。
set -e

/usr/share/mathtype-rs/apps/wps-addin/install-linux.sh --binary /usr/bin/mathtype-rs

if command -v unopkg >/dev/null 2>&1; then
    unopkg add -f /usr/share/mathtype-rs/apps/libreoffice-addin/mathtype-rs-libreoffice-addin.oxt
fi

# LibreOffice 扩展与编辑器不在同一目录，安装时把编辑器绝对路径写进用户数据目录，
# 扩展的桥按这份配置启动，不查 PATH。
data_dir=""
if [ -n "${XDG_DATA_HOME:-}" ] && [ "${XDG_DATA_HOME#/}" != "$XDG_DATA_HOME" ]; then
    data_dir="$XDG_DATA_HOME/mathtype-rs"
elif [ -n "${HOME:-}" ]; then
    data_dir="$HOME/.local/share/mathtype-rs"
fi
if [ -n "$data_dir" ]; then
    mkdir -p "$data_dir"
    printf '{"editor":"%s"}\n' "/usr/bin/mathtype-rs" > "$data_dir/install.json"
fi
