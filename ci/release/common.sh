# 发布脚本共用的仓库根定位、版本读取、常量列表、校验函数。被 source 使用，不单独执行。

# 14 个发布到 crates.io 的库 crate，按依赖拓扑顺序排列。
# 三个应用 crate（mathtype-rs、mathtype-ole-server、mathtype-word-addin）不发 crates.io。
LIBRARY_CRATES=(
    mt-core
    mt-tex
    mt-mtef
    mt-omml
    mt-docx
    mt-layout
    mt-mathml
    mt-render
    mt-style-preset
    mt-batch
    mt-numbering
    mt-docx-layout
    mt-edit
    mt-html
)

# 内嵌 Euclid 字母面所需的五个字体文件。
EUCLID_FONT_FILES=(
    eumat1.ttf
    eumat1b.ttf
    eumat2.ttf
    eufrak.ttf
    eufrakb.ttf
)

# 从本文件位置向上两级得到仓库根。
release_root() {
    (cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
}

# 输出 [workspace.package] 的 version，读取失败时输出空行。
workspace_version() {
    awk '
        /^\[workspace\.package\]/ { section = 1; next }
        /^\[/ { section = 0 }
        section && /^version[[:space:]]*=/ {
            value = $0
            sub(/^[^=]*=[[:space:]]*"/, "", value)
            sub(/".*$/, "", value)
            print value
            exit
        }
    ' Cargo.toml
}

# 校验 [workspace.dependencies] 中所有带 version 的 mt-* 条目与工作区版本一致。
check_workspace_dep_versions() {
    local expected="$1"
    local mismatch
    mismatch="$(awk -v expected="$expected" '
        /^\[workspace\.dependencies\]/ { section = 1; next }
        /^\[/ { section = 0 }
        section && /^mt-[a-z0-9-]+[[:space:]]*=/ && /version[[:space:]]*=/ {
            name = $0
            sub(/[[:space:]]*=.*$/, "", name)
            ver = $0
            sub(/^.*version[[:space:]]*=[[:space:]]*"/, "", ver)
            sub(/".*$/, "", ver)
            if (ver != expected) {
                print name " (" ver ")"
            }
        }
    ' Cargo.toml)"
    if [ -n "$mismatch" ]; then
        echo "错误：Cargo.toml 的 [workspace.dependencies] 存在版本不一致的条目（预期 ${expected}）：" >&2
        printf '%s\n' "$mismatch" >&2
        return 1
    fi
}

# 校验标签非空且符合 vMAJOR.MINOR.PATCH 格式。
validate_tag_format() {
    local tag="${1:-}"
    if [ -z "$tag" ]; then
        echo "错误：缺少 TAG 或 GITHUB_REF_NAME" >&2
        return 1
    fi
    if [[ ! "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
        echo "错误：Release 标签必须是 vMAJOR.MINOR.PATCH：$tag" >&2
        return 1
    fi
}

# 从 CHANGELOG.md 抽取指定版本（不含前缀 v）的小节正文，去掉首尾多余空行。
extract_changelog_section() {
    local ver="$1"
    local raw
    raw="$(awk -v ver="$ver" '
        index($0, "## v" ver) == 1 {
            rest = substr($0, length("## v" ver) + 1)
            if (rest == "" || rest ~ /^[[:space:]]/) { found = 1; next }
        }
        found && index($0, "## v") == 1 { exit }
        found { print }
    ' CHANGELOG.md)"
    printf '%s\n' "$raw" | awk 'NF { started = 1 } started'
}
