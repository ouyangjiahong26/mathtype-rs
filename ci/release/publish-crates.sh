#!/usr/bin/env bash
# 按依赖拓扑顺序将 14 个库 crate 发布到 crates.io，或按逆向拓扑顺序执行版本撤回（yank）。
#
# 重跑幂等与断点续发：
# 发布每个包前查询 crates.io 稀疏索引判断 <crate>@<version> 是否已存在。
# 已存在且未撤回时跳过并记录日志，第 N 个包因网络波动中断后重跑可从断点继续。
# 全部发布完成后逐个核对 14 个库 crate 的线上状态。
#
# 回滚辅助：
# 传入 --yank 时按逆向拓扑顺序撤回已发布的版本，支持用 --crates 限定受影响的库 crate。
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$SCRIPT_DIR/common.sh"
cd "$(release_root)"

fail() {
    echo "错误：$*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
用法：
  bash ci/release/publish-crates.sh --tag vX.Y.Z [选项]

选项：
  --tag vX.Y.Z              目标版本标签（也可通过 TAG 或 GITHUB_REF_NAME 传入）
  --dry-run                 预检试跑模式，只校验与打包，不上传也不执行线上 yank
  --yank                    按逆向拓扑顺序对目标版本执行 cargo yank
  --crates <列表>           仅在 --yank 下使用，逗号分隔的库 crate 名单，留空表示全部 14 个
  --verify-tag-head         强制校验工作树干净且当前 HEAD 精确等于标签指向的提交
  --check-github-release    校验对应标签的 GitHub Release 已公开且九个附件齐全
  --allow-dirty             仅在本地 --dry-run 且未开启 --verify-tag-head 时允许未提交改动
  -h, --help                显示本帮助说明
EOF
}

DRY_RUN="${CRATES_DRY_RUN:-0}"
MODE="publish"
CRATES_FILTER=""
VERIFY_TAG_HEAD=0
CHECK_GH_RELEASE=0
ALLOW_DIRTY=0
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
        --yank)
            MODE="yank"
            shift
            ;;
        --crates)
            [ "$#" -ge 2 ] || fail "--crates 需要传入逗号分隔的包名列表"
            CRATES_FILTER="$2"
            shift 2
            ;;
        --verify-tag-head)
            VERIFY_TAG_HEAD=1
            shift
            ;;
        --check-github-release)
            CHECK_GH_RELEASE=1
            shift
            ;;
        --allow-dirty)
            ALLOW_DIRTY=1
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

if [ -n "$CRATES_FILTER" ] && [ "$MODE" != "yank" ]; then
    fail "--crates 仅支持配合 --yank 使用，正常发布始终按完整拓扑顺序检查全部 14 个库 crate"
fi

if [ "$ALLOW_DIRTY" -eq 1 ] && { [ "$DRY_RUN" != "1" ] || [ "$VERIFY_TAG_HEAD" -eq 1 ]; }; then
    fail "--allow-dirty 仅允许在本地 --dry-run 且未启用 --verify-tag-head 时使用"
fi

TAG="${CLI_TAG:-${TAG:-${GITHUB_REF_NAME:-}}}"
validate_tag_format "$TAG"
VERSION="${TAG#v}"

CARGO_BIN="${CARGO_BIN:-cargo}"
GH_BIN="${GH_BIN:-gh}"
REPO="${GITHUB_REPOSITORY:-ouyangjiahong26/mathtype-rs}"
INDEX_URL="${CRATES_IO_INDEX_URL:-https://index.crates.io}"
VERIFY_ATTEMPTS="${CRATES_VERIFY_ATTEMPTS:-12}"
VERIFY_INTERVAL="${CRATES_VERIFY_INTERVAL:-5}"

command -v "$CARGO_BIN" >/dev/null 2>&1 || fail "未找到 cargo 命令：$CARGO_BIN"
command -v python3 >/dev/null 2>&1 || fail "未找到 python3 命令"

# 1. 复用 validate.sh 核对标签、工作区版本、依赖版本、CHANGELOG 小节。
TAG="$TAG" bash "$SCRIPT_DIR/validate.sh"

# 2. 核对 14 个库 crate 的清单完整性与拓扑依赖顺序，防止 Cargo.toml 变更引入逆序依赖。
python3 - "$VERSION" "${LIBRARY_CRATES[@]}" <<'PY'
import pathlib, sys, tomllib

expected_ver = sys.argv[1]
crates = sys.argv[2:]
crate_set = set(crates)

with open("Cargo.toml", "rb") as f:
    root_toml = tomllib.load(f)

ws_deps = root_toml.get("workspace", {}).get("dependencies", {})
for name in crates:
    if name not in ws_deps:
        sys.exit(f"错误：根 Cargo.toml 的 [workspace.dependencies] 缺少 {name}")
    entry = ws_deps[name]
    ver = entry.get("version") if isinstance(entry, dict) else entry
    if ver != expected_ver:
        sys.exit(f"错误：根 Cargo.toml 中 {name} 的声明版本为 {ver}，预期 {expected_ver}")

seen = set()
for name in crates:
    manifest_path = pathlib.Path("crates") / name / "Cargo.toml"
    if not manifest_path.is_file():
        sys.exit(f"错误：未找到库清单 {manifest_path}")
    with open(manifest_path, "rb") as f:
        manifest = tomllib.load(f)
    pkg = manifest.get("package", {})
    if pkg.get("name") != name:
        sys.exit(f"错误：{manifest_path} 的 package.name 为 {pkg.get('name')}，预期 {name}")
    if pkg.get("publish") is False:
        sys.exit(f"错误：{manifest_path} 设置了 publish = false")
    pkg_ver = pkg.get("version")
    if isinstance(pkg_ver, dict):
        if not pkg_ver.get("workspace"):
            sys.exit(f"错误：{manifest_path} 未继承工作区版本")
    elif pkg_ver != expected_ver:
        sys.exit(f"错误：{manifest_path} 版本为 {pkg_ver}，预期 {expected_ver}")

    for section in ("dependencies", "dev-dependencies", "build-dependencies"):
        for dep_name in manifest.get(section, {}):
            if dep_name in crate_set and dep_name not in seen:
                sys.exit(f"错误：拓扑顺序违规，{name} 在 [{section}] 中依赖排在其后的 {dep_name}")
    seen.add(name)
PY

# 3. 严禁把私有 Euclid 字体打包发往 crates.io。
FONT_DIR="crates/mt-render/assets/fonts/mathtype"
if [ -d "$FONT_DIR" ]; then
    shopt -s nullglob
    private_fonts=( "$FONT_DIR"/*.ttf "$FONT_DIR"/*.otf )
    shopt -u nullglob
    if [ "${#private_fonts[@]}" -gt 0 ]; then
        fail "检测到私有字体文件（${private_fonts[*]}），crates.io 发布环境不得包含私有字体"
    fi
fi

# 4. 校验工作树干净与标签提交精确一致。
# 正式执行（非 dry-run）或显式指定 --verify-tag-head 时，强制要求精确检出标签提交且工作树干净。
if [ "$DRY_RUN" != "1" ] || [ "$VERIFY_TAG_HEAD" -eq 1 ]; then
    if [ -n "$(git status --porcelain)" ]; then
        fail "Git 工作树存在未提交或未跟踪的文件，请保持工作树干净"
    fi
    TAG_COMMIT="$(git rev-parse --verify --quiet "refs/tags/${TAG}^{commit}" || true)"
    if [ -z "$TAG_COMMIT" ]; then
        fail "本地未找到标签 refs/tags/$TAG，请先检出精确标签提交"
    fi
    HEAD_COMMIT="$(git rev-parse HEAD)"
    if [ "$HEAD_COMMIT" != "$TAG_COMMIT" ]; then
        fail "当前 HEAD（$HEAD_COMMIT）与标签 $TAG 指向的提交（$TAG_COMMIT）不一致"
    fi
    echo "Git 提交校验通过：HEAD 精确指向标签 $TAG（$HEAD_COMMIT），工作树干净"
elif [ "$ALLOW_DIRTY" -ne 1 ]; then
    if [ -n "$(git status --porcelain)" ]; then
        fail "Git 工作树不干净（本地调试可加 --allow-dirty）"
    fi
fi

# 5. 按需核对 GitHub Release 已公开且九个发布附件齐全。
if [ "$CHECK_GH_RELEASE" -eq 1 ]; then
    command -v "$GH_BIN" >/dev/null 2>&1 || fail "未找到 gh 命令：$GH_BIN"
    RELEASE_ASSETS=(
        "mathtype-rs-$VERSION-linux-amd64.tar.gz"
        "mathtype-rs_${VERSION}_amd64.deb"
        "mathtype-rs-$VERSION-linux-arm64.tar.gz"
        "mathtype-rs_${VERSION}_arm64.deb"
        "mathtype-rs-$VERSION-windows-x64.zip"
        "mathtype-rs-$VERSION-windows-x64-setup.exe"
        "mathtype-rs-$VERSION-windows-arm64.zip"
        "mathtype-rs-$VERSION-windows-arm64-setup.exe"
        "mathtype-rs-$VERSION-macos-arm64.tar.gz"
    )
    set +e
    REL_JSON="$("$GH_BIN" release view "$TAG" --repo "$REPO" --json isDraft,assets 2>&1)"
    REL_RC=$?
    set -e
    if [ "$REL_RC" -ne 0 ]; then
        fail "GitHub Release $TAG 未就绪或无法读取：$REL_JSON"
    fi
    python3 -c '
import json, sys
data = json.loads(sys.argv[1])
wanted = set(sys.argv[2:])
if data.get("isDraft", False):
    sys.exit("GitHub Release 仍处于草稿状态，尚未正式发布")
assets = {a.get("name"): a.get("size", 0) for a in data.get("assets", []) if a.get("name")}
missing = sorted(wanted - set(assets.keys()))
if missing:
    sys.exit(f"GitHub Release 缺少必需附件：{missing}")
empty = [k for k in sorted(wanted) if assets.get(k, 0) <= 0]
if empty:
    sys.exit(f"GitHub Release 存在空附件：{empty}")
' "$REL_JSON" "SHA256SUMS" "${RELEASE_ASSETS[@]}"
    echo "GitHub Release $TAG 校验通过：已公开且九个发布附件齐全"
fi

# 计算 crate 在稀疏索引中的相对路径（遵循 Cargo 稀疏索引目录标准）。
sparse_index_path() {
    local lc="${1,,}"
    local len="${#lc}"
    case "$len" in
        1) printf '1/%s' "$lc" ;;
        2) printf '2/%s' "$lc" ;;
        3) printf '3/%s/%s' "${lc:0:1}" "$lc" ;;
        *) printf '%s/%s/%s' "${lc:0:2}" "${lc:2:2}" "$lc" ;;
    esac
}

# 查询单个 <crate>@<version> 在索引中的状态，输出 absent、published 或 yanked。
query_crate_version_state() {
    local crate="$1"
    local ver="$2"
    local rel_path
    rel_path="$(sparse_index_path "$crate")"
    local base="${INDEX_URL%/}"
    local tmp_body
    tmp_body="$(mktemp)"

    if [[ "$base" == file://* ]]; then
        local local_root="${base#file://}"
        local local_file="$local_root/$rel_path"
        if [ ! -f "$local_file" ]; then
            rm -f "$tmp_body"
            printf 'absent'
            return 0
        fi
        cp "$local_file" "$tmp_body"
    else
        local url="$base/$rel_path"
        local http_code
        if ! http_code="$(curl -sS --retry 3 --retry-delay 2 --max-time 20 \
            -H 'Cache-Control: no-cache' \
            -H 'User-Agent: mathtype-rs-release-script (https://github.com/ouyangjiahong26/mathtype-rs)' \
            -o "$tmp_body" -w '%{http_code}' "$url")"; then
            rm -f "$tmp_body"
            echo "错误：请求 crates.io 索引失败：$url" >&2
            return 1
        fi
        if [ "$http_code" = "404" ]; then
            rm -f "$tmp_body"
            printf 'absent'
            return 0
        fi
        if [ "$http_code" != "200" ]; then
            rm -f "$tmp_body"
            echo "错误：查询 crates.io 索引返回 HTTP $http_code：$url" >&2
            return 1
        fi
    fi

    local state
    if ! state="$(python3 - "$ver" "$tmp_body" <<'PY'
import json, sys

target_ver = sys.argv[1]
path = sys.argv[2]
matched = None
with open(path, "r", encoding="utf-8") as f:
    for raw in f:
        line = raw.strip()
        if not line:
            continue
        entry = json.loads(line)
        if entry.get("vers") == target_ver:
            matched = entry

if matched is None:
    print("absent", end="")
elif matched.get("yanked", False):
    print("yanked", end="")
else:
    print("published", end="")
PY
)"; then
        rm -f "$tmp_body"
        echo "错误：解析 $crate 的索引记录失败" >&2
        return 1
    fi
    rm -f "$tmp_body"
    printf '%s' "$state"
}

# 轮询等待索引同步到期望状态（published 或 yanked）。
wait_for_crate_state() {
    local crate="$1"
    local ver="$2"
    local expected="$3"
    local attempt=1
    local state=""
    while [ "$attempt" -le "$VERIFY_ATTEMPTS" ]; do
        state="$(query_crate_version_state "$crate" "$ver")"
        if [ "$state" = "$expected" ]; then
            return 0
        fi
        if [ "$attempt" -lt "$VERIFY_ATTEMPTS" ]; then
            echo "等待索引同步 $crate@$ver（当前状态：$state，期望：$expected，${VERIFY_INTERVAL} s 后第 $((attempt + 1)) 次核对）"
            sleep "$VERIFY_INTERVAL"
        fi
        attempt=$((attempt + 1))
    done
    fail "$crate@$ver 在 ${VERIFY_ATTEMPTS} 次核对后状态仍为 $state，未达到期望的 $expected"
}

if [ "$MODE" = "yank" ]; then
    # 构建逆向拓扑顺序列表：先撤回上层依赖包，再撤回底层基础包。
    SELECTED_SET=()
    if [ -n "$CRATES_FILTER" ]; then
        IFS=',' read -r -a raw_items <<< "$CRATES_FILTER"
        for item in "${raw_items[@]}"; do
            trimmed="$(printf '%s' "$item" | tr -d '[:space:]')"
            [ -n "$trimmed" ] || continue
            valid=0
            for known in "${LIBRARY_CRATES[@]}"; do
                if [ "$trimmed" = "$known" ]; then
                    valid=1
                    break
                fi
            done
            [ "$valid" -eq 1 ] || fail "未知或不可发布的包名：$trimmed（仅限 14 个库 crate）"
            SELECTED_SET+=("$trimmed")
        done
        [ "${#SELECTED_SET[@]}" -gt 0 ] || fail "--crates 解析后列表为空"
    else
        SELECTED_SET=("${LIBRARY_CRATES[@]}")
    fi

    YANK_ORDER=()
    for (( idx=${#LIBRARY_CRATES[@]} - 1; idx >= 0; idx-- )); do
        candidate="${LIBRARY_CRATES[$idx]}"
        for chosen in "${SELECTED_SET[@]}"; do
            if [ "$candidate" = "$chosen" ]; then
                YANK_ORDER+=("$candidate")
                break
            fi
        done
    done

    TO_YANK=()
    for crate in "${YANK_ORDER[@]}"; do
        state="$(query_crate_version_state "$crate" "$VERSION")"
        case "$state" in
            published)
                TO_YANK+=("$crate")
                ;;
            yanked)
                echo "跳过 $crate@$VERSION：已处于 yanked 状态"
                ;;
            absent)
                echo "跳过 $crate@$VERSION：线上未发布该版本"
                ;;
            *)
                fail "未知索引状态：$crate@$VERSION ($state)"
                ;;
        esac
    done

    if [ "${#TO_YANK[@]}" -eq 0 ]; then
        echo "目标库 crate 在版本 $VERSION 下均已处于 yanked 或未发布状态，无需操作"
        exit 0
    fi

    if [ "$DRY_RUN" = "1" ]; then
        echo "预检回滚通过（dry-run）：将按逆向拓扑顺序对 ${#TO_YANK[@]} 个包执行 yank（版本 $VERSION）：${TO_YANK[*]}"
        exit 0
    fi

    : "${CARGO_REGISTRY_TOKEN:?缺少 CARGO_REGISTRY_TOKEN}"

    for crate in "${TO_YANK[@]}"; do
        echo "正在撤回 $crate@$VERSION"
        CARGO_REGISTRY_TOKEN="$CARGO_REGISTRY_TOKEN" "$CARGO_BIN" yank --version "$VERSION" "$crate"
        wait_for_crate_state "$crate" "$VERSION" "yanked"
        echo "已确认 $crate@$VERSION 在索引中标记为 yanked"
    done

    for crate in "${YANK_ORDER[@]}"; do
        state="$(query_crate_version_state "$crate" "$VERSION")"
        if [ "$state" = "published" ]; then
            fail "回滚后核对失败：$crate@$VERSION 仍处于未撤回状态"
        fi
    done

    echo "版本 $VERSION 的 yank 回滚已完成并通过线上索引核对（共撤回 ${#TO_YANK[@]} 个包）"
    exit 0
fi

# 正常发布流程：按正向拓扑顺序检查 14 个库 crate 的线上状态。
PENDING_CRATES=()
for crate in "${LIBRARY_CRATES[@]}"; do
    state="$(query_crate_version_state "$crate" "$VERSION")"
    case "$state" in
        published)
            echo "跳过 $crate@$VERSION：线上已存在该版本"
            ;;
        yanked)
            fail "$crate@$VERSION 在 crates.io 上已存在且处于 yanked 状态，crates.io 不允许重发同一版本号，请升级补丁版本号后重新打标发布"
            ;;
        absent)
            PENDING_CRATES+=("$crate")
            ;;
        *)
            fail "未知索引状态：$crate@$VERSION ($state)"
            ;;
    esac
done

if [ "${#PENDING_CRATES[@]}" -eq 0 ]; then
    echo "全部 14 个库 crate 的 $VERSION 版本均已存在于 crates.io，无需重复发布"
    for crate in "${LIBRARY_CRATES[@]}"; do
        state="$(query_crate_version_state "$crate" "$VERSION")"
        [ "$state" = "published" ] || fail "终态核对异常：$crate@$VERSION 状态为 $state"
    done
    echo "线上核对通过：全部 14 个库 crate 的 $VERSION 版本均有效可用"
    exit 0
fi

if [ "$DRY_RUN" = "1" ]; then
    echo "待发布 ${#PENDING_CRATES[@]} 个库 crate（按拓扑顺序）：${PENDING_CRATES[*]}"
    PKG_ARGS=(--dry-run --locked)
    if [ "$ALLOW_DIRTY" -eq 1 ]; then
        PKG_ARGS+=(--allow-dirty)
    fi
    for crate in "${PENDING_CRATES[@]}"; do
        PKG_ARGS+=(-p "$crate")
    done
    "$CARGO_BIN" publish "${PKG_ARGS[@]}"
    echo "预检通过（dry-run）：待发布的 ${#PENDING_CRATES[@]} 个库 crate 均通过打包与编译校验"
    exit 0
fi

: "${CARGO_REGISTRY_TOKEN:?缺少 CARGO_REGISTRY_TOKEN}"

echo "开始按拓扑顺序发布 ${#PENDING_CRATES[@]} 个待发库 crate（版本 $VERSION）"
for crate in "${LIBRARY_CRATES[@]}"; do
    state="$(query_crate_version_state "$crate" "$VERSION")"
    case "$state" in
        published)
            echo "跳过 $crate@$VERSION：线上已存在该版本"
            ;;
        yanked)
            fail "$crate@$VERSION 处于 yanked 状态，终止发布"
            ;;
        absent)
            echo "正在发布 $crate@$VERSION"
            CARGO_REGISTRY_TOKEN="$CARGO_REGISTRY_TOKEN" "$CARGO_BIN" publish --locked -p "$crate"
            wait_for_crate_state "$crate" "$VERSION" "published"
            echo "已确认 $crate@$VERSION 在 crates.io 索引生效"
            ;;
        *)
            fail "未知索引状态：$crate@$VERSION ($state)"
            ;;
    esac
done

echo "正在逐个核对全部 14 个库 crate 在 crates.io 上的终态（版本 $VERSION）"
for crate in "${LIBRARY_CRATES[@]}"; do
    state="$(query_crate_version_state "$crate" "$VERSION")"
    if [ "$state" != "published" ]; then
        fail "终态核对失败：$crate@$VERSION 状态为 $state，预期 published"
    fi
    echo "核对通过：$crate@$VERSION（$state）"
done

echo "全部 14 个库 crate 的 $VERSION 版本已发布并在 crates.io 核对通过"
