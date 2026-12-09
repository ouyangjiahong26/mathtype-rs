# Issue tracker: GitHub

本仓库的 issue 与任务要求存放在 GitHub 的 Issues 中（`ouyangjiahong26/mathtype-rs`）。所有操作使用 `gh`，在克隆内运行时会自动识别仓库。

## 约定

创建 issue：`gh issue create --title "..." --body-file body.md`。正文较长时写进文件再传入，不要塞进命令行参数。

仓库提供两个 issue 表单，网页端新建 issue 时选 Bug 报告或功能请求即可，字段对应现状、期望、环境与排查。命令行创建时自己按表单的字段顺序写正文，不要用别的结构。空白 issue 已关闭，缺项无法提交。

AI 贡献标记：AI 提交的 issue 与 PR 标题以 `[AI Generated][<类型>]` 开头（类型是大写标签，如 `[FIX]`、`[DOCS]`、`[FEAT]`）。提交标题不加这个标记，写法见 `docs/templates/commit.md`。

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

读取检查：`gh pr checks <编号>` 只反映 PR 页面上可见的检查。等评审与派发运行用 `bash docs/agents/pr-status.sh <编号> all`，不要用 `gh pr checks <编号> --watch`，原因见 bot 评审一节的等待说明。需要原始数据时用 `gh api "repos/ouyangjiahong26/mathtype-rs/commits/<sha>/status"`。

评论、评审、打标签：`gh pr comment`、`gh pr review --approve|--request-changes`、`gh pr edit --add-label`。

合并：`gh pr merge <编号> --squash --delete-branch --subject "<提交标题>" --body-file <正文文件>`。提交标题按 `docs/templates/commit.md` 写，句末带 `(#编号)`。仓库只允许 squash 合并，合并后自动删除源分支。

## bot 评审

本仓库的 PR 由 `cislunarspace-bot` 评审。bot 在 robomp 的 GitHub 栈上运行，只读 diff 与周边代码，不运行测试、构建或脚本，测试与检查仍以 CI 的十二个作业为准。

触发条件：PR 的 `opened`、`reopened`、`ready_for_review`、`synchronize` 事件。草稿 PR 不评审，标为可评审或再推一次提交即可。PR 作者或维护者在评论里提到 `@cislunarspace-bot` 并写明“重新评审”或“复审”，也会排入一轮评审。

评审正文固定为 `## 结论`、`## 改动`、`## 意见`、`## 未做`。`## 结论` 下第一行非空内容是判定句，只有两种形态。可合并时是 `可以合并。` 或 `可以合并，另有 N 条建议不影响合并。`。阻塞时是 `改掉下列各项后可合并。` 或 `改掉 N 条阻塞、M 条应改后可合并。`。行内意见以 `阻塞项：`、`应改项：`、`建议：` 开头。`阻塞项`、`应改项` 都会让评审为 `CHANGES_REQUESTED`，`建议` 不影响合并。没有阻塞项或应改项时 bot 提交 `APPROVED`。需要维护者决定时提交 `COMMENT`，此时不算批准。`## 未做` 固定说明 bot 没有运行测试、构建与脚本。

`已收到 PR，正在安排 code review` 与 `已收到新提交` 是排队确认，不是评审结论。判定以带 `## 结论` 的评审或 GitHub 的评审状态为准。每次 push、关闭再打开或重新评审评论都会触发确认，频繁开关会产生多条确认与重复评审。正常推进时用一次 push 或一条重新评审评论即可。bot 读到旧 head 时可能在评论里报旧 commit，等带 `## 结论` 的评审出来再判断。

评审任务按 PR 串行。同一 PR 的前一轮还在跑时，新的 push 只会排队。任务长时间停在 running 时，重启 `robomp-github` 栈或在 bot 的 dashboard 取消该任务，再推一次提交或写重新评审的评论。

评审结论跟着最后一轮 diff 走。push 后旧的批准会因 ruleset 的 `dismiss_stale_reviews_on_push` 失效，需要重新评审。

bot 在评审线程里的回复是一条正文为空的 `COMMENTED` 评审，不带结论。门禁判定是否批准时只看算数的评审：略去正文为空的 `COMMENTED`，在其余评审里取最后一条，状态为 `APPROVED` 才算批准。`APPROVED`、`CHANGES_REQUESTED`、`DISMISSED` 不看正文，一律算数。取法写在 `ci/bot-review.sh`，复合动作 `require-bot-approval`、`review-gate`、`pr-status.sh` 都调用它。

bot 批准当前 head 后，`review-gate` 工作流在 PR head 分支上派发 `ci.yml`。派发运行的作业检查不进入 PR 的检查列表，运行结束由 `report-checks` 为十二个作业写同名提交状态（semver 与 wasm-size 不在必需检查之列），规则集按其中十个必需提交状态判定。push 后不启动 CI，等下一轮批准。

### 等待评审与检查

等待时不按时间戳判断。GitHub API 返回 UTC 时间，本地 `date` 用本地时区，两边直接比较会漏掉刚到的事件。评审按 `commit_id` 对齐 PR 当前的 `headRefOid`，检查按 `headSha` 对齐当前 head。

批准后 `review-gate` 派发的 `ci.yml` 是 `workflow_dispatch` 运行，运行结束由 `report-checks` 写十二个提交状态。`gh pr checks --watch` 在提交状态写入前只看得到 `dispatch CI` 作业，会提前返回，不能用它判断检查是否齐备。

用 `docs/agents/pr-status.sh` 等待：

```bash
bash docs/agents/pr-status.sh <编号> review   # 等当前 head 的 bot 评审
bash docs/agents/pr-status.sh <编号> checks   # 等派发的 ci.yml 与十个必需提交状态
bash docs/agents/pr-status.sh <编号> all      # 先评审后检查，默认
```

退出码 0 表示齐备，1 表示阻塞或失败，124 表示超时。bot 提交 `CHANGES_REQUESTED` 时输出评审正文，提交带正文的 `COMMENTED` 评审（需要维护者决定）时同样返回 1，线程回复不改变结论。脚本默认每 20 秒轮询一次，总超时 30 分钟，可用后面的位置参数改。等待期间 head 变化时，脚本自动改等新 head，不按旧 head 报成功。

评审按 `ci/bot-review.sh` 的取法读 `repos/<repo>/pulls/<编号>/reviews`：过滤 bot 用户名与 `commit_id`，略去正文为空的 `COMMENTED`，在其余评审里取最后一条，读它的状态。检查先按 `event=workflow_dispatch` 与 `headSha` 找到 `ci.yml` 运行，等运行结束后读 `repos/<repo>/commits/<sha>/status`，逐个核对十个必需检查。`review` 通过时输出 head，阻塞时附上评审正文。超时只说明还在等，不说明失败。

## 分支规则

`main` 的规则定义在 `.github/rulesets/main.json`，包括禁止删除与强制推送、要求线性历史、要求拉取请求、要求一个批准、要求会话解决、要求十个状态检查：`fmt`、`clippy`、`test`、`test-addin-python`、`check-windows`、`build-linux`、`build-linux-arm64`、`build-windows`、`build-windows-arm64`、`build-macos`。线上规则集已应用九个检查。新增的 `build-macos` 检查写在文件里，等包含这个作业的改动合入 `main` 后再用 `PUT` 同步线上规则集，先读出 id：

```sh
id=$(gh api repos/ouyangjiahong26/mathtype-rs/rulesets --jq '.[] | select(.name=="main") | .id')
gh api -X PUT "repos/ouyangjiahong26/mathtype-rs/rulesets/$id" \
  --input .github/rulesets/main.json
```

规则集不存在时才用 `POST` 新建：

```sh
gh api -X POST repos/ouyangjiahong26/mathtype-rs/rulesets \
  --input .github/rulesets/main.json
```

读回确认：

```sh
gh api repos/ouyangjiahong26/mathtype-rs/rulesets | jq -r '.[] | [.name,.enforcement] | @tsv'
```

规则要求 PR 分支与 `main` 同步。落后时先更新分支，再重新走一轮评审，由 `review-gate` 派发检查：

```sh
gh pr update-branch <编号>
bash docs/agents/pr-status.sh <编号> all
```

更新分支是向 PR 分支推送，旧的批准会失效。脚本会等 bot 对新 head 的评审结论，批准后再等 `review-gate` 派发的 `ci.yml`。

## 产品验证

本仓库的产品是 egui 桌面应用，没有浏览器可访问的预览环境：CI 不部署应用，Pages 只发布项目主页与教程。因此 `qa-loop` 的浏览器验证在这里不适用，产品验证用下面三类证据：

- 面板字形对照图：`mathtype-rs palette-sheet target/visual` 把面板希腊字母与手动键入的同一字符画在同一行，并为每个模板条目出一张图，`templates.txt` 列出对应的面板与模板名。需要正版预览字体，GitHub 托管的运行器上没有，在装有字体的机器上跑。
- 间距样张：`mathtype-rs spacing-sheet target/visual-spacing` 把同一固定公式按四个内置预设各出一张 PNG，`spacing-sheet.txt` 列出每张图使用的 30 项间距表。同样需要预览字体。
- 测试证据：`cargo test -p <crate>` 的通过输出，以及断言失败时打印的节点或字形差异。

验证评论里写明用了哪一类证据、对应的命令或工作流作业、提交 SHA。`font-report.txt` 标出替代或缺失的字体槽时，对照图里的字形已回退 Latin Modern Math，只作形状参考，不能证明字面一致，此时以测试证据为准。

验收标准里的界面行为应能落到上面三类证据之一。落不下去时先补证据手段，再要求验证，不拿主环境或其他分支的构建顶替。

## 合并约定

合并方式：`squash`。仓库设置关闭了 merge commit 与 rebase merge，合并后删除源分支，PR 分支落后时提示更新。

squash 默认用 PR 标题当提交标题，合并时必须用 `--subject` 指定按提交模板写的标题，并带 `--body` 或 `--body-file` 写正文，格式见 `docs/templates/commit.md` 的合并一节。

`main` 的规则要求：至少一个拉取请求、一个批准、线性历史、所有会话解决、十个状态检查通过、分支与 `main` 同步。PR 作者不能自我批准，AI 写的 PR 由 `cislunarspace-bot` 或另一位协作者批准。规则应用后，检查未通过或存在未解决会话时平台拒绝合并。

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
