#!/usr/bin/env bash
# 标签发布收尾与受控回滚：收集两个平台的四个产物，生成 SHA256SUMS 与 Release 说明，
# 用 gh 创建或幂等更新 GitHub Release 并同步五个附件。
#
# 首次创建时单条命令原子化上传全部附件，避免先创建空 Release 再补传。
# Release 已存在时覆盖同名附件、清理多余旧附件、更新发布标题及说明正文。
# 传入 --rollback（或设 RELEASE_ROLLBACK=1）可撤回删除指定标签的 GitHub Release（保留 Git 标签）。
# 设 RELEASE_DRY_RUN=1（或传入 --dry-run）时只生成本地文件或打印回滚计划，不调用 gh。
#
# 依赖环境变量：GITHUB_REF_NAME（或 TAG）。非 dry-run 时另需 GH_TOKEN。
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
cd "$(release_root)"

fail() {
    echo "错误：$*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
用法：
  TAG=vX.Y.Z bash ci/release/publish.sh [--dry-run] [--rollback] [--tag vX.Y.Z]

选项：
  --tag vX.Y.Z      指定发布标签（默认读取 TAG 或 GITHUB_REF_NAME）
  --dry-run         本地试跑，等同于 RELEASE_DRY_RUN=1
  --rollback        删除对应标签的 GitHub Release（保留 Git 标签），等同于 RELEASE_ROLLBACK=1
  -h, --help        显示本帮助说明

环境变量：
  MATHTYPE_RS_SIGNED=true
                    本次 Windows 产物的签名结果，取 build-windows 作业的 signed 输出。
                    为 true 时发布说明写已签名，其他值写未签名与 SmartScreen 步骤。
EOF
}

DRY_RUN="${RELEASE_DRY_RUN:-0}"
ROLLBACK="${RELEASE_ROLLBACK:-0}"
SIGNED="${MATHTYPE_RS_SIGNED:-false}"
CLI_TAG=""

while [ "$#" -gt 0 ]; do
    case "$1" in
        --tag)
            [ "$#" -ge 2 ] || fail "--tag 需要传入标签值"
            CLI_TAG="$2"
            shift 2
            ;;
        --dry-run)
            DRY_RUN="1"
            shift
            ;;
        --rollback)
            ROLLBACK="1"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            fail "未知参数：$1"
            ;;
    esac
done

TAG="${CLI_TAG:-${TAG:-${GITHUB_REF_NAME:-}}}"
validate_tag_format "$TAG"
VERSION="${TAG#v}"

if [ -f Cargo.toml ] && [ "$ROLLBACK" != "1" ]; then
    WORKSPACE_VERSION="$(workspace_version)"
    if [ -n "$WORKSPACE_VERSION" ] && [ "$WORKSPACE_VERSION" != "$VERSION" ]; then
        fail "标签 $TAG 与工作区版本 $WORKSPACE_VERSION 不一致"
    fi
fi

REPO="${GITHUB_REPOSITORY:-ouyangjiahong26/mathtype-rs}"
GH_BIN="${GH_BIN:-gh}"

if [ "$DRY_RUN" != "1" ]; then
    : "${GH_TOKEN:?缺少 GH_TOKEN}"
    command -v "$GH_BIN" >/dev/null 2>&1 || fail "未找到 gh 命令：$GH_BIN"
fi

if [ "$ROLLBACK" = "1" ]; then
    if [ "$DRY_RUN" = "1" ]; then
        echo "RELEASE_DRY_RUN=1，未执行回滚。计划删除 $REPO 的 Release $TAG（保留 Git 标签 $TAG）"
        exit 0
    fi
    set +e
    VIEW_OUT="$("$GH_BIN" release view "$TAG" --repo "$REPO" --json tagName,isDraft 2>&1)"
    VIEW_RC=$?
    set -e
    if [ "$VIEW_RC" -ne 0 ]; then
        if printf '%s\n' "$VIEW_OUT" | grep -Eqi 'release not found|http 404|not found'; then
            echo "Release $TAG 不存在，无需回滚"
            exit 0
        fi
        fail "查询 Release $TAG 失败：$VIEW_OUT"
    fi
    "$GH_BIN" release delete "$TAG" --repo "$REPO" --yes
    echo "已删除 Release $TAG（保留 Git 标签 $TAG）"
    exit 0
fi

OUT="${RELEASE_OUT_DIR:-release-out}"
[ -d "$OUT" ] || fail "未找到产物目录 $OUT"

# 清理上次运行可能残留的衍生文件与打包临时目录，确保每次从干净状态生成。
rm -f "$OUT/SHA256SUMS" "$OUT/release-notes.md"
rm -rf "$OUT/linux-stage" "$OUT/windows-stage"

shopt -s nullglob
linux_archives=( "$OUT"/*-linux-amd64.tar.gz )
debs=( "$OUT"/*_amd64.deb )
windows_archives=( "$OUT"/*-windows-x64.zip )
setups=( "$OUT"/*-windows-x64-setup.exe )
all_entries=( "$OUT"/* )
shopt -u nullglob

if [ "${#linux_archives[@]}" -ne 1 ]; then
    fail "预期 1 个 Linux 压缩包，实际 ${#linux_archives[@]} 个"
fi
if [ "${#debs[@]}" -ne 1 ]; then
    fail "预期 1 个 Debian 包，实际 ${#debs[@]} 个"
fi
if [ "${#windows_archives[@]}" -ne 1 ]; then
    fail "预期 1 个 Windows 压缩包，实际 ${#windows_archives[@]} 个"
fi
if [ "${#setups[@]}" -ne 1 ]; then
    fail "预期 1 个 Windows 安装包，实际 ${#setups[@]} 个"
fi

LINUX_NAME="mathtype-rs-$VERSION-linux-amd64.tar.gz"
DEB_NAME="mathtype-rs_${VERSION}_amd64.deb"
WINDOWS_NAME="mathtype-rs-$VERSION-windows-x64.zip"
SETUP_NAME="mathtype-rs-$VERSION-windows-x64-setup.exe"
[ "$(basename "${linux_archives[0]}")" = "$LINUX_NAME" ] ||
    fail "Linux 压缩包名与标签版本不一致：$(basename "${linux_archives[0]}")"
[ "$(basename "${debs[0]}")" = "$DEB_NAME" ] ||
    fail "Debian 包名与标签版本不一致：$(basename "${debs[0]}")"
[ "$(basename "${windows_archives[0]}")" = "$WINDOWS_NAME" ] ||
    fail "Windows 压缩包名与标签版本不一致：$(basename "${windows_archives[0]}")"
[ "$(basename "${setups[0]}")" = "$SETUP_NAME" ] ||
    fail "Windows 安装包名与标签版本不一致：$(basename "${setups[0]}")"
[ -s "$OUT/$LINUX_NAME" ] || fail "Linux 压缩包为空文件：$OUT/$LINUX_NAME"
[ -s "$OUT/$DEB_NAME" ] || fail "Debian 包为空文件：$OUT/$DEB_NAME"
[ -s "$OUT/$WINDOWS_NAME" ] || fail "Windows 压缩包为空文件：$OUT/$WINDOWS_NAME"
[ -s "$OUT/$SETUP_NAME" ] || fail "Windows 安装包为空文件：$OUT/$SETUP_NAME"

for entry in "${all_entries[@]}"; do
    base="$(basename "$entry")"
    if [ "$base" != "$LINUX_NAME" ] && [ "$base" != "$DEB_NAME" ] &&        [ "$base" != "$WINDOWS_NAME" ] && [ "$base" != "$SETUP_NAME" ]; then
        fail "产物目录 $OUT 含预期之外的残留文件或目录：$base"
    fi
done

(
    cd "$OUT"
    sha256sum "$LINUX_NAME" "$DEB_NAME" "$WINDOWS_NAME" "$SETUP_NAME" > SHA256SUMS
    sha256sum --check --quiet SHA256SUMS
)

CURATED_NOTES="docs/releases/$TAG.md"
if [ -f "$CURATED_NOTES" ]; then
    [ -s "$CURATED_NOTES" ] || fail "发布说明文件为空：$CURATED_NOTES"
    cp "$CURATED_NOTES" "$OUT/release-notes.md"
else
    [ -f CHANGELOG.md ] || fail "未找到 CHANGELOG.md"
    SECTION="$(extract_changelog_section "$VERSION")"
    if [ -z "$SECTION" ]; then
        fail "CHANGELOG.md 缺少 v$VERSION 小节或小节正文为空"
    fi

    {
        printf '%s\n\n' "$SECTION"
        printf '## 安装\n\n'
        printf 'Linux amd64：\n\n'
        printf '```bash\n'
        printf 'sudo apt install ./%s\n' "$DEB_NAME"
        printf 'mathtype-rs-install-addons\n'
        printf '```\n\n'
        printf '也可以解压 tar 包直接运行：\n\n'
        printf '```bash\n'
        printf 'tar -xzf %s\n' "$LINUX_NAME"
        printf 'mkdir -p ~/.local/bin\n'
        printf 'mv mathtype-rs ~/.local/bin/\n'
        printf 'export PATH="$HOME/.local/bin:$PATH"\n'
        printf 'mathtype-rs --version\n'
        printf '```\n\n'
        printf 'Linux 包在 Debian 12 上构建，需要 glibc 2.35 或更高，Ubuntu 22.04、Debian 12 及更新版本满足。\n\n'
        printf 'Windows x64 安装包（完整模式）：\n\n'
        printf '```powershell\n'
        printf '.\\%s /ALLUSERS /SILENT\n' "$SETUP_NAME"
        printf '```\n\n'
        printf '精简模式把 /ALLUSERS 换成 /CURRENTUSER，不注册 OLE，Word 内嵌公式不可用。\n\n'
        printf '免安装包解压后在管理员 PowerShell 里运行 install.ps1 -Scope Machine 配置加载项，精简模式去掉 -Scope Machine：\n\n'
        printf '```powershell\n'
        printf 'Expand-Archive %s -DestinationPath $env:LOCALAPPDATA\\Programs\\mathtype-rs\n' "$WINDOWS_NAME"
        printf 'powershell -ExecutionPolicy Bypass -File $env:LOCALAPPDATA\\Programs\\mathtype-rs\\install.ps1 -Scope Machine\n'
        printf '```\n\n'
        printf '卸载在管理员 PowerShell 里运行 install.ps1 -Uninstall -Scope Machine，精简模式去掉 -Scope Machine。\n\n'
        printf '用 SHA256SUMS 校验下载：\n\n'
        printf '```bash\n'
        printf 'sha256sum --check SHA256SUMS\n'
        printf '```\n'
    } > "$OUT/release-notes.md"
fi

# 签名状态取 build-windows 作业的输出。只有值为 true 时写已签名，其余情况保留
# SHA256 校验与 SmartScreen 绕过步骤。
{
    printf '\n## Windows 代码签名\n\n'
    if [ "$SIGNED" = "true" ]; then
        printf 'Windows 安装包与三个可执行文件已做 Authenticode 签名。\n'
    else
        printf 'Windows 产物尚未做 Authenticode 签名。SmartScreen 提示时选“更多信息”，再选“仍要运行”。\n'
    fi
} >> "$OUT/release-notes.md"

if [ "$DRY_RUN" = "1" ]; then
    echo "RELEASE_DRY_RUN=1，未创建 Release。生成的文件："
    ls -l "$OUT/SHA256SUMS" "$OUT/release-notes.md" "$OUT/$LINUX_NAME" "$OUT/$DEB_NAME" "$OUT/$WINDOWS_NAME" "$OUT/$SETUP_NAME"
    exit 0
fi

set +e
VIEW_OUT="$("$GH_BIN" release view "$TAG" --repo "$REPO" --json isDraft,assets 2>&1)"
VIEW_RC=$?
set -e

if [ "$VIEW_RC" -eq 0 ]; then
    "$GH_BIN" release upload "$TAG" --repo "$REPO" --clobber \
        "$OUT/SHA256SUMS" "$OUT/$LINUX_NAME" "$OUT/$DEB_NAME" "$OUT/$WINDOWS_NAME" "$OUT/$SETUP_NAME"

    STALE_ASSETS="$(python3 -c '
import json, sys
data = json.loads(sys.argv[1])
wanted = set(sys.argv[2:])
for asset in data.get("assets", []):
    name = asset.get("name", "")
    if name and name not in wanted:
        print(name)
' "$VIEW_OUT" "SHA256SUMS" "$LINUX_NAME" "$DEB_NAME" "$WINDOWS_NAME" "$SETUP_NAME")"

    if [ -n "$STALE_ASSETS" ]; then
        while IFS= read -r stale_name; do
            [ -n "$stale_name" ] || continue
            echo "清理 Release $TAG 上的旧附件：$stale_name"
            "$GH_BIN" release delete-asset "$TAG" "$stale_name" --repo "$REPO" --yes
        done <<< "$STALE_ASSETS"
    fi

    "$GH_BIN" release edit "$TAG" --repo "$REPO" \
        --title "$VERSION" \
        --notes-file "$OUT/release-notes.md" \
        --draft=false
    ACTION_WORD="已更新"
else
    if ! printf '%s\n' "$VIEW_OUT" | grep -Eqi 'release not found|http 404|not found'; then
        fail "查询 Release $TAG 失败：$VIEW_OUT"
    fi
    "$GH_BIN" release create "$TAG" \
        "$OUT/SHA256SUMS" \
        "$OUT/$LINUX_NAME" \
        "$OUT/$DEB_NAME" \
        "$OUT/$WINDOWS_NAME" \
        "$OUT/$SETUP_NAME" \
        --repo "$REPO" \
        --title "$VERSION" \
        --notes-file "$OUT/release-notes.md" \
        --verify-tag
    ACTION_WORD="已创建"
fi

# 读回核验 Release 已处于正式公开状态，且附件集合精确等于预期五项且均非空。
VERIFY_JSON="$("$GH_BIN" release view "$TAG" --repo "$REPO" --json isDraft,assets)"
python3 -c '
import json, sys
data = json.loads(sys.argv[1])
wanted = set(sys.argv[2:])
if data.get("isDraft", False):
    sys.exit("Release 仍处于草稿状态")
assets = {a.get("name"): a.get("size", 0) for a in data.get("assets", []) if a.get("name")}
if set(assets.keys()) != wanted:
    sys.exit(f"Release 附件集合不匹配，实际：{sorted(assets.keys())}，预期：{sorted(wanted)}")
empty = [k for k, sz in assets.items() if sz <= 0]
if empty:
    sys.exit(f"Release 存在空附件：{empty}")
' "$VERIFY_JSON" "SHA256SUMS" "$LINUX_NAME" "$DEB_NAME" "$WINDOWS_NAME" "$SETUP_NAME"

echo "Release $TAG $ACTION_WORD：https://github.com/$REPO/releases/tag/$TAG"
