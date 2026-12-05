#!/usr/bin/env bash
# 校验 Windows 宿主冒烟证据目录。manifest.json 的必填字段、六个阶段、阶段日志与截图的
# SHA256、安装包与 zip 的 SHA256 都要核对，只有 overall 为 PASS 且全部检查成立时通过。
# 证据按架构区分，清单里的机器架构与产物文件名必须同 --arch 一致。
#
# 用法：
#   bash ci/release/check-smoke-evidence.sh --arch x64|arm64 --evidence <证据目录> --release-out <产物目录>
#   bash ci/release/check-smoke-evidence.sh --self-test
#
# --release-out 里的安装包与 zip 必须与清单里的文件名、SHA256 一致，用来证明冒烟用的是
# 同一次标签 CI 运行上传的产物。--self-test 在临时目录里构造正反样例，不读仓库文件。
set -euo pipefail

usage() {
    cat <<'EOF'
用法：
  bash ci/release/check-smoke-evidence.sh --arch x64|arm64 --evidence <证据目录> --release-out <产物目录>
  bash ci/release/check-smoke-evidence.sh --self-test
  bash ci/release/check-smoke-evidence.sh -h|--help
EOF
}

MODE=validate
ARCH=x64
EVIDENCE=""
RELEASE_OUT=""

while [ "$#" -gt 0 ]; do
    case "$1" in
        --arch)
            [ "$#" -ge 2 ] || { echo "错误：--arch 需要 x64 或 arm64" >&2; exit 1; }
            ARCH="$2"
            shift 2
            ;;
        --evidence)
            [ "$#" -ge 2 ] || { echo "错误：--evidence 需要目录" >&2; exit 1; }
            EVIDENCE="$2"
            shift 2
            ;;
        --release-out)
            [ "$#" -ge 2 ] || { echo "错误：--release-out 需要目录" >&2; exit 1; }
            RELEASE_OUT="$2"
            shift 2
            ;;
        --self-test)
            MODE=self-test
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "错误：未知参数 $1" >&2
            usage >&2
            exit 1
            ;;
    esac
done

case "$ARCH" in
    x64|arm64) ;;
    *)
        echo "错误：--arch 只接受 x64 或 arm64，实际 $ARCH" >&2
        exit 1
        ;;
esac

command -v python3 >/dev/null 2>&1 || { echo "错误：需要 python3" >&2; exit 1; }

exec python3 -I - "$MODE" "$EVIDENCE" "$RELEASE_OUT" "$ARCH" <<'PY'
import hashlib
import json
import os
import re
import shutil
import sys
import tempfile

REQUIRED_STAGES = [
    "install-full",
    "word-smoke",
    "ole-smoke",
    "wps-smoke",
    "uninstall-reinstall",
    "portable-zip",
]
STAGE_TITLES = {
    "install-full": "标准完整模式安装",
    "word-smoke": "Word 安装后冒烟",
    "ole-smoke": "OLE 安装后冒烟",
    "wps-smoke": "WPS 首次启用与编辑冒烟",
    "uninstall-reinstall": "卸载重装",
    "portable-zip": "免安装解压冒烟",
}
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")
TAG_RE = re.compile(r"^v([0-9]+)\.([0-9]+)\.([0-9]+)$")
COMMIT_RE = re.compile(r"^[0-9a-fA-F]{40}$")
RUN_RE = re.compile(r"^https://github\.com/[^/]+/[^/]+/actions/runs/[0-9]+(?:[/?#].*)?$")


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def evidence_path(evidence, relative, errors, label):
    """Resolve a manifest path below the evidence root; reject absolute paths and '..'."""
    if not isinstance(relative, str) or not relative.strip():
        errors.append("%s 不是非空路径" % label)
        return None
    normalized = relative.replace("\\", "/")
    if normalized.startswith("/") or re.match(r"^[A-Za-z]:", normalized):
        errors.append("%s 必须是相对路径：%s" % (label, relative))
        return None
    if ".." in normalized.split("/"):
        errors.append("%s 不能跳出证据目录：%s" % (label, relative))
        return None
    root = os.path.realpath(evidence)
    path = os.path.realpath(os.path.join(root, normalized))
    try:
        inside = os.path.commonpath([root, path]) == root
    except ValueError:
        inside = False
    if not inside:
        errors.append("%s 不在证据目录内：%s" % (label, relative))
        return None
    if not os.path.isfile(path):
        errors.append("%s 不存在：%s" % (label, path))
        return None
    return path


def check_file_hash(evidence, entry, errors, label):
    if not isinstance(entry, dict):
        errors.append("%s 必须是含 file 与 sha256 的对象" % label)
        return None
    path = evidence_path(evidence, entry.get("file"), errors, label + ".file")
    digest = entry.get("sha256")
    if not isinstance(digest, str) or not SHA256_RE.fullmatch(digest):
        errors.append("%s.sha256 不是 64 位小写十六进制" % label)
        return path
    if path is not None:
        actual = sha256_file(path)
        if actual != digest:
            errors.append("%s 的 SHA256 不匹配：清单 %s，实际 %s" % (label, digest, actual))
    return path


def validate(evidence, release_out, arch):
    errors = []
    manifest_path = os.path.join(evidence, "manifest.json")
    if not os.path.isfile(manifest_path):
        return ["缺少清单文件：%s" % manifest_path]
    try:
        with open(manifest_path, "r", encoding="utf-8-sig") as handle:
            manifest = json.load(handle)
    except (OSError, ValueError) as error:
        return ["manifest.json 无法解析：%s" % error]
    if not isinstance(manifest, dict):
        return ["manifest.json 顶层必须是对象"]

    required_keys = [
        "schema", "version", "tag", "source_commit", "ci_run_url", "operator",
        "artifacts", "machine", "hosts", "preflight", "stages",
        "started_at", "finished_at", "overall",
    ]
    for key in required_keys:
        if key not in manifest:
            errors.append("manifest.json 缺少字段 %s" % key)
    if errors:
        return errors

    if manifest.get("schema") != 1:
        errors.append("schema 必须为 1")

    tag = manifest.get("tag")
    version = manifest.get("version")
    match = TAG_RE.fullmatch(tag) if isinstance(tag, str) else None
    if not match:
        errors.append("tag 必须是 vMAJOR.MINOR.PATCH：%r" % tag)
    elif version != tag[1:]:
        errors.append("version %r 与 tag %r 不一致" % (version, tag))

    commit = manifest.get("source_commit")
    if not isinstance(commit, str) or not COMMIT_RE.fullmatch(commit):
        errors.append("source_commit 必须是 40 位提交 SHA：%r" % commit)

    run_url = manifest.get("ci_run_url")
    if not isinstance(run_url, str) or not RUN_RE.fullmatch(run_url):
        errors.append("ci_run_url 必须是 GitHub Actions 运行地址：%r" % run_url)

    operator = manifest.get("operator")
    if not isinstance(operator, str) or not operator.strip():
        errors.append("operator 不能为空")

    machine = manifest.get("machine")
    if not isinstance(machine, dict):
        errors.append("machine 必须是对象")
    else:
        for key in ("name", "os"):
            value = machine.get(key)
            if not isinstance(value, str) or not value.strip():
                errors.append("machine.%s 不能为空" % key)
        if machine.get("architecture") != arch:
            errors.append(
                "machine.architecture 应为 %s，实际 %r"
                % (arch, machine.get("architecture"))
            )

    hosts = manifest.get("hosts")
    if not isinstance(hosts, dict):
        errors.append("hosts 必须是对象")
    else:
        for key in ("word", "wps"):
            value = hosts.get(key)
            if not isinstance(value, str) or not value.strip():
                errors.append("hosts.%s 不能为空" % key)

    preflight = manifest.get("preflight")
    if not isinstance(preflight, dict):
        errors.append("preflight 必须是对象")
    else:
        if preflight.get("status") != "PASS":
            errors.append("preflight.status 必须为 PASS")
        failures = preflight.get("failures")
        if not isinstance(failures, list):
            errors.append("preflight.failures 必须是数组")
        elif failures:
            errors.append("preflight.failures 必须为空：%r" % failures)
        check_file_hash(
            evidence,
            {"file": preflight.get("log"), "sha256": preflight.get("log_sha256")},
            errors,
            "preflight 日志",
        )

    artifacts = manifest.get("artifacts")
    if not isinstance(artifacts, dict):
        errors.append("artifacts 必须是对象")
    else:
        expected = {
            "setup": "mathtype-rs-%s-windows-%s-setup.exe" % (version, arch),
            "zip": "mathtype-rs-%s-windows-%s.zip" % (version, arch),
        }
        for kind in ("setup", "zip"):
            artifact = artifacts.get(kind)
            label = "artifacts.%s" % kind
            if not isinstance(artifact, dict):
                errors.append("%s 必须是对象" % label)
                continue
            if artifact.get("file") != expected[kind]:
                errors.append(
                    "%s.file 应为 %s，实际 %r" % (label, expected[kind], artifact.get("file"))
                )
            digest = artifact.get("sha256")
            if not isinstance(digest, str) or not SHA256_RE.fullmatch(digest):
                errors.append("%s.sha256 不是 64 位小写十六进制" % label)
            size = artifact.get("bytes")
            if not isinstance(size, int) or size <= 0:
                errors.append("%s.bytes 必须是正整数" % label)
            release_path = os.path.join(release_out, expected[kind])
            if not os.path.isfile(release_path):
                errors.append("%s 在 release-out 中不存在：%s" % (label, release_path))
            elif isinstance(digest, str) and SHA256_RE.fullmatch(digest):
                actual = sha256_file(release_path)
                if actual != digest:
                    errors.append(
                        "%s 与 release-out 同名文件的 SHA256 不一致：清单 %s，实际 %s"
                        % (label, digest, actual)
                    )

    stages = manifest.get("stages")
    if not isinstance(stages, list):
        errors.append("stages 必须是数组")
        stages = []
    observed_names = [stage.get("name") if isinstance(stage, dict) else None for stage in stages]
    if observed_names != REQUIRED_STAGES:
        errors.append(
            "阶段清单必须是 %s，实际 %s"
            % ("、".join(REQUIRED_STAGES), "、".join(str(name) for name in observed_names))
        )
    for index, stage in enumerate(stages):
        if not isinstance(stage, dict):
            errors.append("stages[%d] 必须是对象" % index)
            continue
        name = stage.get("name")
        label = "阶段 %s" % name
        if stage.get("status") != "PASS":
            errors.append("%s 的 status 必须为 PASS" % label)
        if not isinstance(stage.get("manual"), bool):
            errors.append("%s.manual 必须是布尔值" % label)
        checks = stage.get("checks")
        if not isinstance(checks, list) or not checks:
            errors.append("%s.checks 必须是非空数组" % label)
        else:
            for check_index, check in enumerate(checks):
                if not isinstance(check, dict) or check.get("ok") is not True:
                    errors.append("%s.checks[%d] 必须记录 ok=true" % (label, check_index))
        check_file_hash(
            evidence,
            {"file": stage.get("log"), "sha256": stage.get("log_sha256")},
            errors,
            label + " 日志",
        )
        extra_logs = stage.get("extra_logs")
        if extra_logs is None:
            extra_logs = []
        if not isinstance(extra_logs, list):
            errors.append("%s.extra_logs 必须是数组" % label)
        else:
            for extra_index, extra in enumerate(extra_logs):
                check_file_hash(evidence, extra, errors, "%s 附加日志[%d]" % (label, extra_index))
        screenshots = stage.get("screenshots")
        if not isinstance(screenshots, list):
            errors.append("%s.screenshots 必须是数组" % label)
            screenshots = []
        else:
            for shot_index, shot in enumerate(screenshots):
                check_file_hash(evidence, shot, errors, "%s 截图[%d]" % (label, shot_index))
        if name == "wps-smoke":
            if stage.get("manual") is not True:
                errors.append("阶段 wps-smoke 必须标记 manual=true")
            if not screenshots:
                errors.append("阶段 wps-smoke 至少需要一张截图")
            confirmed = stage.get("manual_confirmed_by")
            if not isinstance(confirmed, str) or not confirmed.strip():
                errors.append("阶段 wps-smoke 必须记录 manual_confirmed_by")

    if manifest.get("overall") != "PASS":
        errors.append("overall 必须为 PASS")
    for key in ("started_at", "finished_at"):
        value = manifest.get(key)
        if not isinstance(value, str) or not value.strip():
            errors.append("%s 不能为空" % key)

    return errors


def build_fixture(root, arch):
    evidence = os.path.join(root, "evidence")
    release_out = os.path.join(root, "release-out")
    version = "1.1.0"
    tag = "v1.1.0"
    setup_name = "mathtype-rs-%s-windows-%s-setup.exe" % (version, arch)
    zip_name = "mathtype-rs-%s-windows-%s.zip" % (version, arch)

    def write(relative, data):
        path = os.path.join(root, relative)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as handle:
            handle.write(data)
        return path

    write(os.path.join("release-out", setup_name), b"setup fixture bytes")
    write(os.path.join("release-out", zip_name), b"zip fixture bytes")

    preflight_rel = "logs/preflight.log"
    write(os.path.join("evidence", preflight_rel), b"preflight PASS\n")

    stages = []
    for name in REQUIRED_STAGES:
        log_rel = "logs/%s.log" % name
        log_path = write(os.path.join("evidence", log_rel), ("%s PASS\n" % name).encode())
        screenshots = []
        if name == "wps-smoke":
            shot_rel = "screenshots/wps-first-enable.png"
            shot_path = write(os.path.join("evidence", shot_rel), b"\x89PNG\r\n\x1a\nfixture")
            screenshots = [{"file": shot_rel, "sha256": sha256_file(shot_path)}]
        stage = {
            "name": name,
            "title": STAGE_TITLES[name],
            "manual": name == "wps-smoke",
            "status": "PASS",
            "started_at": "2026-01-01T00:00:00Z",
            "finished_at": "2026-01-01T00:01:00Z",
            "log": log_rel,
            "log_sha256": sha256_file(log_path),
            "checks": [{"name": "fixture check", "ok": True, "detail": ""}],
            "extra_logs": [],
            "screenshots": screenshots,
            "manual_confirmed_by": "fixture" if name == "wps-smoke" else None,
            "detail": "",
        }
        stages.append(stage)

    manifest = {
        "schema": 1,
        "version": version,
        "tag": tag,
        "source_commit": "a" * 40,
        "ci_run_url": "https://github.com/example/mathtype-rs/actions/runs/123456",
        "operator": "fixture",
        "artifacts": {
            "setup": {
                "file": setup_name,
                "sha256": sha256_file(os.path.join(release_out, setup_name)),
                "bytes": os.path.getsize(os.path.join(release_out, setup_name)),
            },
            "zip": {
                "file": zip_name,
                "sha256": sha256_file(os.path.join(release_out, zip_name)),
                "bytes": os.path.getsize(os.path.join(release_out, zip_name)),
            },
        },
        "machine": {
            "name": "SMOKE-VM",
            "os": "Microsoft Windows 11 Pro",
            "version": "10.0.22631 build 22631",
            "architecture": arch,
            "is_admin": True,
        },
        "hosts": {"word": "16.0.17928", "wps": "12.1.0.16910", "libreoffice": "24.2"},
        "preflight": {
            "status": "PASS",
            "log": preflight_rel,
            "log_sha256": sha256_file(os.path.join(evidence, preflight_rel)),
            "failures": [],
        },
        "stages": stages,
        "started_at": "2026-01-01T00:00:00Z",
        "finished_at": "2026-01-01T01:00:00Z",
        "overall": "PASS",
    }
    write_manifest(evidence, manifest)
    return evidence, release_out, manifest


def write_manifest(evidence, manifest):
    path = os.path.join(evidence, "manifest.json")
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(manifest, handle, ensure_ascii=False, indent=2)
        handle.write("\n")


def self_test():
    failures = 0
    total = 0
    for arch in ("x64", "arm64"):
        other = "arm64" if arch == "x64" else "x64"
        cases = []

        def rewrite(evidence, manifest):
            write_manifest(evidence, manifest)

        def corrupt(relative):
            def apply(evidence, release_out, manifest):
                if relative.startswith("release-out/"):
                    base = os.path.dirname(os.path.abspath(release_out))
                else:
                    base = evidence
                path = os.path.join(base, relative)
                with open(path, "ab") as handle:
                    handle.write(b"tamper")
            return apply

        def missing_field(evidence, _release_out, manifest):
            del manifest["ci_run_url"]
            rewrite(evidence, manifest)

        def overall_fail(evidence, _release_out, manifest):
            manifest["overall"] = "FAIL"
            rewrite(evidence, manifest)

        def stage_fail(evidence, _release_out, manifest):
            manifest["stages"][1]["status"] = "FAIL"
            rewrite(evidence, manifest)

        def missing_screenshot(evidence, _release_out, manifest):
            manifest["stages"][3]["screenshots"] = []
            rewrite(evidence, manifest)

        def missing_stage(evidence, _release_out, manifest):
            del manifest["stages"][5]
            rewrite(evidence, manifest)

        def traversal(evidence, _release_out, manifest):
            manifest["stages"][0]["log"] = "../../manifest.json"
            rewrite(evidence, manifest)

        def not_manual(evidence, _release_out, manifest):
            manifest["stages"][3]["manual"] = False
            rewrite(evidence, manifest)

        def missing_confirmer(evidence, _release_out, manifest):
            manifest["stages"][3]["manual_confirmed_by"] = ""
            rewrite(evidence, manifest)

        def wrong_arch(evidence, _release_out, manifest):
            manifest["machine"]["architecture"] = other
            rewrite(evidence, manifest)

        cases.append(("完整样例通过", None, True))
        cases.append(("缺少必填字段失败", missing_field, False))
        cases.append(("overall 不为 PASS 失败", overall_fail, False))
        cases.append(("阶段失败失败", stage_fail, False))
        cases.append(("日志 SHA256 不匹配失败", corrupt("logs/word-smoke.log"), False))
        cases.append((
            "产物 SHA256 不匹配失败",
            corrupt("release-out/mathtype-rs-1.1.0-windows-%s-setup.exe" % arch),
            False,
        ))
        cases.append(("WPS 缺截图失败", missing_screenshot, False))
        cases.append(("阶段缺失失败", missing_stage, False))
        cases.append(("日志路径跳出证据目录失败", traversal, False))
        cases.append(("WPS 未标记人工失败", not_manual, False))
        cases.append(("WPS 缺人工确认人失败", missing_confirmer, False))
        cases.append(("机器架构不匹配失败", wrong_arch, False))

        for name, prepare, expected_ok in cases:
            label = "%s（%s）" % (name, arch)
            total += 1
            root = tempfile.mkdtemp(prefix="mathtype-smoke-evidence-")
            try:
                evidence, release_out, manifest = build_fixture(root, arch)
                if prepare is not None:
                    prepare(evidence, release_out, manifest)
                errors = validate(evidence, release_out, arch)
                ok = not errors
                if ok == expected_ok:
                    print("[ok]   %s" % label)
                else:
                    failures += 1
                    print("[FAIL] %s：预期%s，实际%s%s" % (
                        label,
                        "通过" if expected_ok else "失败",
                        "通过" if ok else "失败",
                        "" if ok else "（%s）" % "；".join(errors),
                    ))
            finally:
                shutil.rmtree(root, ignore_errors=True)

    if failures:
        print("自测失败：%d 个样例结果不符合预期" % failures)
        return 1
    print("自测通过：%d 个样例" % total)
    return 0


def main():
    mode, evidence, release_out, arch = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
    if mode == "self-test":
        return self_test()
    if not evidence or not release_out:
        print("错误：--evidence 与 --release-out 都必填", file=sys.stderr)
        return 2
    if not os.path.isdir(evidence):
        print("错误：证据目录不存在：%s" % evidence, file=sys.stderr)
        return 1
    if not os.path.isdir(release_out):
        print("错误：产物目录不存在：%s" % release_out, file=sys.stderr)
        return 1
    errors = validate(evidence, release_out, arch)
    if errors:
        print("冒烟证据校验失败：", file=sys.stderr)
        for error in errors:
            print("  - %s" % error, file=sys.stderr)
        return 1
    print("冒烟证据校验通过：%s" % evidence)
    return 0


sys.exit(main())
PY
