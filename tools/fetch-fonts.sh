#!/usr/bin/env bash
# 把本机 MathType 安装里的五个 Euclid 字母面复制到被 git 忽略的构建目录，
# 之后用 `cargo build -p mathtype-rs --features euclid-fonts` 就能编进可执行文件。
#
# 用法：
#   tools/fetch-fonts.sh
#   MATHTYPE_RS_FONT_DIR=/path/to/Fonts/TrueType tools/fetch-fonts.sh
#
# 字体不随仓库分发。脚本只从本机的 MathType 安装里复制，不下载任何文件。
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
dest="$root/crates/mt-render/assets/fonts/mathtype"
manifest="$root/ci/fonts.sha256"
files=()
expected=()
if [ ! -f "$manifest" ]; then
    echo "错误：缺少字体哈希清单 $manifest" >&2
    exit 1
fi
while read -r hash name _rest; do
    [ -n "${hash:-}" ] || continue
    case "$hash" in
        \#*) continue ;;
    esac
    name="${name%$'\r'}"
    if [[ ! "$hash" =~ ^[0-9a-f]{64}$ ]] || [ -z "${name:-}" ]; then
        echo "错误：字体哈希清单格式无效：$manifest" >&2
        exit 1
    fi
    expected+=("$hash")
    files+=("$name")
done < "$manifest"
if [ "${#files[@]}" -ne 5 ]; then
    echo "错误：字体哈希清单应列出 5 个文件，实际 ${#files[@]} 个" >&2
    exit 1
fi

candidates=()
[ -n "${MATHTYPE_RS_FONT_DIR:-}" ] && candidates+=("$MATHTYPE_RS_FONT_DIR")
candidates+=(
    "/c/Program Files (x86)/MathType/Fonts/TrueType"
    "/c/Program Files/MathType/Fonts/TrueType"
    "/mnt/c/Program Files (x86)/MathType/Fonts/TrueType"
    "/mnt/c/Program Files/MathType/Fonts/TrueType"
    "$HOME/.wine/drive_c/Program Files (x86)/MathType/Fonts/TrueType"
    "$HOME/.wine/drive_c/Program Files/MathType/Fonts/TrueType"
)

found=""
for dir in "${candidates[@]}"; do
    [ -d "$dir" ] || continue
    complete=1
    for f in "${files[@]}"; do
        [ -f "$dir/$f" ] || { complete=0; break; }
    done
    if [ "$complete" = "1" ]; then
        found="$dir"
        break
    fi
done

if [ -z "$found" ]; then
    cat >&2 <<'EOF'
没有找到完整的 MathType 字体目录。

字体不随仓库分发，需要本机的 MathType 安装提供。两条路：

1. 装 MathType 试用版，安装完成后重新运行本脚本。按 MathType EULA 2.4，
   试用到期后字体仍保留在本机。
   下载地址：https://www.mathtype.com/download/

2. 已经装在别处时，把目录传给脚本：
   MATHTYPE_RS_FONT_DIR="/path/to/MathType/Fonts/TrueType" tools/fetch-fonts.sh

常见的默认位置：
  C:\Program Files (x86)\MathType\Fonts\TrueType
  C:\Program Files\MathType\Fonts\TrueType
EOF
    exit 1
fi

mkdir -p "$dest"
for f in "${files[@]}"; do
    cp "$found/$f" "$dest/$f"
done

mismatch=0
for i in "${!files[@]}"; do
    actual="$(sha256sum "$dest/${files[$i]}" | cut -d' ' -f1)"
    if [ "$actual" != "${expected[$i]}" ]; then
        echo "警告：${files[$i]} 的哈希与常见版本不一致，可能是不同版本的 MathType" >&2
        mismatch=1
    fi
done

echo "已复制五个字母面到 $dest"
[ "$mismatch" = "1" ] && echo "版本与常见包不同，构建后请用 --font-report 核对家族与版本" >&2

cat <<'EOF'

下一步：

  cargo build --release -p mathtype-rs --features euclid-fonts
  target/release/mathtype-rs --font-report

--font-report 里五个字母面应显示 source: embedded in the executable。
这些文件在 .gitignore 里，不会被提交。构建产物携带字体，对外分发时按
MathType EULA 2.4.2 处理，不得单独再分发字体文件。
EOF
