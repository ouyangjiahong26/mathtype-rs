# winget 提交

这份文档覆盖把 mathtype-rs 提交到 winget 社区仓库（`microsoft/winget-pkgs`）的步骤，以及每个新版本如何更新清单。安装包怎么构建见 `ci/README.md`，一行命令安装见 README 的安装一节。

## 现状

清单文件在 `installer/windows/winget/` 下，目录结构与 winget 社区仓库的 `manifests/` 一致，提交时整个拷过去。清单规范版本是 1.28.0。每个版本四个文件：

| 文件 | 清单类型 | 内容 |
| --- | --- | --- |
| `cislunarspace.mathtype-rs.yaml` | `version` | 版本号与默认区域 |
| `cislunarspace.mathtype-rs.installer.yaml` | `installer` | 安装包地址、SHA256、作用域、静默开关 |
| `cislunarspace.mathtype-rs.locale.en-US.yaml` | `defaultLocale` | 发布者、名称、许可、英文描述 |
| `cislunarspace.mathtype-rs.locale.zh-CN.yaml` | `locale` | 中文描述 |

winget 社区仓库的验证管线带 SmartScreen 检查，未签名又没有信誉的安装包可能在安装扫描一步被拒，标签是 `Validation-Defender-Error`。安装包做 Authenticode 签名之前，这一项没有保证，被拒就停止提交。

## 字段依据

| 字段 | 取值 | 依据 |
| --- | --- | --- |
| `PackageIdentifier` | `cislunarspace.mathtype-rs` | 发布者名与安装包写入“应用和功能”的发布者一致，后者来自 `installer/windows/mathtype-rs.iss` 的 `AppPublisher` |
| `InstallerType` | `inno` | 安装包由 Inno Setup 生成 |
| `Scope` | `user` 与 `machine` 各一个安装项 | 同一个安装包用 `/CURRENTUSER` 与 `/ALLUSERS` 切换精简模式与完整模式 |
| `InstallerSwitches` | 作用域开关加 `/SILENT` 或 `/VERYSILENT`、`/SUPPRESSMSGBOXES`、`/NORESTART` | 与 `installer/windows/install-mathtype-rs.ps1` 传给安装包的开关相同 |
| `ProductCode` | `{7E2C4B19-8A63-4D52-9C41-3F86B0D5E7A2}_is1` | Inno Setup 的 `AppId` 加 `_is1` 后缀，是卸载条目的注册表键名 |
| `ElevationRequirement` | `machine` 安装项为 `elevatesSelf` | 安装包在完整模式下自行请求提权 |
| `InstallerSha256` | 安装包哈希，大写 | 与 Release 里 `SHA256SUMS` 的对应行一致 |
| `ReleaseDate` | 标签的发布日期 | `gh release view <标签> --json publishedAt` |

## 发布新版本时更新清单

1. 从新 Release 的 `SHA256SUMS` 取 `mathtype-rs-<版本>-windows-x64-setup.exe` 的哈希，转成大写。
2. 把上一版本的目录复制为 `installer/windows/winget/c/cislunarspace/mathtype-rs/<版本>/`，四个文件都更新 `PackageVersion`。安装程序清单改 `InstallerUrl`、`InstallerSha256`、`ReleaseDate`，两个区域清单改 `ReleaseNotesUrl`。
3. Release 里有 `windows-arm64-setup.exe` 的版本，在安装程序清单里增加 `Architecture: arm64` 的 `user` 与 `machine` 两个安装项，带 `MinimumOSVersion: 10.0.22000.0`。ARM64 包要求 Windows 11 ARM64 并支持 x64 模拟，原因见 [ADR 0019](adr/0019-arm64-release-artifacts.md)。
4. 在 Windows 上校验并试装：

```powershell
winget validate --manifest installer\windows\winget\c\cislunarspace\mathtype-rs\<版本>
winget settings --enable LocalManifestFiles
winget install --manifest installer\windows\winget\c\cislunarspace\mathtype-rs\<版本>
```

`winget settings --enable LocalManifestFiles` 需要管理员权限。没有 Windows 时只能按 `microsoft/winget-cli` 仓库 `schemas/JSON/manifests/v1.28.0/` 下的 JSON 规范校验结构，跨文件的字段一致性要自己核对：四个文件的 `PackageIdentifier` 与 `PackageVersion` 相同，目录名等于版本号，`DefaultLocale` 指向的区域文件存在。

## 提交步骤

前提：GitHub 账号、一台装有 winget 的 Windows 机器（本地验证需要）。`microsoft/winget-pkgs` 的规则是一个拉取请求只放一个版本的清单文件，提交要带 `Signed-off-by`，微软的贡献者许可协议由贡献者本人签署，新包由人工审核。

```bash
gh repo fork microsoft/winget-pkgs --clone=false
git clone https://github.com/<你的账号>/winget-pkgs.git
cd winget-pkgs
git switch -c cislunarspace-mathtype-rs-1.1.0
mkdir -p manifests/c/cislunarspace
cp -R <mathtype-rs 源码目录>/installer/windows/winget/c/cislunarspace manifests/c/
git add manifests/c/cislunarspace
git commit -s -m "New package: cislunarspace.mathtype-rs version 1.1.0"
git push -u origin cislunarspace-mathtype-rs-1.1.0
gh pr create --repo microsoft/winget-pkgs \
  --title "New package: cislunarspace.mathtype-rs version 1.1.0" \
  --body-file <正文文件>
```

拉取请求的标题格式是 `New package: <PackageIdentifier> version <版本>`。正文按对方仓库的拉取请求模板填写，保留模板的各个标题并逐项勾选，描述一行写 `cislunarspace.mathtype-rs version 1.1.0`。模板里“关联 issue”一项对清单提交不是必需项。

提交之后：

1. 协议机器人要求签署时，用提交的账号打开它给出的链接完成签署。验证通过不会解除协议未签署造成的合并阻塞。
2. 看验证标签。偶发失败时在拉取请求里评论 `@wingetbot run` 重新验证。
3. 出现 `Validation-Defender-Error` 时不再推进，见现状一节。
4. 验证通过后拉取请求带 `New-Package` 标签，等审核人员审核，周期以天到周计。

## 被拒时的处理

- `Validation-Defender-Error`、`Validation-Virus-Scan-Error`：安装包被安全扫描拦下。可以到微软的安全情报提交页提交安装包申诉，申诉不通过就放弃 winget 渠道。
- `Validation-Domain`、`Validation-Unapproved-URL`：安装包地址的域名与发布者对不上。安装包地址在 `github.com/ouyangjiahong26/mathtype-rs` 下，`PublisherUrl` 与 `PackageUrl` 指向同一仓库或其站点时一般能通过。
- 拼写检查：描述里的新词被标出时，按机器人评论的指引处理，拼写词典的修改要另开一个只改词典的拉取请求。
