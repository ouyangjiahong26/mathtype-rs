# ADR 0017：提交标题不再带 AI 标记，标记只用于 issue 与 PR 标题

日期：2026-12-05 · 状态：已接受

## 背景

ADR 0012 第 3 条把提交标题定为 `[AI Generated] feat: 结果句`，要求 AI 生成的提交在标题最前加标记。实际使用中，这个标记随 squash 合并进入 `main` 的提交历史，`git log` 的每一行都带前缀，提交标题与 PR 标题被当成同一种载体。

维护者要求提交标题不带任何 AI 标记。AI 标记只用于 issue 与 PR 标题，便于在 GitHub 上识别贡献来源，不进入代码历史。

## 决策

1. 提交标题形状为 `type: 结果句`，`type` 取 `feat`、`fix`、`docs`、`ci`、`chore`。AI 生成的提交与人工提交用同一形状，不加 `[AI Generated]`，不写 `Co-Authored-By` 一类 trailer。
2. issue 与 PR 标题继续以 `[AI Generated][<类型>]` 开头，规则不变，见 `docs/agents/issue-tracker.md`。
3. squash 合并时用 `--subject` 指定提交标题，不用 PR 标题直接当提交标题。提交标题的写法以 `docs/templates/commit.md` 为准。
4. ADR 0012 第 3 条与“后果”第 1 条由本 ADR 取代。0012 的其它决策保持有效。
5. 已有提交历史不回写。`main` 上带 `[AI Generated]` 的旧提交保留原样，新提交从本决定起执行。

## 备选方案

- 用 `Co-Authored-By` trailer 记录 AI 参与。否掉的理由是维护者要求提交不记录 AI 标记，trailer 仍在提交对象里，与要求冲突。
- 保留提交标记，只在展示时过滤。否掉的理由是 `git log`、`git shortlog` 与第三方工具默认读原始标题，过滤只影响一处视图，标题本身仍不合规。
- 在 commit 模板里保留标记但标为可选。否掉的理由是可选规则在代理执行时等同于默认保留，无法保证强制。

## 后果

- 新提交的标题更短，72 字符上限里结果句可用到 66 字符。
- 统计 AI 贡献只能查 issue 与 PR 标题，不能再用 `git log --grep` 查提交。
- 合并命令必须带 `--subject`，否则 squash 会把 PR 标题的标记带进提交历史。合并人漏写时 CI 不拦截，靠 code review 与模板提醒。
- `main` 上已有的提交标题保留 `[AI Generated]`，历史与新提交在 `git log` 里不一致。这是不重写公开历史的代价。
