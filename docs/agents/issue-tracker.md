# Issue tracker: GitHub

本仓库的 issue 与任务要求存放在 GitHub 的 Issues 中（`ouyangjiahong26/mathtype-rs`）。所有操作使用 `gh`，在克隆内运行时会自动识别仓库。

## 约定

创建 issue：`gh issue create --title "..." --body-file body.md`。正文较长时写进文件再传入，不要塞进命令行参数。

仓库提供两个 issue 表单，网页端新建 issue 时选 Bug 报告或功能请求即可，字段对应现状、期望、环境与排查。命令行创建时自己按表单的字段顺序写正文，不要用别的结构。空白 issue 已关闭，缺项无法提交。

AI 贡献标记：AI 提交的 issue 与 PR 标题以 `[AI Generated][<类型>]` 开头（类型是大写标签，如 `[FIX]`、`[DOCS]`、`[FEAT]`）。AI 写的评论在最后一行加标记，语言跟正文一致，写明 harness 与模型：中文用 `> 本评论由 <Harness> 的 <模型> 完成。` 或 `> 本评论由 <Harness> 的 <模型> 辅助完成。`，英文用 `> Written by <Harness> using <model>.` 或 `> Drafted by <Harness> using <model>, edited by a human.`

读取 issue：`gh issue view <编号> --comments`。需要原始数据时用 `gh api "repos/ouyangjiahong26/mathtype-rs/issues/<编号>"`，评论用 `gh api "repos/ouyangjiahong26/mathtype-rs/issues/<编号>/comments?per_page=100"`。

列出 issue：`gh issue list --label <label> --state all`。默认只列打开的 issue，看全部加 `--state all`。

评论 issue：`gh issue comment <编号> --body-file body.md`。

添加或移除标签：`gh issue edit <编号> --add-label "..." --remove-label "..."`。

关闭：先发评论，再 `gh issue close <编号>`。

## 认证

```sh
gh auth login
gh auth status
```

个人访问令牌需要 `repo` 范围。`gh` 的令牌存在系统密钥环里，不要写进仓库。

## PR 与检查

创建 PR：`gh pr create --title "..." --body-file body.md --base main`。正文模板见 `.github/PULL_REQUEST_TEMPLATE.md`，四节依次是关联 issue、背景、改动、验证、风险，按节填，不要自造结构。

读取检查：`gh pr checks <编号>`。等待结束用 `gh pr checks <编号> --watch`。需要原始数据时用 `gh api "repos/ouyangjiahong26/mathtype-rs/commits/<sha>/check-runs"`。

评论、评审、打标签：`gh pr comment`、`gh pr review --approve|--request-changes`、`gh pr edit --add-label`。

合并：`gh pr merge <编号> --squash --delete-branch --subject "<提交标题>" --body-file <正文文件>`。提交标题按 `docs/templates/commit.md` 写，句末带 `(#编号)`。仓库只允许 squash 合并，合并后自动删除源分支。

## 分支规则

`main` 的规则定义在 `.github/rulesets/main.json`，包括禁止删除与强制推送、要求线性历史、要求拉取请求、要求会话解决、要求七个状态检查：`fmt`、`clippy`、`test`、`test-addin-python`、`check-windows`、`build-linux`、`build-windows`。仓库公开后由管理员应用：

```sh
gh api -X POST repos/ouyangjiahong26/mathtype-rs/rulesets \
  --input .github/rulesets/main.json
```

读回确认：

```sh
gh api repos/ouyangjiahong26/mathtype-rs/rulesets | jq -r '.[] | [.name,.enforcement] | @tsv'
```

规则要求 PR 分支与 `main` 同步。落后时先更新分支再等检查重跑：

```sh
gh pr update-branch <编号>
gh pr checks <编号> --watch
```

## 产品验证

本仓库的产品是 egui 桌面应用，没有浏览器可访问的预览环境：CI 不部署应用，Pages 只发布文档页。因此 `qa-loop` 的浏览器验证在这里不适用，产品验证用下面三类证据：

- 面板字形对照图：`mathtype-rs palette-sheet target/visual` 把面板希腊字母与手动键入的同一字符画在同一行，并为每个模板条目出一张图，`templates.txt` 列出对应的面板与模板名。需要正版预览字体，GitHub 托管的运行器上没有，在装有字体的机器上跑。
- 间距样张：`mathtype-rs spacing-sheet target/visual-spacing` 把同一固定公式按四个内置预设各出一张 PNG，`spacing-sheet.txt` 列出每张图使用的 30 项间距表。同样需要预览字体。
- 测试证据：`cargo test -p <crate>` 的通过输出，以及断言失败时打印的节点或字形差异。

验证评论里写明用了哪一类证据、对应的命令或工作流作业、提交 SHA。`font-report.txt` 标出替代或缺失的字体槽时，对照图里的字形已回退 Latin Modern Math，只作形状参考，不能证明字面一致，此时以测试证据为准。

验收标准里的界面行为应能落到上面三类证据之一。落不下去时先补证据手段，再要求验证，不拿主环境或其他分支的构建顶替。

## 合并约定

合并方式：`squash`。仓库设置关闭了 merge commit 与 rebase merge，合并后删除源分支，PR 分支落后时提示更新。

squash 默认用 PR 标题当提交标题，合并时必须用 `--subject` 指定按提交模板写的标题，并带 `--body` 或 `--body-file` 写正文，格式见 `docs/templates/commit.md` 的合并一节。

`main` 的规则要求：至少一个拉取请求、线性历史、所有会话解决、七个状态检查通过、分支与 `main` 同步。规则应用后，检查未通过或存在未解决会话时平台拒绝合并。

管理员不绕过规则。需要紧急修复时先改代码让检查通过，不用管理员权限强推 `main`。

## PR 作为分诊渠道

PR 作为请求渠道：否。外部贡献先开 issue，再按 issue 的流程处理。

## 编号空间

GitHub 的 issue 与 PR 共用一个编号序列，`#42` 可能是 issue，也可能是 PR。解析引用时用 `gh api "repos/ouyangjiahong26/mathtype-rs/issues/42"` 读 `pull_request` 字段判断，不要按编号猜类型。

## 工作状态

项目没有看板，状态只用标签表达。分诊后按技能要求打上状态标签，不做额外的状态字段同步。

## 当技能说“发布到 issue tracker”时

创建一个 GitHub issue。

## 当技能说“获取相关工单”时

运行 `gh issue view <编号> --comments`。
