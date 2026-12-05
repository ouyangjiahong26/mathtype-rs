# ADR 0016：发布说明统一为中英双语并带引用与贡献者

日期：2026-12-05 · 状态：已接受

## 背景

0.9.0 的发布说明按用户要求改成中英双语，每条变更给出 issue、PR 与作者，末尾列贡献者，并在开头放产品横幅。这份说明存在 `docs/releases/v0.9.0.md`，由 `publish.sh` 原样使用。

1.0.0 与 1.1.0 直接由 `CHANGELOG.md` 的版本小节加安装说明生成，只有中文，条目只带 issue 编号，没有 PR、作者、贡献者与英文对照。发布脚本仍保留两条路径，缺少 `docs/releases/<标签>.md` 时静默回退，代理与维护者都可能在不知道规范的情况下发布出不一致的正文。

## 决策

1. 发布说明的规范写在 `docs/releases/README.md`，骨架写在 `docs/templates/release-notes.md`，源文件固定为 `docs/releases/<标签>.md`。
2. 每个标签都必须提供该文件。`ci/release/validate.sh` 在标签工作流里检查文件存在且非空，`ci/release/publish.sh` 只复制该文件作为 Release 正文，删除从 CHANGELOG 生成与追加签名段落的回退路径。
3. 发布说明先中文后英文，英文以 `## English` 开头。结构固定为横幅、面向用户的开头段、按领域分组的变更、安装、Windows 代码签名、英文部分、贡献者表。
4. 每条变更在末尾给出对应的 issue、PR 与作者。没有 issue 时只写 PR。GitLab 时期的版本写 `GitLab issue #NNN` 与 `GitLab MR !NNN`，不链接已失效的地址。
5. 贡献者表列出变更条目里出现的全部账号，包括 dependabot。自动化账号也按同一格式列。
6. 已有的 GitHub Release 按同一规范回改，源文件补进 `docs/releases/`，线上正文用 `gh release edit` 同步。0.9.0 已是样本，不改结构。
7. `CHANGELOG.md` 继续作为中文变更记录与版本范围的来源，不复制发布说明的双语与贡献者内容。

## 备选方案

- 保留从 CHANGELOG 自动生成。否掉的理由是与 0.9.0 的格式差距大，补 PR、作者、英文与贡献者需要人工核对，自动生成只能产出不合规的正文。
- 只约束后续版本，不回改旧版本。否掉的理由是同一项目的 Release 页会长期并存两种格式，读者无法判断哪一种可信。
- 把英文翻译放进 CHANGELOG。否掉的理由是 CHANGELOG 面向版本范围与升级，按发布时间写给开发者看，重复维护两份英文会漂移。

## 后果

- 打标签前必须先写完 `docs/releases/<标签>.md`，否则 `validate-release` 失败，标签 CI 不会进入打包与发布。
- 写发布说明要逐条核对 issue、PR 与作者，工作量从复制 CHANGELOG 变成一次事实核查。
- 0.8.0 与更早版本的 GitLab 编号只保留文字标识。GitLab 项目当前返回 401，链接不可用，读者需要时按编号查找。
- `publish.sh` 的 `MATHTYPE_RS_SIGNED` 与相关文档失去用途，签名状态改由发布说明源文件写明，工作流不再传递该变量。
