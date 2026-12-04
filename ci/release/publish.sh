#!/usr/bin/env bash
# 标签发布收尾：收集两个平台的包，生成 SHA256SUMS 与 Release 说明，
# 用 gh 创建或更新 GitHub Release 并上传三个附件。
# 设 RELEASE_DRY_RUN=1 时只生成文件，不调用 gh。
#
# 依赖环境变量：GITHUB_REF_NAME（或 TAG）。非 dry-run 时另需 GH_TOKEN。
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
cd "$(release_root)"

TAG="${TAG:-${GITHUB_REF_NAME:-}}"
if [ -z "$TAG" ]; then
    echo "错误：缺少 GITHUB_REF_NAME 或 TAG" >&2
    exit 1
fi
if [[ ! "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "错误：Release 标签必须是 vMAJOR.MINOR.PATCH：$TAG" >&2
    exit 1
fi
VERSION="${TAG#v}"

DRY_RUN="${RELEASE_DRY_RUN:-0}"
if [ "$DRY_RUN" != "1" ]; then
    : "${GH_TOKEN:?缺少 GH_TOKEN}"
fi

OUT="release-out"
shopt -s nullglob
linux_archives=( "$OUT"/*-linux-amd64.tar.gz )
windows_archives=( "$OUT"/*-windows-x64.zip )
shopt -u nullglob

fail() {
    echo "错误：$*" >&2
    exit 1
}

if [ "${#linux_archives[@]}" -ne 1 ]; then
    fail "预期 1 个 Linux 压缩包，实际 ${#linux_archives[@]} 个"
fi
if [ "${#windows_archives[@]}" -ne 1 ]; then
    fail "预期 1 个 Windows 压缩包，实际 ${#windows_archives[@]} 个"
fi

LINUX_NAME="mathtype-rs-$VERSION-linux-amd64.tar.gz"
WINDOWS_NAME="mathtype-rs-$VERSION-windows-x64.zip"
[ "$(basename "${linux_archives[0]}")" = "$LINUX_NAME" ] ||
    fail "Linux 压缩包名与标签版本不一致：$(basename "${linux_archives[0]}")"
[ "$(basename "${windows_archives[0]}")" = "$WINDOWS_NAME" ] ||
    fail "Windows 压缩包名与标签版本不一致：$(basename "${windows_archives[0]}")"

(
    cd "$OUT"
    sha256sum "$LINUX_NAME" "$WINDOWS_NAME" > SHA256SUMS
    sha256sum --check --quiet SHA256SUMS
)

SECTION="$(awk -v ver="$VERSION" '
    index($0, "## v" ver) == 1 {
        rest = substr($0, length("## v" ver) + 1)
        if (rest == "" || rest ~ /^[[:space:]]/) { found = 1; next }
    }
    found && index($0, "## v") == 1 { exit }
    found { print }
' CHANGELOG.md)"
SECTION="$(printf '%s\n' "$SECTION" | awk 'NF { started = 1 } started')"
if [ -z "$SECTION" ]; then
    fail "CHANGELOG.md 缺少 v$VERSION 小节"
fi

{
    printf '%s\n\n' "$SECTION"
    printf '## 安装\n\n'
    printf 'Linux amd64：\n\n'
    printf '```bash\n'
    printf 'tar -xzf %s\n' "$LINUX_NAME"
    printf 'mkdir -p ~/.local/bin\n'
    printf 'mv mathtype-rs ~/.local/bin/\n'
    printf 'export PATH="$HOME/.local/bin:$PATH"\n'
    printf 'mathtype-rs --version\n'
    printf '```\n\n'
    printf 'Linux 包在 Debian 12 上构建，需要 glibc 2.35 或更高，Ubuntu 22.04、Debian 12 及更新版本满足。\n\n'
    printf 'Windows x64：\n\n'
    printf '```powershell\n'
    printf 'Expand-Archive %s -DestinationPath $env:LOCALAPPDATA\\mathtype-rs\n' "$WINDOWS_NAME"
    printf '$env:PATH = "$env:LOCALAPPDATA\\mathtype-rs;$env:PATH"\n'
    printf 'mathtype-rs.exe --version\n'
    printf '```\n\n'
    printf '用 SHA256SUMS 校验下载：\n\n'
    printf '```bash\n'
    printf 'sha256sum --check SHA256SUMS\n'
    printf '```\n'
} > "$OUT/release-notes.md"

if [ "$DRY_RUN" = "1" ]; then
    echo "RELEASE_DRY_RUN=1，未创建 Release。生成的文件："
    ls -l "$OUT/SHA256SUMS" "$OUT/release-notes.md" "$OUT/$LINUX_NAME" "$OUT/$WINDOWS_NAME"
    exit 0
fi

REPO="${GITHUB_REPOSITORY:-ouyangjiahong26/mathtype-rs}"
if gh release view "$TAG" --repo "$REPO" >/dev/null 2>&1; then
    gh release edit "$TAG" --repo "$REPO" --title "$VERSION" --notes-file "$OUT/release-notes.md"
else
    gh release create "$TAG" --repo "$REPO" --title "$VERSION" --notes-file "$OUT/release-notes.md" --verify-tag
fi
gh release upload "$TAG" --repo "$REPO" --clobber \
    "$OUT/SHA256SUMS" "$OUT/$LINUX_NAME" "$OUT/$WINDOWS_NAME"

echo "Release $TAG 已创建或更新：https://github.com/$REPO/releases/tag/$TAG"
