# CI 与发布

## 工作流

`.github/workflows/ci.yml` 在推送 `main`、推送 `v*` 标签、拉取请求与手动触发时运行：

| 作业 | 运行环境 | 内容 |
| --- | --- | --- |
| `fmt` | ubuntu-24.04 | `cargo fmt --all -- --check` |
| `clippy` | ubuntu-24.04 | 清理工作区产物后 `cargo clippy --workspace --all-targets -- -D warnings` |
| `test` | ubuntu-24.04 | `cargo test --workspace --no-fail-fast` |
| `test-addin-python` | ubuntu-24.04 | 构建 `mathtype-rs`，跑 LibreOffice 加载项的 unittest 与 UNO 测试 |
| `check-windows` | windows-latest | `ci/check-windows.ps1`，编译与测试只在 Windows 上成立的加载项 |
| `validate-release` | ubuntu-24.04 | 标签与工作区版本、CHANGELOG 小节一致（仅标签） |
| `build-linux` | ubuntu-24.04 加 Debian 12 容器 | 生成 Linux amd64 发布包（标签与拉取请求） |
| `build-windows` | windows-latest | 生成 Windows x64 发布包（标签与拉取请求） |
| `release` | ubuntu-24.04 | 汇总两个平台的包，创建或更新 GitHub Release（仅标签） |

`.github/workflows/pages.yml` 在推送 `main` 后把 `docs/tutorial/latex-to-docx.html` 发布到 GitHub Pages。

## 运行环境

Linux 作业用 GitHub 托管的 `ubuntu-24.04`，Rust 1.99.1 由 `dtolnay/rust-toolchain` 安装，`clippy` 与 `rustfmt` 组件按作业需要勾选。测试需要的 `soffice` 由作业现装 `libreoffice-writer`、`libreoffice-draw`、`libreoffice-math`，加载项的 UNO 测试另装 `python3-uno` 与 `libreoffice-script-provider-python`。版本跟随 Ubuntu 24.04 的 LibreOffice 24.2。

`build-linux` 不用宿主的工具链。它在 `rust:1.99.1-bookworm` 容器里编译，产物的 glibc 下限为 2.35，Ubuntu 22.04、Debian 12 及更新版本都能启动。容器里临时安装 `binutils` 供脚本读取 GLIBC 符号版本，构建完成后把工作区交还宿主用户。

Windows 构建用 `windows-latest`，脚本见 `ci/release/package-windows.ps1`，以静态链接的 MSVC 运行库出包。

## 缓存

`clippy`、`test`、`test-addin-python` 用 `actions/cache` 缓存 `~/.cargo/registry` 与 `target`，键带作业名与 `Cargo.lock` 的哈希。`build-linux` 在一次性容器里编译，不缓存。

`target` 缓存会让 cargo 按 mtime 把内容已变的包判为 Fresh，旧 rlib 被下游链接，报缺字段或缺方法（#197、#204）。所以编译作业在构建前运行 `ci/clean-workspace-target.sh`，按 `cargo tree --workspace --depth 0` 列出的包逐个 `cargo clean --package`，dev 与 release 两个 profile 都删，只留第三方依赖。删除后工作区各包必然重编，第三方依赖仍从缓存复用。

## 视觉验证

面板字形对照图与间距样张需要正版 Times New Roman、Arial、Courier New、Symbol、MT Extra 与宋体。这些字体不能随仓库分发，GitHub 托管的运行器上没有，因此这两项不在工作流里跑，改在装有字体的机器上手工执行：

```sh
cargo run -q -p mathtype-rs -- palette-sheet target/visual
cargo run -q -p mathtype-rs -- spacing-sheet target/visual-spacing
```

`ci/Dockerfile` 仍可用于本地或自托管环境：把字体放进被忽略的 `ci/fonts/`，构建镜像后在其中运行上面两条命令。字体文件与来源见 `ci/fonts/README.md`。

## 本地 CI 镜像

```sh
docker build --platform linux/amd64 -f ci/Dockerfile -t mathtype-ci:libreoffice-26.8.3-fonts .
```

镜像基于 `rust:1.99.1`，预装 `clippy`、`rustfmt` 与 LibreOffice 26.8.3 系列包，并把 `ci/fonts/` 里的字体装进 `/usr/share/fonts/truetype/mathtype/`。`ci/fonts/` 只提交说明，字体文件被 `.gitignore` 排除。镜像构建末尾用 `fc-match` 逐项核对字体路径，缺文件时构建失败。

## 内嵌字体

发布包可以带上 MathType 的五个 Euclid 字母面。两个构建作业在编译前从仓库 Secret 还原字体，打包脚本检测到文件就加 `--features euclid-fonts`，把字节编进可执行文件；没有文件时按无内嵌构建，源码与 crate 源码包都不含字体。

五个 ttf 打成 zip 再 base64 约 131 KB，超过 Secret 的 48 KB 上限，所以拆成三段：`MATHTYPE_FONTS_ZIP_B64_A`、`MATHTYPE_FONTS_ZIP_B64_B`、`MATHTYPE_FONTS_ZIP_B64_C`。作业按顺序拼接后解码。更新字体时重新生成 zip，重新切三段，覆盖这三个 Secret。

```sh
cd crates/mt-render/assets/fonts/mathtype
zip -q -X /tmp/fonts.zip eumat1.ttf eumat1b.ttf eumat2.ttf eufrak.ttf eufrakb.ttf
base64 -w0 /tmp/fonts.zip | split -b 44700 --numeric-suffixes=0 - /tmp/font-part-
gh secret set MATHTYPE_FONTS_ZIP_B64_A < /tmp/font-part-0
gh secret set MATHTYPE_FONTS_ZIP_B64_B < /tmp/font-part-1
gh secret set MATHTYPE_FONTS_ZIP_B64_C < /tmp/font-part-2
```

`split` 的第三段可能不满 44 700 字节，`split` 生成的段名与上面的命令一致时才是三个文件。切分成两段以外的数量时，同步改工作流里的拼接表达式。

## 发布

推送 `vMAJOR.MINOR.PATCH` 标签触发发布。`validate-release` 先核对标签与 `Cargo.toml` 的工作区版本、`CHANGELOG.md` 的对应小节。两个平台的包都以 `release-out/` 为根，`release` 作业下载后运行 `ci/release/publish.sh`：

- 校验压缩包名与标签版本一致，生成 `SHA256SUMS` 并自检。
- 从 CHANGELOG 抽取该版本小节，补上安装说明，写成 `release-notes.md`。
- 用 `gh release` 创建或更新 Release，上传 `SHA256SUMS`、Linux 压缩包与 Windows 压缩包。重跑同一标签时覆盖同名附件。

设 `RELEASE_DRY_RUN=1` 时只生成这些文件，不创建 Release。本地试跑需要 `GITHUB_REF_NAME`，例如：

```sh
GITHUB_REF_NAME=v0.8.0 RELEASE_DRY_RUN=1 bash ci/release/publish.sh
```

## crates.io 发布

标签工作流只构建两个平台的包并创建 GitHub Release，14 个库 crate 的 crates.io 发布仍在工作流之外手工执行。每轮发布在标签工作流全绿之后进行。执行机器需要一份 cargo 令牌，令牌所属账号是这些 crate 的所有者。

发布源取标签提交，不要直接从默认分支发布。工作流之外合入 `main` 的提交不在标签里，从它发布会让 crates.io 上的产物与 GitHub Release 指向不同提交。发布前检出标签并确认工作树干净：

```sh
git switch --detach vX.Y.Z
test "$(git rev-parse HEAD)" = "$(git rev-parse 'vX.Y.Z^{commit}')"
test -z "$(git status --porcelain)"
```

按依赖顺序逐个发布：

mt-core、mt-tex、mt-mtef、mt-omml、mt-docx、mt-layout、mt-mathml、mt-render、mt-style-preset、mt-batch、mt-numbering、mt-docx-layout、mt-edit、mt-html。

每个 crate 先做 dry-run，通过后再发布：

```sh
cargo publish --dry-run -p <crate>
cargo publish -p <crate>
```

发布后核对 `https://crates.io/api/v1/crates/<crate>` 的 `max_version`。三个应用 crate（`mathtype-rs`、`mathtype-ole-server`、`mathtype-word-addin`）不发 crates.io。

## crates.io yank

补丁版本携带了破坏性接口变化，或某个版本无法正常编译时，对该版本执行 yank：

```sh
cargo yank --version <版本> <crate>
```

yank 只影响新的解析，已有锁文件里的版本不变。执行后用 `https://crates.io/api/v1/crates/<crate>` 的 `versions[].yanked` 核对结果。

## 仓库设置

`main` 只允许 squash 合并，合并后删除源分支，PR 分支落后时提示更新。分支规则定义在 `.github/rulesets/main.json`，要求拉取请求、线性历史、会话解决与七个必需检查（`fmt`、`clippy`、`test`、`test-addin-python`、`check-windows`、`build-linux`、`build-windows`）。规则在仓库公开后由管理员应用，命令见 `docs/agents/issue-tracker.md`。
