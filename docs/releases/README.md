# 发布说明规范

本规范约束 GitHub Release 的正文与仓库里的源文件。所有版本，包括补丁版本，都按本规范写。0.9.0 的发布说明是本规范的样本，见 `docs/releases/v0.9.0.md`。

## 位置与语言

发布说明的源文件是 `docs/releases/<标签>.md`，标签带 `v` 前缀，例如 `v1.2.0.md`。`ci/release/validate.sh` 要求该文件存在且非空，`ci/release/publish.sh` 只把它复制成 Release 正文，不再从 `CHANGELOG.md` 生成，也不再追加安装或签名段落。

正文先中文，后英文。两部分之间用一行 `---` 分隔，英文以 `## English` 开头。英文按同一结构逐段对应中文，不做机器翻译，不省略条目。

## 结构

中文部分依次为：

1. 横幅。
2. 开头段。
3. `## 变更`。
4. `## 安装`，签名状态写在安装一节末尾，内容较多时单列 `## Windows 代码签名`。
5. 英文部分。
6. `## 贡献者 / Contributors`。

英文部分依次为开头段、`## Changes`、`## Installation` 与对应的签名内容。横幅只出现一次，放在中文开头段之前。贡献者表放在全文末尾，中英双语共用一张表。

### 横幅

横幅只放按主题切换的 `<picture>`，不写产品一句话介绍、链接行或重复的标题。`<img>` 带 `width="100%"`，让横幅铺满正文宽度。资源地址指向 `assets/banner.svg` 与 `assets/banner-dark.svg`，查询串写当前版本用于刷新缓存。

### 开头段

开头段是一段面向用户的介绍，说明这一版最值得注意的变化与仍未完成的事项。写用户看到的结果，不写工作区包数量、版本号清单、CI 作业名或发布脚本流程。版本对照、crates.io 状态这类信息放在升级须知。

### 变更

变更按用户能感知的领域分节，例如编辑器、转换桥、加载项与安装、公开 API、发布与 CI、文档。节名中英文一一对应。

每条变更只写一件事，先写改完是什么状态，再写必要的实现事实。每条末尾必须给出对应的 issue、PR 与作者，格式固定：

```markdown
（[issue #111](https://github.com/ouyangjiahong26/mathtype-rs/issues/111)，[PR #122](https://github.com/ouyangjiahong26/mathtype-rs/pull/122)，@ouyangjiahong26）
```

英文条目用英文括号与逗号：

```markdown
(issue [#111](https://github.com/ouyangjiahong26/mathtype-rs/issues/111), PR [#122](https://github.com/ouyangjiahong26/mathtype-rs/pull/122), @ouyangjiahong26)
```

没有对应 issue 时只写 PR。一个条目关联多个 issue 或 PR 时全部列出，用中文顿号或英文逗号分隔。作者写 GitHub 登录名。历史版本的追踪器已退役时，写不带链接的标识，例如 `GitLab issue #199`、`GitLab MR !223`，不编造现在打不开的地址。旧版本只留下编号、无法判断是 issue 还是合并请求时写 `GitLab #50`。

升级须知不要求引用与作者，只写下游需要改什么。它放在变更各节之后、`## 安装` 之前。

### 安装

安装一节给出该版本实际产物的完整命令。Linux 写 deb 与 tar 包两种方式，Windows 写安装包完整模式、精简模式与免安装包。命令里的文件名与 Release 附件完全一致。没有预编译产物的版本直接说明这一点，并给出 crates.io 或源码构建方式。

### Windows 代码签名

签名状态必须与本次产物一致。已签名时写签名范围与校验方式。未签名时写明 SmartScreen 的“更多信息”与“仍要运行”步骤，不把未签名写成已签名。

### 贡献者

贡献者表有三列：贡献者、中文、English。列出所有在变更条目里出现过的账号，包括 dependabot 这类自动化账号。中文与英文各写一句贡献范围，不逐条复述变更。

## 语言与格式

遵守 `AGENTS.md` 的写作要求。中文用全角标点，英文用英文标点。不用加粗、破折号、分号与箭头。代码、路径、命令、协议名保留原文。同一概念全文只用一个词。

## 取材与核对

变更范围取 `CHANGELOG.md` 中该版本的小节，不把后续版本的内容写进旧版本。issue、PR 与作者从 GitHub 读取，必要时用 `gh api` 核对 PR 正文的 `Fixes` 或 `Closes` 关联，不按编号猜类型。GitLab 时期的版本从 merge commit 的 `See merge request` 行取 MR 编号。

发布前逐项核对：

- 每条变更都有 issue 或 PR，以及作者。
- 中文与英文条目一一对应，没有多写或漏写。
- 链接可打开，编号指向正确的类型。
- 安装命令与 Release 附件名一致。
- 签名状态与实际产物一致。
- 贡献者表覆盖变更里出现的全部账号。

## 发布流程

打标签前写好 `docs/releases/<标签>.md`。标签 CI 的 `validate-release` 会拒绝缺少该文件的发布。`publish.sh` 把它作为 Release 正文上传。

已发布的版本需要修订时，改源文件后用同一份文件更新线上正文：

```bash
gh release edit v1.1.0 --notes-file docs/releases/v1.1.0.md
```

不要只改线上正文而留下不同的源文件，下一次重跑会覆盖线上内容。

## 模板

新增版本先复制 `docs/templates/release-notes.md`，替换占位符后再填内容。
