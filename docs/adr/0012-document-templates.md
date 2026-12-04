# ADR 0012：文档骨架落在 docs/templates/，AI 标记写在标题最前

日期：2026-12-04 · 状态：已接受

## 背景

`AGENTS.md` 的写作要求约束句子怎么写，没有约束每类文档该有哪些节。ADR 的骨架因此分成两代：`0001` 与 `0002` 用 `## 状态` 节写“已采纳。”，`0003` 之后改用 `日期：… · 状态：已接受` 一行，备选方案一节的叫法有“备选方案”“考虑过的选项”“没有”三种。使用文档的篇幅从 31 行到 188 行不等，参数表有的列全、有的只给示例。

提交标题同时存在两套写法。分支内的提交用 `feat`、`fix`、`docs`、`ci`、`chore` 五种冒号前缀，标题里的 `[AI Generated][FEAT]` 来自 squash 合并时带出的 PR 标题，两者混在 `git log` 里。

写作要求还把注释算作中文范围，而 `crates/` 与 `apps/` 下的注释约 9463 行是英文，其中 272 行带汉字的也多是英文正文夹中文小标题。

## 决策

1. 新增 `docs/templates/`，放 `adr.md`、`doc.md`、`comment.md`、`commit.md` 四份骨架。issue 与 PR 不复制副本，`.github/ISSUE_TEMPLATE/` 与 `.github/PULL_REQUEST_TEMPLATE.md` 仍是唯一来源，模板指向它们。
2. `AGENTS.md` 不新开一节。写作要求开头加一句总纲，写作要求、编码准则、仓库约定三处各加一行指向对应模板。
3. 提交标题形状定为 `[AI Generated] feat: 结果句`。AI 生成的提交在标题最前加标记，人工提交不加，不写 `Co-Authored-By` 一类 trailer。类型前缀五种，标题总长上限 72 字符。
4. 注释从中文范围里摘出。代码与测试里的注释用英文，模块级文档注释与行内注释的写法见 `docs/templates/comment.md`。
5. `docs/adr/0008-seven-typesizes-and-size-overrides.md` 改号为 `0011`，`docs/adr/0008-format-attributes-in-the-equation-tree.md` 保持原号。
6. 既有 11 篇 ADR 的骨架回改、`GLOSSARY.md` 项目描述的事实更新，与本次分开进行。

## 备选方案

- AI 标记做成 `Co-Authored-By` trailer。否掉的理由是 trailer 不进标题，`git log --oneline` 里看不见，检索要多加 `--grep` 参数。
- 把 issue 与 PR 的骨架复制进 `docs/templates/`。否掉的理由是 GitHub 表单的必填字段自带校验，副本没有校验能力，两份真相改一处漏一处。
- 在 `AGENTS.md` 新开“文档模板”一节集中列出六类。否掉的理由是同一件事会与已有的“注释不留历史”和“提交标题”两条各写一遍。
- 注释一律改成中文。否掉的理由是要动上万行，而 rustdoc 发到 crates.io 后读者需要英文，改动方向与用途相反。
- 把较早的 `0008-format-attributes-in-the-equation-tree.md` 改号。否掉的理由是 `GLOSSARY.md` 有一条引用指向它，`docs/adr/0010` 正文里两处“ADR 0008”说的也是它的内容，改动面更大。
- 给形状加机器校验，新增必需检查。否掉的理由是能机械判定的只有文件名、标题行与长度，判不了论证是否成立，为形状单开一道合并门禁不划算。需要时先在现有作业里加脚本。

## 后果

- 标题 72 字符里 `[AI Generated] ` 占 15，留给结果句 51 字符，长标题要压。
- `0011` 的日期是 2026-12-01，早于 `0010` 的 2026-12-02，编号顺序与日期顺序在这一点上倒挂。编号认发布先后，不认日期。
- `AGENTS.md` 的注释语言规则与代码现状一致了，那 272 行中英混排的注释仍未统一，另案处理。
- 四份模板与 `AGENTS.md` 的指向关系靠人阅读维持。形状校验可在需要时按上面最后一条补。
- PR 标题与提交标题形状不同，而 squash 默认沿用 PR 标题。合并命令要带 `--subject` 与 `--body`（或 `--body-file`），否则 `main` 上的提交标题会退回 `[AI Generated][DOCS]` 的形状，历史里 `#84` 与 `#86` 就是这样留下的。
