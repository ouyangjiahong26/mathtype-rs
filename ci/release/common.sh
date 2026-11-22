# 发布脚本共用的仓库根定位与工作区版本读取。被 source 使用，不单独执行。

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
