# ADR 0018：Euclid 字体改存私有仓库并默认内嵌

日期：2026-12-05 · 状态：已接受

## 背景

ADR 0013 把五个 Euclid 字母面放在私有 CI 凭据里，发布构建是否内嵌取决于 Wiris 的书面答复，截止 2026-12-31。实际实现用三段 Base64 仓库密钥传递字体，受 GitHub Secret 48 KB 上限限制，更新字体要重新打包、切分并覆盖三个密钥，没有独立位置记录版本与来源。1.2.0 及之前仓库变量 `EMBED_EUCLID_FONTS` 为 `false`，发布包不内嵌字体。

2026-12-05 核对现行 EULA 与两份字体许可。MathType for Office Tools EULA 的字体条款允许在 `applications, software, or products you create, develop, or distribute` 中使用字体，禁止在 `standalone basis` 上转售、再许可或再分发，禁止修改字体或创作演绎作品。条款把许可写成授予安装者的非独占、不可转让许可。`Fonts` 的定义在 2026-06-05 的 PDF 里指向 2.5.1，但该 PDF 的字体条款编号是 2.4.1 到 2.4.3。现行网页版把编号改成 2.5.1 到 2.5.3，实质条款与 PDF 相同。随二进制内嵌有明确条文依据，但下游接收者不是 EULA 当事方，字体许可的非转让条款仍有解释空间，书面答复仍是降低风险的路径。

## 决策

1. 五个 `.ttf` 保存在私有 GitHub 仓库 `ouyangjiahong26/mathtype-rs-euclid-fonts`。仓库保存 `SHA256SUMS`、`NOTICE` 与 EULA 原文，保持 private，不挂 Release 附件。协作者需要各自持有 MathType 许可，转交字体文件仍受 EULA 约束。
2. 公共仓库的 CI 与标签发布构建用只读 SSH 部署密钥检出私有仓库，密钥存为仓库密钥 `MATHTYPE_FONTS_DEPLOY_KEY`。拉取请求没有密钥时按无内嵌字体构建，标签发布缺少密钥或字体时失败。
3. 发布构建默认内嵌五个字母面，仓库变量 `EMBED_EUCLID_FONTS=false` 只作临时停用开关。发布包不出现独立 `.ttf`，crates.io 源码包不含字体，不得单独再分发。
4. `ci/prepare-fonts.sh` 按 `ci/fonts.sha256` 核对五个文件的 SHA-256，并检查普通文件、体积与 sfnt 魔数。`tools/fetch-fonts.sh` 读取同一份清单。
5. 项目所有者接受未取得 Wiris 书面答复的风险，ADR 0013 决策 5 的 2026-12-31 截止与未答复回退不再作为发布门禁。

## 备选方案

- 继续用三段 Base64 仓库密钥。否决：受 Secret 48 KB 上限限制，更新字体要手工切分，字体版本没有独立记录。
- 把字体放进公共仓库。否决：这是 EULA 2.4.3（网页版 2.5.3）禁止的 standalone 分发，fork 会直接侵权。
- 等 Wiris 书面答复再内嵌。否决：答复没有期限保证，发布包会长期缺少与 MathType 一致的预览。

## 后果

- 发布产物依赖私有仓库与只读部署密钥。密钥失效或仓库不可达时标签发布失败，轮换步骤写在 `ci/README.md`。
- 发布二进制携带受 EULA 约束的字体数据，MIT 或 Apache 许可不覆盖这部分数据，发布包必须保留 `NOTICE`。
- 下游接收者不是 EULA 当事方，字体许可的非转让条款仍有解释空间。收到 Wiris 书面答复后应回写本篇与 ADR 0013。
- crates.io 源码包与发布包都不含独立 `.ttf`，`cargo package -p mt-render --list` 与打包脚本的成员校验继续守住这条边界。
