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

## 外部依赖

测试包含与 LibreOffice 的交叉验证：`mt-docx`、`mt-html` 把生成的文档交给 `soffice` 打开并回读，`mt-render` 的 EMF 输出同样用它校验。跑完整测试需要 `soffice`，Debian 与 Ubuntu 上装 `libreoffice-writer`、`libreoffice-draw`、`libreoffice-math`。

`apps/word-addin`（`mathtype-word-addin`）在 CI 的 `check-windows` 作业里编译、静态检查并运行测试。`apps/ole-server`（`mathtype-ole-server`）的 Windows 专有目标不在 `check-windows` 里，改动它时要在本地用 Windows 工具链补跑。

## 宿主加载项测试

`apps/libreoffice-addin` 的测试用 python3 的 unittest 发现器跑：

```bash
PYTHONPATH=apps/libreoffice-addin/extension/pythonpath python3 -m unittest discover -s apps/libreoffice-addin/tests -p "test_*.py"
```

纯逻辑测试（桥客户端、命令编排、MathML 归一化、打包）只要 python3 就能跑。UNO 测试（胶水、保真度、入口脚本）另需 `soffice`、`python3-uno`、`libreoffice-script-provider-python`，缺哪个就显式跳过哪一类。保真度测试还需要 `mathtype-rs` 二进制，测试会先用 cargo 构建它。CI 的 `test-addin-python` 作业通过共享 APT 缓存安装上述五个包并构建 `mathtype-rs` 后运行全部测试。在本地 CI 镜像等容器里以 root 运行时，两项 unopkg 注册测试借 `nobody` 执行，因为 `unopkg` 拒绝以 root 装进用户配置目录。

## Windows 发布签名

`ci/release/package-windows.ps1` 在配置签名证书时对 `mathtype-rs.exe`、`mathtype-rs-word-addin.dll`、`mathtype-rs-ole-server.exe` 与安装包做 Authenticode 签名，签名后立即执行 `signtool verify /pa /all /v`。没有证书时按未签名出包，仓库变量 `SIGN_WINDOWS=required` 时才要求标签构建必须签名。证书密钥、时间戳服务与未签名回退见 `ci/README.md`。

在 Windows 上验收发布产物：

```powershell
Get-AuthenticodeSignature .\mathtype-rs-<版本>-windows-x64-setup.exe |
  Format-List Status, StatusMessage, SignerCertificate
signtool verify /pa /all /v .\mathtype-rs-<版本>-windows-x64-setup.exe
```

四个产物的 `Status` 都应为 `Valid`。`signtool verify` 退出码非 0 表示签名缺失、证书链不受信任或文件被改动。CI 的签名报告在 `windows-signatures` 构件里。已签名构建包含 `summary.txt`、`signtool-sign.log`、`signtool-verify.log` 与 `authenticode.txt`，未签名构建只有 `summary.txt`。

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
