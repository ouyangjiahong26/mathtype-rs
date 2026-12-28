# 验证

提交前跑三条命令，CI 在 Linux 运行器上跑同一套，警告即失败：

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
```

单个 crate 自带测试，可以只跑它：

```bash
cargo test -p mt-core
```

`mt-docx` 的只读索引可以在关闭默认特性时单独构建，`clippy` 作业会跑这一项。这个配置的依赖只剩 `mt-core` 与 `quick-xml`，不编译 `zip`、`cfb`、`mt-mtef` 与 `mt-omml`。编译通过只说明能构建，作业另外查依赖树，出现这几个包即失败：

```bash
cargo check -p mt-docx --no-default-features
cargo tree -p mt-docx --no-default-features -e normal
```

`mt-numbering` 的片段 API 也可以在关闭默认特性时单独构建，`clippy` 作业会跑这一项。默认开启的 `editor` 特性提供使用 `mt-docx` 与 `mt-omml` 的文档级入口，关闭后依赖只剩 `mt-core` 与 `quick-xml`，不编译 `mt-docx`、`mt-omml`、`mt-mtef`、`cfb` 与 `zip`。作业另外查依赖树，出现这些包即失败：

```bash
cargo check -p mt-numbering --no-default-features
cargo test -p mt-numbering --no-default-features --lib
cargo tree -p mt-numbering --no-default-features -e normal
```

`mt-omml` 的 `tests/host_roundtrip.rs` 是持有编辑器的宿主替换并回写公式对象的往返测试，对应 ADR 0021。它只用 `mt-mtef` 与 `mt-omml`，文档表示为部件名到字节的映射，不打开容器，断言未触及的部件逐字节不变、对象结构与预览关系正确。`clippy` 作业查 `mt-omml` 含开发依赖的依赖树，出现 `mt-docx` 或 `zip` 即失败：

```bash
cargo test -p mt-omml --test host_roundtrip
cargo tree -p mt-omml -e normal,dev
```

## 公开 API 检查

`semver` 作业用 `cargo-semver-checks` 检查 14 个库 crate 的公开 API，按各 crate 在 crates.io 上的最近发布版本比对。1.1.0 发布前这个版本是 0.9.0；1.0.0 只发布过 GitHub Release 与标签，从未进入 crates.io，不能作为注册表基线。本地运行同一项检查：

```bash
cargo install cargo-semver-checks --locked
cargo semver-checks --baseline-version 0.9.0 \
  -p mt-core -p mt-tex -p mt-mtef -p mt-omml -p mt-docx -p mt-layout \
  -p mt-mathml -p mt-render -p mt-style-preset -p mt-batch -p mt-numbering \
  -p mt-docx-layout -p mt-edit -p mt-html
```

从 1.1.0 起公开 API 冻结，后续版本只允许可加性变化。接口的破坏性改动进 2.0.0，同时把基线改到当时 crates.io 上的最近版本。规则与迁移说明见 `docs/adr/0014-public-api-freeze-at-1.1.md` 与 `docs/migrations/v0.9-to-1.1.md`。

## wasm32 目标与体积

浏览器构建只用得到部分库 crate。下面测的 `mt-core`、`mt-omml`、`mt-mtef`、`mt-docx`、`mt-render` 都能构建到 `wasm32-unknown-unknown`，不需要系统库：

```bash
rustup target add wasm32-unknown-unknown
cargo build -p mt-docx --release --target wasm32-unknown-unknown
cargo build -p mt-render --release --target wasm32-unknown-unknown
```

需要具体数字时运行体积测量。脚本按 crate 各建一个 cdylib 探针，用工作区 `Cargo.toml` 的 `wasm-size` 构建配置（`opt-level = "s"`、`lto = true`、`panic = "abort"`、`codegen-units = 1`、`strip = "symbols"`）分别构建到 wasm32，再读产物字节数。探针从不运行，数字只是链接体积，不含 wasm-opt、gzip 与 brotli：

```bash
bash ci/wasm-size.sh
```

不带特性构建的空 cdylib 是基线，每行的增量相对它计算。下表在 `cc46c29` 的 crate 代码上测得（Rust 1.99.1），改动库 crate 后重新运行即可刷新：

| 探针 | 字节 | 相对空探针 |
| --- | --- | --- |
| 空 cdylib | 68 | - |
| `mt-core` | 15 645 | 15 577 |
| `mt-omml` | 58 341 | 58 273 |
| `mt-mtef` | 413 302 | 413 234 |
| `mt-docx` | 577 835 | 577 767 |
| `mt-render` | 1 091 468 | 1 091 400 |

`mt-docx` 相对仅 `mt-core` 的增量是 562 190 字节。除 `mt-docx` 外的探针都带上各自的依赖：`mt-omml` 与 `mt-mtef` 含 `mt-core`，`mt-mtef` 的大头是 `cfb` 与 `uuid`，`mt-render` 含 `mt-layout`、`ttf-parser` 与 `png`。宿主组合使用几个 crate 时把对应几行相加，再扣掉重复计入的 `mt-core`。

rlib 字节数不能代替这些数字。release 配置开了 thin LTO，rlib 里存的是 LLVM bitcode，同一提交上 `libmt_docx.rlib` 是 1 347 788 字节，而链接产物只有 577 835 字节。

`mt-render` 在 wasm32 下有一条 `matches_face` 未使用的警告，不影响测量与产物。CI 的 `wasm-size` 作业跑同一条命令，按 `ci/wasm-size-budget.txt` 的上限判定，超出时作业失败并在提交状态上可见。上限取初测值加 5%，向上取整到 1 KiB。该状态不在规则集的九个必需检查里，与 `semver` 相同。

## 外部依赖

测试包含与 LibreOffice 的交叉验证：`mt-docx`、`mt-html` 把生成的文档交给 `soffice` 打开并回读，`mt-render` 的 EMF 输出同样用它校验。跑完整测试需要 `soffice`，Debian 与 Ubuntu 上装 `libreoffice-writer`、`libreoffice-draw`、`libreoffice-math`。

`apps/word-addin`（`mathtype-word-addin`）在 CI 的 `check-windows` 作业里编译、静态检查并运行测试。`apps/ole-server`（`mathtype-ole-server`）的 Windows 专有目标不在 `check-windows` 里，改动它时要在本地用 Windows 工具链补跑。

## 宿主加载项测试

`apps/libreoffice-addin` 的测试用 python3 的 unittest 发现器跑：

```bash
PYTHONPATH=apps/libreoffice-addin/extension/pythonpath python3 -m unittest discover -s apps/libreoffice-addin/tests -p "test_*.py"
```

`apps/wps-addin` 的静态服务测试用同一套发现器：

```bash
python3 -m unittest discover -s apps/wps-addin -p "test_*.py"
```

它起一个回环服务，断言加载项资源在根路径与版本前缀下都带 `Cache-Control: no-store`，并检查脚本的 `Content-Type`、缺失文件与目录外文件的响应。不需要 WPS 或图形界面。

纯逻辑测试（桥客户端、命令编排、MathML 归一化、打包）只要 python3 就能跑。UNO 测试（胶水、保真度、入口脚本）另需 `soffice`、`python3-uno`、`libreoffice-script-provider-python`，缺哪个就显式跳过哪一类。保真度测试还需要 `mathtype-rs` 二进制，测试会先用 cargo 构建它。CI 的 `test-addin-python` 作业通过共享 APT 缓存安装上述五个包并构建 `mathtype-rs` 后运行全部测试。在本地 CI 镜像等容器里以 root 运行时，两项 unopkg 注册测试借 `nobody` 执行，因为 `unopkg` 拒绝以 root 装进用户配置目录。

界面文字的语言资源各有一条测试核对中文与英文两套逐条对应：编辑器与 Word 加载项在 `cargo test -p mathtype-rs` 与 `cargo test -p mathtype-word-addin` 的 `both_languages_carry_the_same_entries`，Word 加载项另用 `both_languages_carry_the_same_ribbon` 比较两份功能区文件，WPS 在 `node --test apps/wps-addin/main.test.js`，LibreOffice 在 `test_i18n.py`。`test_command_surface_parity.py` 按语言核对三个加载项的分组与命令名一致。

## Windows 发布签名

`ci/release/package-windows.ps1` 在配置签名证书时对 `mathtype-rs.exe`、`mathtype-rs-word-addin.dll`、`mathtype-rs-ole-server.exe` 与安装包做 Authenticode 签名，签名后立即执行 `signtool verify /pa /all /v`。没有证书时按未签名出包，仓库变量 `SIGN_WINDOWS=required` 时才要求标签构建必须签名。证书密钥、时间戳服务与未签名回退见 `ci/README.md`。

在 Windows 上验收发布产物：

```powershell
Get-AuthenticodeSignature .\mathtype-rs-<版本>-windows-<架构>-setup.exe |
  Format-List Status, StatusMessage, SignerCertificate
signtool verify /pa /all /v .\mathtype-rs-<版本>-windows-<架构>-setup.exe
```

每个架构包四个文件（编辑器、Word 加载项、OLE 对象服务器与安装包）的 `Status` 都应为 `Valid`。`signtool verify` 退出码非 0 表示签名缺失、证书链不受信任或文件被改动。CI 的签名报告在 `windows-x64-signatures` 与 `windows-arm64-signatures` 构件里。已签名构建包含 `summary.txt`、`signtool-sign.log`、`signtool-verify.log` 与 `authenticode.txt`，未签名构建只有 `summary.txt`。

自签名证书只用于在 Windows 运行器或开发机上演练脚本。证书导入 `Cert:\CurrentUser\Root` 后 `/pa` 校验才会通过，演练产物不能发布。演练需要能访问时间戳服务：

```powershell
$cert = New-SelfSignedCertificate -Type CodeSigningCert -KeyExportPolicy Exportable `
  -Subject 'CN=mathtype-rs signing test' -CertStoreLocation Cert:\CurrentUser\My
Export-Certificate -Cert $cert -FilePath .\test-signing.cer | Out-Null
Import-Certificate -FilePath .\test-signing.cer -CertStoreLocation Cert:\CurrentUser\Root | Out-Null
$password = ConvertTo-SecureString 'test-only' -AsPlainText -Force
Export-PfxCertificate -Cert $cert -FilePath .\test-signing.pfx -Password $password | Out-Null
$env:MATHTYPE_RS_SIGN_PFX_B64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes('.\test-signing.pfx'))
$env:MATHTYPE_RS_SIGN_PFX_PASSWORD = 'test-only'
$env:MATHTYPE_RS_REQUIRE_SIGNING = 'true'
powershell -NoProfile -ExecutionPolicy Bypass -File ci/release/package-windows.ps1
Remove-Item "Cert:\CurrentUser\Root\$($cert.Thumbprint)" -ErrorAction SilentlyContinue
Remove-Item "Cert:\CurrentUser\My\$($cert.Thumbprint)" -ErrorAction SilentlyContinue
Remove-Item .\test-signing.pfx, .\test-signing.cer -ErrorAction SilentlyContinue
```

演练跑完检查 `$env:TEMP\mathtype-rs-signatures\summary.txt` 的状态为 `signed`，再把 `MATHTYPE_RS_REQUIRE_SIGNING` 改为 `false` 验证跳过签名的分支。CI 运行器上该目录是 `RUNNER_TEMP` 下的 `mathtype-rs-signatures`。

## 一行命令安装冒烟

`installer/windows/install-mathtype-rs.ps1` 是 Windows 的命令行安装入口。它从 `releases/latest` 的跳转读出标签，下载 `SHA256SUMS` 与安装包，核对 SHA256 后运行安装包。两个 Windows 打包作业在打包冒烟之后运行 `ci/smoke-install-script.ps1`，对已发布的最新 Release 走一遍用户路径：

1. 传入错误的 `-Sha256`，两种运行方式都要在运行安装包之前停下。按文件运行时，脚本以非零退出码拒绝。把脚本文本经 `[scriptblock]::Create` 运行时，脚本在错误流里报告哈希不符并返回调用方。调用之后写一个标记文件，脚本若在这条路径上调用 `exit`，子进程直接结束，标记就不会出现。两种方式之后机器上都没有安装痕迹。
2. 把脚本文本经 `[scriptblock]::Create` 加上 `-Quiet` 运行，安装最新 Release 并返回调用方，用同一个标记文件判断。
3. 安装目录里的 `mathtype-rs.exe --version` 与脚本输出的版本一致，卸载条目的 `DisplayVersion` 相同，`install-log.txt` 含 `configuration finished`。
4. 注册的卸载器清掉安装目录、卸载条目、桌面快捷方式、开始菜单快捷方式。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File ci\smoke-install-script.ps1
```

通过时最后输出两行，`installed <版本> (<架构>) through the scriptblock form` 与 `PASS: install script smoke against <版本>`。`ci/smoke-install-script.ps1` 的参数：

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `-SkipIfInstalled` | 关闭 | 机器上已装 mathtype-rs 时打印 `skipping` 并以 0 退出，不带时直接失败 |

冒烟需要网络与一个已发布的 Release。机器上已经装有 mathtype-rs 时冒烟默认失败，错误信息列出找到的卸载条目或安装目录。冒烟不替换已有的安装，运行器上出现安装，说明前序步骤没有清理。开发机上要跳过时加 `-SkipIfInstalled`。

冒烟读的是仓库里的脚本文本，内容与 `irm` 取回的发布副本相同，参数经脚本块形式传入。不带参数的 `irm ... | iex` 把参数变量绑定在调用方的作用域里，这条路径不在冒烟范围内，区别写在脚本开头的注释里。运行器不模拟浏览器的下载标记，一行命令安装能否避开 SmartScreen 只能在真实 Windows 上确认，记录项在 `docs/releases/RELEASE_CHECKLIST.md` 里。

## Windows 宿主冒烟门禁

`check-windows` 只在托管运行器上编译并运行单元测试，两个 Windows 打包作业的安装冒烟用注册表与目录模拟宿主，两者都不能证明装完以后能在 Word 或 WPS 里编辑公式。发布前按 `docs/releases/RELEASE_CHECKLIST.md` 在干净 Windows 虚拟机上执行真实宿主验收，x64 与 arm64 各一次，使用同一次标签 CI 运行产出的对应架构安装包与 zip。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File ci\smoke-windows.ps1 -Architecture <x64|arm64> -PlanOnly
powershell -NoProfile -ExecutionPolicy Bypass -File ci\smoke-windows.ps1 `
  -Setup <setup.exe> `
  -Zip <zip> `
  -Architecture <x64|arm64> `
  -RepoRoot <源码目录> `
  -EvidenceRoot <证据目录> `
  -Tag vX.Y.Z `
  -CiRunUrl <运行 URL>
```

`ci/smoke-windows.ps1` 的参数：

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `-Setup` | 无 | 同一次 CI 运行的安装包路径，必填 |
| `-Zip` | 无 | 同一次运行的免安装包路径，必填 |
| `-Architecture` | 本机架构 | `x64` 或 `arm64`，必须与产物文件名和本机架构一致 |
| `-RepoRoot` | 脚本所在目录的上级 | 标签源码检出，用于三个 `verify.ps1` 与源码提交 |
| `-EvidenceRoot` | 无 | 证据目录，必须不存在或为空，必填 |
| `-Tag` | 无 | 发布标签，必须是 `vMAJOR.MINOR.PATCH`，必填 |
| `-CiRunUrl` | `MATHTYPE_SMOKE_CI_RUN_URL` | 产物所属的 GitHub Actions 运行地址 |
| `-SourceCommit` | `git rev-parse HEAD` | 40 位提交 SHA |
| `-Operator` | 当前用户名 | 操作者 |
| `-InstallDir` | 从 `install.json` 读取 | 完整模式安装目录 |
| `-PlanOnly` | 关闭 | 只打印阶段与前提，不安装、不写证据 |

六个阶段的内容与外部资源要求见 `ci/README.md` 的 Windows 宿主冒烟门禁一节。证据目录里的 `manifest.json` 由 `ci/release/check-smoke-evidence.sh` 校验，检查器需要 python3，核对必填字段、机器架构、六个阶段、日志与截图的 SHA256、安装包与 zip 的 SHA256 是否与 `release-out` 同名文件一致：

```bash
bash ci/release/check-smoke-evidence.sh --self-test
bash ci/release/check-smoke-evidence.sh --arch <x64|arm64> \
  --evidence <证据目录> --release-out <产物目录>
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--arch` | `x64` | 证据的架构，必须与清单里的机器架构和产物名一致 |
| `--evidence` | 无 | 证据目录，正式校验必填 |
| `--release-out` | 无 | 安装包与 zip 所在目录，正式校验必填 |
| `--self-test` | 关闭 | 在临时目录运行正反样例，不读仓库文件 |

`test` 作业运行 `--self-test`。真实的 Word、WPS、LibreOffice 验收需要授权、安装与虚拟机快照，GitHub 托管的运行器上不执行。LibreOffice 的 `.oxt` 安装后验证写在检查单里手工执行，Linux CI 的 UNO 测试不能替代。
