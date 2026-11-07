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
