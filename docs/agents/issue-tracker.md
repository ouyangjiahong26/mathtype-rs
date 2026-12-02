# Issue tracker: Jihulab

本仓库的 issue 和任务要求存放在极狐 GitLab 的 Issues 中（`cislunarspace/mathtype-rs`）。所有操作使用 `glab` CLI，在克隆内运行时自动识别项目，跨仓库时用 `-R <group>/<project>`。

## 约定

创建 issue：`glab issue create -t "..." -d "..."`，多行正文用 `-d "$(cat body.md)"` 传入。

AI 贡献标记：AI 提交的 issue 与 MR 标题以 `[AI Generated][<类型>]` 开头（类型是大写标签，如 `[FIX]`、`[DOCS]`、`[FEAT]`）。AI 写的评论在最后一行加标记，语言跟正文一致，写明 harness 与模型：中文用 `> 本评论由 <Harness> 的 <模型> 完成。` 或 `> 本评论由 <Harness> 的 <模型> 辅助完成。`，英文用 `> Written by <Harness> using <model>.` 或 `> Drafted by <Harness> using <model>, edited by a human.`

读取 issue：`glab issue view <iid>`。要连评论一起看，用 `glab api "projects/<id>/issues/<iid>/notes?per_page=100"`。项目数字 ID 用 `glab api projects/cislunarspace%2Fmathtype-rs | jq -r .id` 取，`glab api` 没有 `--jq`，过滤交给本机的 `jq`。

列出 issue：`glab issue list --label <label>`，不带 `--closed` 时默认只列打开的 issue。需要正文与评论时用 `glab api "projects/<id>/issues?state=opened&per_page=100" | jq`。

评论 issue：`glab issue note <iid> -m "..."`，长正文用 `glab issue note <iid> -m "$(cat body.md)"`。

添加或移除标签：`glab issue update <iid> --label "..." --unlabel "..."`。

关闭：先发评论，再 `glab issue close <iid>`。

## 极狐 GitLab

`glab` 默认连 gitlab.com。本仓库在极狐 GitLab，host 是 `jihulab.com`，首次使用先登录：

```bash
export GITLAB_HOST=jihulab.com
glab auth login --hostname jihulab.com
```

之后在克隆内运行 `glab` 会自动读取 `origin`，不必重复指定项目。个人访问令牌在个人设置的“访问令牌”页创建，范围勾选 `api`。

## bot 评审与 CI 读取契约

`/merge-pr` 的预检用该技能自带的 `scripts/mr-status.js` 读取状态，等待期由同目录的 `scripts/mr-wait.js` 在进程内反复调用它，并读取 `merge_requests/<iid>/discussions` 判断评审会话内容变化。本仓库的取值为：

- bot 用户名：`cislunarspace-bot`
- 结论评论标题行：`## 结论`
- 可合并判定词：`可以合并`
- 阻塞判定词：`改掉`
- 结论位置：`merge_requests/<iid>/notes` 中该 bot 发布的非系统评论。标题行是正文第一行非空内容，判定词取标题行之后的第一行非空内容
- 审批：`merge_requests/<iid>/approvals` 的 `approvals_required`、`approvals_left`
- MR 关联管线：`merge_requests/<iid>` 的 `head_pipeline.status`，不按分支查 `pipelines?ref=`
- 未解决会话：`merge_requests/<iid>/discussions` 中任一可解决评论未解决的会话数

脚本参数从本节抄：

```bash
node "<merge-pr 技能目录>/scripts/mr-status.js" <MR 编号> \
  --bot cislunarspace-bot --conclusion-heading '## 结论' \
  --mergeable '可以合并' --blocking '改掉'
```

两类结论都写在同一行，形如“改掉 2 条应改后可合并。”与“可以合并，另有 1 条建议不影响合并。”，按 `改掉` 优先判断。

## 产品验证

本仓库的产品是 egui 桌面应用，没有浏览器可访问的预览环境：CI 不部署应用，Pages 只发布文档页，当前套餐也不支持 Pages 并行部署。因此 `qa-loop` 的浏览器验证在这里不适用，产品验证用下面三类证据：

- 面板字形对照图：MR 管线的 `visual:palette` 作业用 `mathtype-rs palette-sheet` 把面板希腊字母与手动键入的同一字符画在同一行，并为每个模板条目出一张图，槽位填入样例字母，`templates.txt` 列出对应的面板与模板名。PNG、`templates.txt` 与 `font-report.txt` 存进作业 artifacts，保留 7 天。作业页显示该次构建的提交 SHA，靠它把产物与 MR 的 head 对应起来。
- 间距样张：MR 管线的 `visual:spacing` 作业用 `mathtype-rs spacing-sheet` 把同一固定公式按四个内置预设各出一张 PNG，`spacing-sheet.txt` 列出每张图使用的 30 项间距表。PNG、`spacing-sheet.txt` 与 `font-report.txt` 存进作业 artifacts，保留 7 天。改了间距表、预设或布局规则时，用它核对四个预设的画布差异。提交 SHA 同样从作业页读取。
- 测试证据：`cargo test -p <crate>` 的通过输出，以及断言失败时打印的节点或字形差异。

验证评论里写明用了哪一类证据、对应的作业或命令、提交 SHA。`font-report.txt` 标出替代或缺失的字体槽时，对照图里的字形已回退 Latin Modern Math，只作形状参考，不能证明字面一致，此时以测试证据为准。

验收标准里的界面行为应能落到上面三类证据之一。落不下去时先补证据手段，再要求验证，不拿主环境或其他分支的构建顶替。

## 合并约定

合并方式：`squash`。`/merge-pr` 与 `/issue-pipeline` 先取调用参数，没给时读这一行，两者都没有就用 `squash`。

项目设置把“Squash commits when merging”设为 Always，并开启“Pipelines must succeed”与“All threads must be resolved”。管线未通过、出现未解决会话或 MR 关联管线仍运行时，平台拒绝合并，预检要等管线结束后再判定。

合并方法用半线性历史（`merge_method=rebase_merge`），落后目标分支的 MR 不能合并。这个合并方法只在源分支已包含目标分支最新提交时才允许合并，MR 落后时 `detailed_merge_status` 为 `need_rebase`，要先 rebase 源分支或把目标分支合入源分支。`automatic_rebase_enabled` 保持 `false`，打开后平台会在合并时自动 rebase，落后的 MR 又能直接合并，与这条要求相反。强制 squash 由 `squash_option=always` 完成，不要为它改 `merge_method`，`merge_method` 也不接受 `squash`（HTTP 400）。

设置位于仓库之外，随时可能被改回，预检时读回确认：

```bash
glab api projects/:id | jq -c '{merge_method, automatic_rebase_enabled, squash_option, only_allow_merge_if_pipeline_succeeds, only_allow_merge_if_all_discussions_are_resolved}'
```

期望输出 `{"merge_method":"rebase_merge","automatic_rebase_enabled":false,"squash_option":"always","only_allow_merge_if_pipeline_succeeds":true,"only_allow_merge_if_all_discussions_are_resolved":true}`。

合并前读 `detailed_merge_status`，为 `need_rebase` 时先 rebase，等它重跑的管线结束后再合并：

```bash
glab api projects/:id/merge_requests/<MR 编号> | jq -r .detailed_merge_status
glab mr rebase <MR 编号>
```

```bash
glab mr merge <MR 编号> --squash --remove-source-branch --yes \
  --squash-message "<提交标题>"
```

squash 合并后源分支不在 base 历史中，本地清理用 `git branch -D`。

## Merge request 作为分诊渠道

MR 作为请求渠道：否。

设为是时用 `glab mr` 的等价命令：

- 读取 MR：`glab mr view <iid>` 与 `glab mr diff <iid>`。
- 列出待分诊的外部 MR：`glab api "projects/<id>/merge_requests?state=opened&per_page=100"`，只保留作者不是项目成员的条目。
- 评论、打标签、关闭：`glab mr note`、`glab mr update --label`、`glab mr close`。

## 编号空间

GitLab 的 issue 与 MR 各有独立编号。`#42` 只表示 issue，`!42` 表示 MR，解析引用时按前缀判断，不要互相回退。

## 工作状态

项目没有 issue board，状态只用标签表达。分诊后按技能要求打上状态标签，不做额外的状态字段同步。

## 当技能说“发布到 issue tracker”时

创建一个 GitLab issue。

## 当技能说“获取相关工单”时

运行 `glab issue view <iid>`。
