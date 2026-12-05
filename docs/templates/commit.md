# 文档模板：提交信息

## 标题

标题一行，形状固定：

```
feat: 结果句
```

AI 生成的提交与人工提交用同一形状，标题不加 `[AI Generated]` 或其它 AI 标记。AI 标记只写在 issue 与 PR 的标题上，规则见 `docs/agents/issue-tracker.md`。

类型前缀取五种：`feat`、`fix`、`docs`、`ci`、`chore`。前缀后接冒号与一个空格。测试改动跟它所验证的功能或修复同一条提交走，不单设 `test` 类型。

结果句用中文，写这次改完是什么状态，不写“修改了一些问题”或“代码调整”。

标题总长不超过 72 字符，含前缀。`feat: ` 占 6 字符，留给结果句的是 66 字符。例子：

```
fix: 转为公式保留变量斜体 (#86)
```

句末的 `(#86)` 在未指定 `--subject` 时由 squash 合并从 PR 标题带出，指定时按合并一节自己写。`git commit` 直接提交不带编号。

## 正文

标题不足以说清时才写正文。分段，每段一到三句，顺序是三件事：为什么改，改了什么，怎么验证。squash 合并的正文固定压缩成三段，见合并一节。

为什么改写触发它的事实，例如用户看到的结果、实测数据、上游变更。改了什么按读代码的顺序讲脉络，不逐行复述 diff。怎么验证写命令与结果，与 PR 模板的验证一节同源。

关联 issue 用 `Closes #NN`，只关联不关闭用 `Refs #NN`，各占正文最后一行。

## 合并

合并方式固定为 squash，`main` 不接受 merge commit 与 rebase merge。

PR 标题与提交标题形状不同。PR 标题按 `docs/agents/issue-tracker.md` 写成 `[AI Generated][DOCS] 结果句`，提交标题按本文写成 `docs: 结果句`。squash 默认把 PR 标题当提交标题，所以合并时用 `--subject` 指定提交标题，用 `--body` 或 `--body-file` 写上面那段正文：

```bash
gh pr merge 92 --squash --delete-branch \
  --subject "docs: 补齐文档骨架与提交信息规则 (#92)" \
  --body-file /tmp/merge-body.md
```

用 `--subject` 时句末的 `(#编号)` 自己给。不指定时 GitHub 用 PR 标题自动生成，编号也会带出，但标题会带上 PR 的 `[AI Generated][DOCS]` 标记。

正文按 squash 合并压缩成三段，不整段搬 PR 描述。

## 不写的东西

不写 `[AI Generated]`、`Co-Authored-By` 或其它署名 trailer。AI 参与的事实只由 issue 与 PR 标题的标记表达，提交历史不重复记录。

不写 diff 里已经有的信息。改动涉及的函数名、文件路径由 diff 承载。

## 例

```
docs: 补齐文档骨架与提交信息规则

文档、ADR、注释与提交信息此前只有写作要求，没有骨架，同类文档详略不一。
新增 docs/templates/ 下四份模板，AGENTS.md 加一句总纲与三处指向。

文档内链接用脚本核对，cargo test --workspace 通过。
```
