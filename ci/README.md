# CI 与发布

## 工作流

`.github/workflows/ci.yml` 在推送 `main`、推送 `v*` 标签与手动触发时运行。PR 的 CI 由 `review-gate.yml` 在 bot 批准后通过 `workflow_dispatch` 派发，push 不启动 CI。工作流按事件与 PR 编号或引用名设置并发组，同一 PR 的派发新运行会取消同类进行中的旧运行，`main` 分支与标签运行不取消。各作业分工如下：

| 作业 | 运行环境 | 内容 |
| --- | --- | --- |
| `fmt` | ubuntu-24.04 | `cargo fmt --all -- --check` |
| `clippy` | ubuntu-24.04 | 恢复缓存并清理工作区产物后运行 `cargo clippy --workspace --all-targets -- -D warnings`，再运行 `cargo check -p mt-docx --no-default-features` 并查它的依赖树，确认只读索引不带回 `zip`、`cfb`、`mt-mtef` 或 `mt-omml`，再查 `mt-omml` 含开发依赖的依赖树，确认宿主往返测试不带回 `mt-docx` 与 `zip` |
| `test` | ubuntu-24.04 | 安装 LibreOffice，恢复缓存并清理工作区产物后运行 `cargo test --workspace --no-fail-fast`，再运行 `ci/pages/build.sh` 与 `ci/pages/check.sh` |
| `test-addin-python` | ubuntu-24.04 | 安装 LibreOffice 及 UNO 组件，构建 `mathtype-rs` 后跑加载项的 unittest 与 UNO 测试 |
| `check-windows` | windows-latest | 恢复缓存并清理工作区产物后运行 `ci/check-windows.ps1`，检查并测试 `mathtype-word-addin` |
| `semver` | ubuntu-24.04 | 用 `cargo-semver-checks` 按各 crate 在 crates.io 上的最近发布版本检查 14 个库 crate 的公开 API，1.1.0 发布前为 0.9.0 |
| `wasm-size` | ubuntu-24.04 | 按 crate 建 cdylib 探针构建到 wasm32，打印体积表格并按 `ci/wasm-size-budget.txt` 的上限判定 |
| `validate-release` | ubuntu-24.04 | 核对标签、工作区版本、内部依赖版本、`CHANGELOG.md` 小节与 `docs/releases/<标签>.md`（仅标签） |
| `build-linux` | ubuntu-24.04 加 Debian 12 容器 | 准备内嵌字体并在容器内生成 Linux amd64 的 tar.gz 与 deb，标签与派发运行上传构件 |
| `build-linux-arm64` | ubuntu-24.04-arm 加 Debian 12 容器 | 同一流程在 ARM64 容器里生成 Linux arm64 的 tar.gz 与 deb |
| `build-windows` | windows-latest | 准备内嵌字体并生成 Windows x64 的 zip 与安装包，配置密钥时做 Authenticode 签名并上传签名报告，标签与派发运行上传构件，最后对已发布的最新 Release 跑一遍一行命令安装脚本 |
| `build-windows-arm64` | windows-11-arm | 生成 Windows arm64 的 zip 与安装包，编辑器原生 ARM64，Word 加载项与 OLE 对象服务器交叉编译为 x64，同样签名并冒烟，最后对已发布的最新 Release 跑一遍一行命令安装脚本 |
| `build-macos` | macos-15 | 准备内嵌字体，装 Homebrew cask 的 LibreOffice 后运行全工作区测试，生成 macOS arm64 的 tar.gz，标签与派发运行上传构件 |
| `report-checks` | ubuntu-24.04 | 派发运行结束后按十二个作业的结果写同名提交状态（仅派发） |
| `release` | ubuntu-24.04，`release` 环境 | 汇总三个平台共九个产物，在人工核对冒烟证据并批准 `release` 环境后创建或幂等更新 GitHub Release（仅标签） |

推送 `main`、review-gate 派发与手动触发时，`validate-release` 与 `release` 跳过，其余十二个作业并行运行，其中 `main` 分支运行负责写入默认分支缓存且不上传发布包构件。`workflow_dispatch` 的作业检查不进入 PR 的检查列表，也不满足规则集的必需检查，所以 `report-checks` 在十二个作业结束后为 `fmt`、`clippy`、`test`、`test-addin-python`、`check-windows`、`semver`、`wasm-size`、`build-linux`、`build-linux-arm64`、`build-windows`、`build-windows-arm64`、`build-macos` 写提交状态，对应作业通过时写 `success`，否则写 `failure`。`semver` 与 `wasm-size` 的状态暂不列入规则集，规则集文件要求其余十个检查，线上规则集在改动合入后同步。推送 `v*` 标签时，五个 `build-*` 作业等待 `validate-release` 通过后再打包，`release` 等待 `validate-release` 与十个必需检查作业全部通过并在 `release` 环境批准后执行，`semver` 不阻塞发布。

`.github/workflows/review-gate.yml` 在 `pull_request_review` 事件中运行，只接受 `cislunarspace-bot` 对当前 head 的 `APPROVED`。它检出被批准的提交，确认 bot 对该 head 的最后一条算数的评审仍是 `APPROVED` 且 head 未移动后，用 `gh workflow run` 在 PR head 分支上派发 `ci.yml`。PR head 上没有 `ci/bot-review.sh` 时，这一步从默认分支取这个文件，早于它合入开出的分支属于这种情况。`ci.yml` 的 `workflow_dispatch` 接收 `pr_number` 与 `head_sha`，每个必需作业在 checkout 之后用 `.github/actions/require-bot-approval` 核对派发 head 与当前 head 一致，且 bot 对 `head_sha` 的最后一条算数的评审为 `APPROVED`。不一致或未批准时该作业失败，`report-checks` 随之为对应检查写 `failure` 提交状态，规则集挡住合并。核对放在每个必需作业内，作业在 checkout 之后即失败，不进入耗时步骤。

算数的评审由 `ci/bot-review.sh` 判定，上面两处与 `docs/agents/pr-status.sh` 的评审模式都调用它。bot 在评审线程里的回复是一条正文为空的 `COMMENTED` 评审，不带结论，判定时略去。其余评审不论正文都算数，按提交顺序取最后一条，状态为 `APPROVED` 才算批准。

```bash
bash ci/bot-review.sh --pr <PR 编号> --head <head SHA> [--body]
bash ci/bot-review.sh --self-test
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--pr` | 无 | PR 编号，必填 |
| `--head` | 无 | PR head 的 40 位提交 SHA，必填 |
| `--body` | 关闭 | 输出最后一条算数的评审的正文，关闭时输出它的状态 |
| `--repo` | `GH_REPO` | 仓库，写成 `所有者/仓库`。`GH_REPO` 未设时取 `GITHUB_REPOSITORY`，两者都没有时要用 `--repo` 给出 |
| `--bot` | `BOT_LOGIN` | bot 的 GitHub 用户名，`BOT_LOGIN` 未设时为 `cislunarspace-bot` |
| `--self-test` | 关闭 | 用替身 `gh` 与固定的评审列表跑正反样例，不访问 GitHub。需要系统里的 `jq` |

没有算数的评审时输出为空。`--self-test` 由 `test` 作业运行。

`.github/workflows/publish-crates.yml` 通过手动触发（`workflow_dispatch`）运行，分 `preflight`、`publish` 两阶段将 14 个库 crate 按拓扑顺序发布到 crates.io，或按逆向拓扑顺序执行版本撤回（yank）。

`.github/workflows/pages.yml` 在推送 `main` 后运行 `bash ci/pages/build.sh` 组装 `public/`，再上传并部署到 GitHub Pages。站点包含项目主页、404 页、sitemap、`tutorial/latex-to-docx/` 子路径、一行命令安装脚本的发布副本 `install-mathtype-rs.ps1.txt`，不发布 `docs/` 下的其他文件。

## 公开 API 检查

`semver` 作业用 `obi1kenobi/cargo-semver-checks-action@v2` 检查 14 个库 crate 的公开 API，`fetch-depth: 0` 检出完整历史，`package` 输入按发布清单逐个列出 crate。动作按各 crate 在 crates.io 上的最近发布版本比对，1.1.0 发布前是 0.9.0。1.0.0 只发布过 GitHub Release 与 `v1.0.0` 标签，从未进入 crates.io，不能用作注册表基线。0.9.0 到 1.1.0 是主版本变化，1.1.0 的破坏性改动在这条基线下成立。决策见 `docs/adr/0014-public-api-freeze-at-1.1.md`。

本地按同一基线检查：

```sh
cargo install cargo-semver-checks --locked
cargo semver-checks --baseline-version 0.9.0 \
  -p mt-core -p mt-tex -p mt-mtef -p mt-omml -p mt-docx -p mt-layout \
  -p mt-mathml -p mt-render -p mt-style-preset -p mt-batch -p mt-numbering \
  -p mt-docx-layout -p mt-edit -p mt-html
```

从 1.1.0 起公开 API 冻结，后续版本只允许可加性变化。会改变已有接口的改动要进 2.0.0，并把门禁基线改到当时 crates.io 上的最近版本。

## wasm32 体积门禁

浏览器构建只用到部分库 crate。`wasm-size` 作业为 `mt-core`、`mt-omml`、`mt-mtef`、`mt-docx`、`mt-render` 各建一个 cdylib 探针，用工作区 `Cargo.toml` 的 `wasm-size` 构建配置构建到 `wasm32-unknown-unknown`，读产物字节数，再按 `ci/wasm-size-budget.txt` 的上限判定。不带特性构建的空 cdylib 是基线。探针放在 `tools/wasm-size`，它是工作区成员，不进 crates.io 发布清单，也不改 14 个库 crate 的公开 API。

本地运行同一条命令，输出就是 `docs/testing.md` 里那张表的格式：

```sh
bash ci/wasm-size.sh
```

上限取初测值加 5%，向上取整到 1 KiB，写在 `ci/wasm-size-budget.txt`。超限时作业失败，`report-checks` 为该作业写 `failure` 提交状态。该状态不列入规则集的必需检查，与 `semver` 相同。确认体积变化来自依赖或代码后，连同 `docs/testing.md` 的数字与这份上限一起更新。

`--self-test` 用固定字节数验证表格、增量与五种判定（全部在限内、超限、缺产物、预算缺条目、预算多条目），`test` 作业运行它。

## 运行环境

Linux 检查作业用 GitHub 托管的 `ubuntu-24.04`，ARM64 打包作业用 `ubuntu-24.04-arm`，macOS 作业用 `macos-15`（Apple Silicon，macos-14 镜像已于 2026 年 11 月退役）。Rust 1.99.1 由 `dtolnay/rust-toolchain` 安装，`clippy`、`rustfmt` 组件按作业需要勾选，`wasm-size` 另装 `wasm32-unknown-unknown` 目标。`test` 与 `test-addin-python` 共用本地复合动作 `.github/actions/install-libreoffice` 安装 LibreOffice 24.2 组件：动作读取 `libreoffice-writer`、`libreoffice-draw`、`libreoffice-math`、`python3-uno`、`libreoffice-script-provider-python` 五个包的 APT 候选版本生成哈希键，将离线 `.deb` 包缓存在 `~/.cache/apt-libreoffice` 供两个作业复用。`test` 安装前三个包，`test-addin-python` 传入 `uno: "true"` 安装全部五个包并核验 `soffice`、`uno` 模块、Python 脚本提供器注册库。

`build-linux` 与 `build-linux-arm64` 不用宿主的工具链。两者都在 `rust:1.99.1-bookworm` 容器里编译，容器镜像按运行器架构选择 amd64 或 arm64 变体，产物的 glibc 下限为 2.35，Ubuntu 22.04、Debian 12、更新的发行版都能启动。`package-linux.sh` 按 `uname -m` 决定产物名与 deb 的 `Architecture`，并核对可执行文件的 ELF 机器类型。容器挂载工作区目录、宿主 `~/.cargo/registry` 目录、宿主 `~/.cargo/git` 目录，按需安装 `binutils`、`dpkg-dev` 与 `python3`，分别供脚本读取 GLIBC 符号版本与 ELF 机器类型、计算 deb 依赖与打包 LibreOffice 扩展，退出时通过 `EXIT` 钩子把 `/work`、`/usr/local/cargo/registry`、`/usr/local/cargo/git` 属主归还宿主用户。

Windows 作业用 `windows-latest`，ARM64 打包作业用 `windows-11-arm`。`build-windows` 运行 `ci/release/package-windows.ps1`，以静态链接的 MSVC 运行库（`+crt-static`）出包。`build-windows-arm64` 先运行 `ci/check-windows.ps1`，在 ARM64 宿主上编译并测试加载项与对象服务器，再传入 `-Architecture arm64` 打包：编辑器用 `aarch64-pc-windows-msvc`，Word 加载项与 OLE 对象服务器用 `x86_64-pc-windows-msvc` 交叉编译。原因是 ARM64 Windows 上的 Office 与 WPS 是 ARM64EC 进程，进程内 COM 组件只能是 x64 或 ARM64EC，纯 ARM64 DLL 无法加载。x64 的 OLE 对象服务器通过进程外 COM 被 ARM64EC 宿主调用。脚本读取每个 PE 头的机器类型，编辑器必须是 ARM64（`0xAA64`），加载项与对象服务器必须是 x64（`0x8664`），安装后再核对一次。安装包由 Inno Setup 6.3 或更高版本编译，工作流在缺少 `ISCC.exe` 时用 `choco install innosetup` 安装。签名用 Windows SDK 自带的 `signtool.exe`，脚本先查 PATH，再从 `Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe` 或同目录的 `arm64\signtool.exe` 取最高版本。打包冒烟之后，两个作业各运行 `ci/smoke-install-script.ps1`，用已发布的最新 Release 走一遍 `installer/windows/install-mathtype-rs.ps1`，阶段见 `docs/testing.md` 的一行命令安装冒烟一节。

## 发布产物

| 文件 | 生成脚本 | 内容 |
| --- | --- | --- |
| `mathtype-rs-<版本>-windows-x64-setup.exe` | `package-windows.ps1 -Architecture x64` | Inno Setup 安装包，按完整或精简模式安装四个组件并按宿主注册 |
| `mathtype-rs-<版本>-windows-x64.zip` | `package-windows.ps1 -Architecture x64` | 同一套组件与 `install.ps1`，解压后手工安装 |
| `mathtype-rs-<版本>-windows-arm64-setup.exe` | `package-windows.ps1 -Architecture arm64` | 同上，编辑器与转换桥为原生 ARM64，加载项与对象服务器为 x64 |
| `mathtype-rs-<版本>-windows-arm64.zip` | `package-windows.ps1 -Architecture arm64` | 同上，免安装 |
| `mathtype-rs-<版本>-linux-amd64.tar.gz` | `package-linux.sh` | 编辑器、WPS 加载项与 LibreOffice 扩展 |
| `mathtype-rs_<版本>_amd64.deb` | `package-linux.sh` | 同一套组件加 systemd 用户单元、维护者脚本与按用户注册命令 |
| `mathtype-rs-<版本>-linux-arm64.tar.gz` | `package-linux.sh` | 同上，arm64 构建 |
| `mathtype-rs_<版本>_arm64.deb` | `package-linux.sh` | 同上，deb 的 `Architecture` 为 `arm64` |

文件命名规则：组件文件名以 `mathtype-rs` 为前缀，后接组件名，词之间用连字符。版本化产物按 `mathtype-rs-<版本>-<平台>-<架构>` 命名，安装包追加 `-setup`。Debian 包按 dpkg 约定用下划线连接包名、版本与架构。

## Windows 代码签名

`build-windows` 与 `build-windows-arm64` 在标签构建里给 `mathtype-rs.exe`、`mathtype-rs-word-addin.dll`、`mathtype-rs-ole-server.exe` 与安装包做 Authenticode 签名。证书来自两个仓库密钥，配置后签名，未配置时按未签名出包。仓库变量 `SIGN_WINDOWS=required` 可要求标签构建必须签名：

- `MATHTYPE_RS_SIGN_PFX_B64`：代码签名证书 PFX 文件的 Base64 编码，用 `base64 -w0 code-signing.pfx` 生成。
- `MATHTYPE_RS_SIGN_PFX_PASSWORD`：PFX 的密码。

```sh
base64 -w0 code-signing.pfx > code-signing.pfx.b64
gh secret set MATHTYPE_RS_SIGN_PFX_B64 < code-signing.pfx.b64
gh secret set MATHTYPE_RS_SIGN_PFX_PASSWORD
```

脚本把解码后的 PFX 写到 `RUNNER_TEMP` 下随机命名的文件，用 `Import-PfxCertificate` 导入 `Cert:\CurrentUser\My`，以证书指纹执行 `signtool sign /sha1 <指纹> /fd SHA256 /tr http://timestamp.digicert.com /td SHA256`。时间戳服务默认 `http://timestamp.digicert.com`，可用环境变量 `MATHTYPE_RS_SIGN_TIMESTAMP_URL` 覆盖，工作流从同名仓库变量传入。签名结束后在 `finally` 里删除导入的证书与临时 PFX。

只有标签构建（`GITHUB_REF` 以 `refs/tags/v` 开头）会拿到签名密钥。密钥齐全时脚本签名并校验，缺少任一密钥时记录 `skipped` 后继续出包。仓库变量 `SIGN_WINDOWS=required` 或显式设置 `MATHTYPE_RS_REQUIRE_SIGNING=true` 时，缺密钥会让脚本在创建 `release-out` 之前失败。PR 检查、`main` 推送与在分支上的手动派发不传签名密钥。不要用自签名证书冒充发布签名。

每个签名步骤后立即对文件执行 `signtool verify /pa /all /v`，退出码非 0 即失败。zip 解压冒烟与安装冒烟再对副本执行同一校验。`signtool sign`、`signtool verify` 的输出与 `Get-AuthenticodeSignature` 摘要写到 `RUNNER_TEMP\mathtype-rs-signatures\`，由两个 Windows 作业分别以 `windows-x64-signatures` 与 `windows-arm64-signatures` 名称单独上传，不进入 `release-out`。

发布说明由 `docs/releases/<标签>.md` 提供，签名状态写在该文件里。`publish.sh` 不再追加签名段落，`release` 作业也不再传 `MATHTYPE_RS_SIGNED`。写法见 `docs/releases/README.md`。

验收在 Windows 上对每个架构包的四类文件执行：

```powershell
Get-AuthenticodeSignature .\mathtype-rs-<版本>-windows-<架构>-setup.exe |
  Format-List Status, StatusMessage, SignerCertificate
signtool verify /pa /all /v .\mathtype-rs-<版本>-windows-<架构>-setup.exe
```

`Status` 应为 `Valid`，签名者是证书主题。自签名证书演练可以在 Windows 运行器或开发机上跑通整条链路：用 `New-SelfSignedCertificate -Type CodeSigningCert` 生成证书，把同一证书导入 `Cert:\CurrentUser\Root` 供 `/pa` 信任，导出 PFX 后按上面的方式设置两个环境变量与 `MATHTYPE_RS_REQUIRE_SIGNING=true`，再运行 `package-windows.ps1`。完整命令见 `docs/testing.md` 的 Windows 发布签名一节。演练产物只用于验证脚本，不能发布。

## 缓存

本地复合动作 `.github/actions/cargo-cache` 统一管理 Cargo 注册表缓存与第三方依赖编译缓存：

- 注册表缓存：按操作系统以 `cargo-registry-<os>-<Cargo.lock哈希>` 缓存 `~/.cargo/registry/index`、`~/.cargo/registry/cache`、`~/.cargo/git/db`，同平台的编译作业及 `Publish Crates` 工作流共享。
- 编译产物缓存：按运行环境、工具链版本、构建配置隔离 `target` 缓存键（`cargo-target-<标识>-<Cargo.lock哈希>`）。Linux 宿主的 `test`、`test-addin-python` 共享 `ubuntu-24.04-1.99.1-dev` 缓存，`clippy` 使用 `ubuntu-24.04-1.99.1-clippy` 缓存，两者互设回退匹配前缀以复用过程宏与构建脚本产物。`wasm-size` 使用 `ubuntu-24.04-1.99.1-wasm` 缓存，回退到 `dev` 缓存复用过程宏产物。`build-linux` 使用 `debian-12-bookworm-1.99.1-release` 缓存，`build-linux-arm64` 使用 `debian-12-bookworm-arm64-1.99.1-release` 缓存，两者不与宿主混用二进制产物。Windows 的 `check-windows` 使用 `windows-1.99.1-check` 缓存，`build-windows` 使用 `windows-1.99.1-release-crt-static` 缓存，`build-windows-arm64` 使用 `windows-arm-1.99.1-release-crt-static` 缓存。

`target` 缓存会让 cargo 按文件修改时间把内容已变的工作区包误判为未过期，下游链接旧 `rlib` 时报缺字段或缺方法（#197、#204）。因此每次恢复缓存后，Linux 运行 `ci/clean-workspace-target.sh`（两个 Linux 打包作业都在容器内运行），Windows 运行 `ci/clean-workspace-target.ps1`，按 `cargo tree --workspace --depth 0 --prefix none` 列出的全部工作区包执行 `cargo clean`、`cargo clean --release` 与 `cargo clean --target wasm32-unknown-unknown --profile wasm-size`，删掉工作区自身产物，只保留第三方依赖。`build-windows-arm64` 在同一个 `target` 目录里构建 ARM64 与 x64，作业变量 `MATHTYPE_RS_CLEAN_TARGETS` 列出两个三元组，清理脚本对每个三元组分别执行。当主缓存键未精确命中需要保存新缓存时，构建结束后再执行一次清理，避免工作区产物写入缓存归档。

## 视觉验证

面板字形对照图与间距样张需要正版 Times New Roman、Arial、Courier New、Symbol、MT Extra、宋体。这些字体不能随仓库分发，GitHub 托管的运行器上没有，因此这两项不在工作流里跑，改在装有字体的机器上手工执行：

```sh
cargo run -q -p mathtype-rs -- palette-sheet target/visual
cargo run -q -p mathtype-rs -- spacing-sheet target/visual-spacing
```

`ci/Dockerfile` 仍可用于本地或自托管环境：把字体放进被忽略的 `ci/fonts/`，构建镜像后在其中运行上面两条命令。字体文件与来源见 `ci/fonts/README.md`。

## 本地 CI 镜像

```sh
docker build --platform linux/amd64 -f ci/Dockerfile -t mathtype-ci:libreoffice-26.8.3-fonts .
```

镜像基于 `rust:1.99.1`，预装 `clippy`、`rustfmt`、LibreOffice 26.8.3 系列包，并把 `ci/fonts/` 里的字体装进 `/usr/share/fonts/truetype/mathtype/`。`ci/fonts/` 只提交说明，字体文件被 `.gitignore` 排除。镜像构建末尾用 `fc-match` 逐项核对字体路径，缺文件时构建失败。

## 内嵌字体

发布包可以带上 MathType 的五个 Euclid 字母面。`mt-render` 开启 `euclid-fonts` 特性（由 `mathtype-rs` 同名特性透传）时，在编译期通过 `include_bytes!` 读取 `crates/mt-render/assets/fonts/mathtype/` 下的五个文件：`eumat1.ttf`、`eumat1b.ttf`、`eumat2.ttf`、`eufrak.ttf`、`eufrakb.ttf`。没有字体文件时按无内嵌方式构建，源码与 crate 源码包均不含字体。

五个 `.ttf` 保存在私有仓库 `ouyangjiahong26/mathtype-rs-euclid-fonts`。仓库只存字体、`SHA256SUMS`、`NOTICE` 与 MathType EULA 原文，保持私有，不挂 Release 附件。公共仓库用只读 SSH 部署密钥检出该仓库，密钥存为仓库密钥 `MATHTYPE_FONTS_DEPLOY_KEY`。

五个 `build-*` 作业与 `test` 调用本地复合动作 `.github/actions/prepare-fonts`。动作把私有仓库检出到 `.mathtype-fonts`，再由 `ci/prepare-fonts.sh` 核验并复制字体：

- 每次运行先删掉目标目录（默认 `crates/mt-render/assets/fonts/mathtype/`）里的五个 `.ttf`，保留 `NOTICE` 等已入库文件，防止残留字体触发不完整的特性构建。
- 字体源目录为空（例如外部复刻仓库发起的拉取请求没有部署密钥）时，打印提示并以退出码 0 放行，打包脚本按无内嵌字体方式构建，拉取请求检查正常通过。标签发布给动作传 `required: true`，缺少部署密钥或字体直接失败，不会产出无内嵌字体的发布包。
- 源目录非空时，脚本核对五个 `.ttf` 是普通文件，体积不低于 64 B，文件头符合 TrueType 或 OpenType `sfnt` 魔数，SHA-256 与 `ci/fonts.sha256` 一致。全部通过后才写入目标目录，任一不符立即报错退出。
- `test` 作业通过动作的 `dest` 输入把同一批文件写到仓库根的 `assets/fonts/mathtype/`，`mt-render` 读取该目录的五个 Euclid 字母面断言在 CI 生效。`Symbol`、`Fences` 断言走 `FaceMetrics::load()`，需要 `MATHTYPE_RS_FONT_DIR` 与私有仓库里没有的 `symbol.ttf`、`fences.ttf`，在 CI 里仍按缺字体跳过。
- 仓库变量 `EMBED_EUCLID_FONTS` 设为 `false` 时，三个准备字体的步骤跳过，打包脚本按无内嵌字体构建。它用于临时停用内嵌。

更新字体时，替换私有仓库里的五个文件并重新生成它的 `SHA256SUMS`，再同步更新公共仓库的 `ci/fonts.sha256`。公共仓库的清单是 CI 核对的权威副本，私有仓库的 `SHA256SUMS` 用于人工核对。

初始化或轮换部署密钥：

```sh
ssh-keygen -t ed25519 -N '' -C 'mathtype-rs CI read-only' -f /tmp/mathtype-fonts
gh repo deploy-key add /tmp/mathtype-fonts.pub \
  --repo ouyangjiahong26/mathtype-rs-euclid-fonts \
  --title 'mathtype-rs CI read-only'
gh secret set MATHTYPE_FONTS_DEPLOY_KEY --repo ouyangjiahong26/mathtype-rs < /tmp/mathtype-fonts
rm -f /tmp/mathtype-fonts /tmp/mathtype-fonts.pub
```

`ci/release/package-linux.sh`、`ci/release/package-windows.ps1` 与 `ci/release/package-macos.sh` 在目标目录下检测到任意 Euclid 字体文件时，再次核对全部五个文件齐全且非空，随后传入 `--features euclid-fonts` 构建，并用 `mathtype-rs --font-report` 逐个断言五个字母面既来自可执行文件内嵌（`source: embedded in the executable`），又是 MathType 使用的字面（`status: the face MathType draws this slot with`），任一面不符时打包失败。

## 发布

推送 `vMAJOR.MINOR.PATCH` 标签触发发布。`validate-release` 运行 `ci/release/validate.sh`，核对标签格式、根 `Cargo.toml` 的工作区版本、`[workspace.dependencies]` 内全部 `mt-*` 版本、`CHANGELOG.md` 对应版本的非空小节，以及 `docs/releases/<标签>.md` 存在且非空。五个打包作业异常退出时自动清理临时目录与未完成自检的压缩包，构件上传均开启 `overwrite: true`。两个 Windows 作业另把签名报告作为 `windows-x64-signatures` 与 `windows-arm64-signatures` 构件上传，报告不进入 `release-out`。`release` 作业清空 `release-out/` 后按名称下载 `linux-amd64`、`linux-arm64`、`windows-x64`、`windows-arm64`、`macos-arm64` 五个构件，运行 `ci/release/publish.sh`：

- 清理 `release-out/` 下的旧衍生文件与打包临时目录，核对目录内只有与标签版本一致且非空的九个产物，即 Linux amd64 与 arm64 的 `.tar.gz` 与 `.deb`、Windows x64 与 arm64 的 `.zip` 与安装包、macOS Apple Silicon 的 `.tar.gz`，生成覆盖九者的 `SHA256SUMS` 并自检。
- 要求 `docs/releases/<标签>.md` 存在且非空，并按 `docs/releases/README.md` 编写。`publish.sh` 只把它复制成 `release-notes.md`，缺少文件时直接失败。
- Release 尚不存在时，用单条 `gh release create --verify-tag` 原子化创建 Release 并一并上传 `SHA256SUMS` 与九个产物。
- 重跑同一标签且 Release 已存在（含草稿状态）时，用 `gh release upload --clobber` 覆盖同名附件，删除不属于上述十项的多余旧附件，再用 `gh release edit --draft=false` 更新标题与说明正文。
- 末尾读回核验 Release 已处于非草稿公开状态，且线上附件集合精确等于上述十项、大小均大于 0。

设 `RELEASE_DRY_RUN=1`（或传入 `--dry-run`）时只生成本地文件，不调用 `gh`。本地试跑示例：

```sh
GITHUB_REF_NAME=v0.8.0 RELEASE_DRY_RUN=1 bash ci/release/publish.sh
```

发布说明必须已写好，试跑会直接读取 `docs/releases/<标签>.md`：

```sh
GITHUB_REF_NAME=v1.1.0 RELEASE_DRY_RUN=1 bash ci/release/publish.sh
```

需要撤回某个标签的 GitHub Release（删除 Release 但保留 Git 标签）时，传入 `--rollback`（或设 `RELEASE_ROLLBACK=1`，Release 不存在时幂等退出 0，可加 `--dry-run` 预览）：

```sh
GH_TOKEN=<令牌> bash ci/release/publish.sh --tag v0.8.0 --rollback
```

## Windows 宿主冒烟门禁

GitHub 托管的 Windows 运行器没有 Word、WPS、LibreOffice 授权，`check-windows` 只编译并运行单元测试，两个 Windows 打包作业的安装冒烟用注册表与目录模拟宿主。安装到编辑的真实验收在干净的 Windows 虚拟机上由人执行，产物必须来自同一次标签 CI 运行。x64 与 arm64 各跑一次，ARM64 虚拟机装 ARM64 Office 与 WPS。

流程如下：

1. 推送 `vMAJOR.MINOR.PATCH` 标签，等 CI 全部作业通过，`build-windows` 上传 `windows-x64` 构件，`build-windows-arm64` 上传 `windows-arm64` 构件。
2. 从该运行下载对应架构的 `mathtype-rs-<版本>-windows-<架构>-setup.exe` 与 `mathtype-rs-<版本>-windows-<架构>.zip`，记下运行 URL。
3. 从干净快照启动虚拟机，装好管理员账户、Word、WPS。x64 用 x64 虚拟机，arm64 用 Windows 11 ARM64 虚拟机并安装 ARM64 Office 与 WPS。需要验证 LibreOffice 时再装 LibreOffice。
4. 按 `docs/releases/RELEASE_CHECKLIST.md` 运行 `ci/smoke-windows.ps1`，保存证据目录。
5. 在 Linux 上运行 `ci/release/check-smoke-evidence.sh --arch <架构>` 校验证据。
6. `release` 环境已配置必需审批人（仓库所有者）。在 GitHub 的环境中批准该标签的 `release` 作业，审批说明附上两份证据目录、各自的 `manifest.json` 摘要与 `check-smoke-evidence.sh` 的输出。作业在批准前不会创建或更新 Release。

`ci/smoke-windows.ps1` 不构建任何东西，只用传入的安装包与 zip。参数为 `-Setup`、`-Zip`、`-Architecture`、`-RepoRoot`、`-EvidenceRoot`、`-Tag`、`-CiRunUrl`、`-SourceCommit`、`-Operator`、`-InstallDir`、`-PlanOnly`。`-Architecture` 省略时取本机架构，产物文件名与清单里的机器架构都必须与它一致。预检要求管理员权限、64 位 Windows、本机架构与请求一致、检测到 Word、WPS、没有既有 mathtype-rs 安装、没有运行中的 Word、WPS、编辑器、对象服务器进程，且 8760 端口空闲。缺项时不进入任何阶段，仍写出 `manifest.json`、`logs/preflight.log`，`overall` 为 `FAIL`。

阶段依次为 `install-full`、`word-smoke`、`ole-smoke`、`wps-smoke`、`uninstall-reinstall`、`portable-zip`。`word-smoke` 与 `ole-smoke` 调用仓库里的 `verify.ps1 -Installed`，不重新构建也不重新注册。`uninstall-reinstall` 先卸载并核对全部注册已清除，再完整安装一次。`portable-zip` 先移除安装版，再解压 zip 并运行其中的 `install.ps1`，核对注册指向解压目录后运行 `install.ps1 -Uninstall`。

证据目录结构：

```text
<EvidenceRoot>/
  manifest.json
  logs/           各阶段转录、Inno Setup 日志、install-log、bridge 日志
  screenshots/    WPS 首次启用与编辑截图，OLE 阶段的 WPS 窗口截图
```

`manifest.json` 记录版本、标签、源码提交、CI 运行 URL、安装包、zip 的 SHA256、机器名、Windows 版本、机器架构、Word、WPS 版本、六个阶段的状态、人工标记、操作者、每个阶段的日志、截图及各自 SHA256。阶段全部 `PASS` 且预检通过时 `overall` 才为 `PASS`。

WPS 个人版要求首次在界面里确认加载项。`wps-smoke` 阶段带 `-ManualConfirm`，启动 WPS 后提示操作者确认加载项、插入公式并双击编辑，确认后回车，脚本再等待转换桥日志里的健康探针并截图。该阶段在清单里标记 `manual=true`，并记录 `manual_confirmed_by`。没有截图或探针时阶段失败。

LibreOffice 的 `.oxt` 不在脚本化阶段里安装。脚本设置 `MATHTYPE_RS_TEST_SKIP_HOSTS=libreoffice`，避免虚拟机上已有的 LibreOffice 改变其他阶段的结果。安装后的扩展启用、插入、编辑按检查单的 LibreOffice 一节手工验证。Linux CI 的 UNO 测试只覆盖源码树里的扩展，不等于 Windows 安装后的验收。

脚本化阶段不需要 self-hosted runner。`release` 作业绑定仓库的 `release` 环境，该环境已配置必需审批人（仓库所有者），标签 CI 的发布在人工批准前暂停。

## crates.io 发布

14 个库 crate 按依赖拓扑顺序发布：

`mt-core`、`mt-tex`、`mt-mtef`、`mt-omml`、`mt-docx`、`mt-layout`、`mt-mathml`、`mt-render`、`mt-style-preset`、`mt-batch`、`mt-numbering`、`mt-docx-layout`、`mt-edit`、`mt-html`。

三个应用 crate（`mathtype-rs`、`mathtype-ole-server`、`mathtype-word-addin`）不发 crates.io。

每轮发布在标签工作流全部通过且 GitHub Release 就绪后，通过 `.github/workflows/publish-crates.yml`（`Publish Crates` 工作流）手动触发，底层调用 `ci/release/publish-crates.sh`：

1. 在 GitHub Actions 页面选择 `Publish Crates`，填入目标标签 `tag`（如 `v0.8.0`），`action` 保持默认的 `publish`。仅需验证打包时可勾选 `dry_run`。
2. 第一阶段 `preflight` 作业检出精确标签提交 `refs/tags/<tag>`，运行 `ci/release/validate.sh` 与 `publish-crates.sh --dry-run --verify-tag-head --check-github-release --tag <tag>`。脚本核对 14 个库 crate 清单与拓扑依赖无逆序、工作树干净且 `HEAD` 精确指向该标签提交、`crates/mt-render/assets/fonts/mathtype/` 不含私有字体、对应 GitHub Release 已公开且九个附件齐全，随后查询 `https://index.crates.io` 稀疏索引筛出未发布包，单条命令联合传入全部待发 `-p <crate>` 执行 `cargo publish --dry-run --locked` 完成打包与编译预检。
3. 当 `dry_run` 为 `false` 时进入第二阶段 `publish` 作业。该作业绑定 `crates-io` 环境，管理员在该环境配置审批人后，人工环节收敛为预检通过后的单次点击确认。确认后作业使用 `CARGO_REGISTRY_TOKEN` 密钥执行正式发布。

重跑幂等与断点续发：`publish-crates.sh` 在发布每个包前查询 `https://index.crates.io` 稀疏索引，已存在且未撤回的版本直接跳过并记录日志，仅对未发布的包执行 `cargo publish --locked -p <crate>`，随后轮询稀疏索引（默认间隔 5 s，最多 12 次）确认新版本生效再继续下一个包。中途因网络波动在第 N 个包中断时，重跑同一工作流即可跳过前序已发布包从断点续发。全部发布完成后脚本逐一读回核对 14 个库 crate 的线上状态均为 `published`。

本地预检可在检出标签提交后运行：

```sh
git switch --detach v0.8.0
bash ci/release/publish-crates.sh --dry-run --verify-tag-head --tag v0.8.0
```

## crates.io yank

已发布版本携带破坏性接口变化或无法正常编译时，对该版本执行 yank：

- 工作流方式：手动触发 `Publish Crates` 工作流，填入目标 `tag`，将 `action` 选为 `yank`，在 `crates` 填入逗号分隔的受影响包名（留空表示全部 14 个库 crate）。可先勾选 `dry_run` 预览撤回顺序，确认无误后不勾选 `dry_run` 运行。若 `crates-io` 环境配置了审批人，再在环境里点击确认。
- 本地命令行方式：检出对应标签提交并配置 `CARGO_REGISTRY_TOKEN` 后运行：

```sh
bash ci/release/publish-crates.sh --yank --verify-tag-head --tag v0.8.0
```

仅撤回部分包时加 `--crates mt-edit,mt-html`，预览撤回计划加 `--dry-run`。脚本按逆向拓扑顺序（从上层 `mt-html` 到底层 `mt-core`）依次执行 `cargo yank --version <版本> <crate>`，轮询稀疏索引确认状态变为 `yanked`，已撤回或未发布的包自动幂等跳过。

yank 只影响新的依赖解析，已有 `Cargo.lock` 锁定的版本不变。crates.io 不允许重复上传已撤回的版本号（发布脚本检测到目标版本处于 `yanked` 状态会报错终止），修复后需递增补丁版本号并打新标签发布。

## 仓库设置

`main` 只允许 squash 合并，合并后删除源分支，拉取请求分支落后时提示更新。分支规则定义在 `.github/rulesets/main.json`，要求拉取请求、一个批准、线性历史、会话解决、十个必需检查（`fmt`、`clippy`、`test`、`test-addin-python`、`check-windows`、`build-linux`、`build-linux-arm64`、`build-windows`、`build-windows-arm64`、`build-macos`）。规则文件已列出十个检查，线上规则集在包含 `build-macos` 作业的改动合入 `main` 后再按 `docs/agents/issue-tracker.md` 的命令同步。`semver` 与 `wasm-size` 作业写同名提交状态，但尚未加入规则集的必需检查。

管理员另在仓库设置发布配置。仓库密钥 `MATHTYPE_FONTS_DEPLOY_KEY` 存放私有字体仓库的只读 SSH 部署密钥，供发布包内嵌字体。仓库密钥 `MATHTYPE_RS_SIGN_PFX_B64` 与 `MATHTYPE_RS_SIGN_PFX_PASSWORD` 存放 Windows 代码签名证书与密码。仓库密钥 `CARGO_REGISTRY_TOKEN` 供 `Publish Crates` 工作流使用。`crates-io` 环境当前没有配置必需审批人。`release` 环境已配置仓库所有者作为必需审批人，标签 CI 的 `release` 作业在批准后执行。`Publish Crates` 的 `publish` 作业在 `crates-io` 环境配置审批人后同样在批准后执行。
