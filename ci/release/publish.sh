#!/usr/bin/env bash
# 标签流水线的发布收尾：收集两个平台的包，生成 SHA256SUMS 与 Release 载荷，
# 上传到项目 generic 包仓库并创建 GitLab Release。
# 设 RELEASE_DRY_RUN=1 时只生成载荷，不上传、不创建 Release。
#
# 依赖环境变量：CI_COMMIT_TAG。上传时另需 CI_API_V4_URL、CI_PROJECT_ID、CI_JOB_TOKEN。
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
cd "$(release_root)"

TAG="${CI_COMMIT_TAG:?缺少 CI_COMMIT_TAG}"
if [[ ! "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "错误：Release 标签必须是 vMAJOR.MINOR.PATCH：$TAG" >&2
    exit 1
fi
VERSION="${TAG#v}"

DRY_RUN="${RELEASE_DRY_RUN:-0}"
if [ "$DRY_RUN" != "1" ]; then
    : "${CI_API_V4_URL:?缺少 CI_API_V4_URL}"
    : "${CI_PROJECT_ID:?缺少 CI_PROJECT_ID}"
    : "${CI_JOB_TOKEN:?缺少 CI_JOB_TOKEN}"
fi
API="${CI_API_V4_URL:-https://jihulab.com/api/v4}"
PID="${CI_PROJECT_ID:-0}"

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

node - "$TAG" "$VERSION" "$OUT" "$API" "$PID" SHA256SUMS "$LINUX_NAME" "$WINDOWS_NAME" <<'NODE'
const fs = require("fs");
const [tag, version, outDir, api, projectId, ...names] = process.argv.slice(2);
const assetUrl = (name) =>
    `${api}/projects/${projectId}/packages/generic/mathtype-rs/${version}/${name}`;
const body = {
    tag_name: tag,
    name: version,
    description: fs.readFileSync(`${outDir}/release-notes.md`, "utf8"),
    assets: {
        links: names.map((name) => ({
            name,
            url: assetUrl(name),
            direct_asset_path: `/${name}`,
        })),
    },
};
fs.writeFileSync(`${outDir}/release-create.json`, JSON.stringify(body, null, 2) + "\n");
NODE

if [ "$DRY_RUN" = "1" ]; then
    echo "RELEASE_DRY_RUN=1，未上传。生成的文件："
    ls -l "$OUT/SHA256SUMS" "$OUT/release-notes.md" "$OUT/release-create.json" "$OUT/$LINUX_NAME" "$OUT/$WINDOWS_NAME"
    exit 0
fi

PKG_BASE="${API}/projects/${PID}/packages/generic/mathtype-rs/${VERSION}"
package_status() {
    curl -sS -o /dev/null -w '%{http_code}' \
        --header "JOB-TOKEN: ${CI_JOB_TOKEN}" \
        "${PKG_BASE}/$1"
}
upload() {
    local name="$1" status
    status="$(package_status "$name")"
    case "$status" in
        200)
            local existing
            existing="$(mktemp)"
            if ! curl -fsS --retry 3 --retry-delay 5 \
                --header "JOB-TOKEN: ${CI_JOB_TOKEN}" \
                -o "$existing" \
                "${PKG_BASE}/${name}"; then
                rm -f "$existing"
                echo "错误：下载已存在的 $name 失败" >&2
                exit 1
            fi
            if cmp -s "$OUT/$name" "$existing"; then
                rm -f "$existing"
                echo "已存在且内容一致，跳过 $name"
                return
            fi
            rm -f "$existing"
            echo "错误：包仓库里的 $name 与本次构建不同。先在 Packages 页面删除 mathtype-rs ${VERSION} 下的 $name 再重跑。" >&2
            exit 1
            ;;
        404) ;;
        *)
            echo "错误：查询 $name 返回 HTTP $status" >&2
            exit 1
            ;;
    esac
    echo "上传 $name"
    if ! curl -fsS --retry 3 --retry-delay 5 \
        --header "JOB-TOKEN: ${CI_JOB_TOKEN}" \
        --upload-file "$OUT/$name" \
        "${PKG_BASE}/${name}" >/dev/null; then
        echo "错误：上传 $name 失败。若包仓库里已有同名文件，先在 Packages 页面删除 mathtype-rs ${VERSION} 下的 $name 再重跑。" >&2
        exit 1
    fi
}

upload SHA256SUMS
upload "$LINUX_NAME"
upload "$WINDOWS_NAME"

node ci/release/create-release.mjs "$API" "$PID" "$TAG" "$OUT/release-create.json"

echo "Release $TAG 已创建或更新，三个附件在 ${PKG_BASE}"
