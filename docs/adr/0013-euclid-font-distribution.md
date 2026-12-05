# ADR 0013：Euclid 字体的分发边界

日期：2026-12-05 · 状态：已接受

## 背景

仓库已经公开。`assets/fonts/mathtype/` 只保留 `NOTICE`，五个 Euclid 字母面（`eumat1.ttf`、`eumat1b.ttf`、`eumat2.ttf`、`eufrak.ttf`、`eufrakb.ttf`）不在源码树里，也不在任何 crate 源码包内。发布构建把这五个文件放进被 git 忽略的 `crates/mt-render/assets/fonts/mathtype/`，再以 `euclid-fonts` 特性编进可执行文件。发布包带 `NOTICE`，不带独立的 `.ttf`。源码构建默认按 ADR 0004 第 3 条从 `MATHTYPE_RS_FONT_DIR` 或本机系统字体补槽位。ADR 0004 第 1 条仍把这五个文件当作仓库内的开发用存储，“后果”第三条写“构建产物不再包含 MathType 字体”，与今天的发布方式冲突。旧 `NOTICE` 还写本仓库为内部私有仓库，字体不得单独发布、再分发，也不得用于商业用途。这些表述超出许可，现行 `NOTICE` 已在 #65 按 EULA 重写。

2026-12-04 取得两份许可原文。现行 EULA 为 MathType for Office Tools（Wiris，2026-06-05 生成），字体条款在 2.4：

- 2.4.1：安装后获得非独占、不可转让的字体使用许可，没有使用次数与期限限制，允许个人与商业用途。
- 2.4.2：可在任何项目中使用字体，包括印刷品、网页、数字文档与其他媒介，也可用于 `applications, software, or products you create, develop, or distribute`。
- 2.4.3：不得 `Sell, sublicense, or redistribute the Fonts on a standalone basis`，不得主张所有权，未经书面同意不得修改字体或创作演绎作品。权利不受订阅期限制。

旧条款见 MathType 6.9 手册 10.3 Font License Agreement。该条款允许向第三方分发未修改的字体副本，包括商业分发，接收方须遵守同一协议。使用范围限于读取、查看与打印 MathType 文档，且不得与任何 TeX 排版系统实现一起分发。手册正文另写明 Euclid 字体基于 Computer Modern。按原文，随软件分发在内，单独分发字体文件在外。

条款有两处不明确，决定了不能只凭原文动手。其一，许可是授予安装者的，明确不可转让，下游收到软件的人不是协议当事方。其二，EULA 内部对商用与分发的表述互相矛盾：2.1 说 Software 仅限个人非商用，2.3.1 禁止分发 Software，2.4.1 与 2.4.2 却允许字体商用并随产品分发，`Fonts` 的定义还错指到不存在的 2.5.1。因此随软件内嵌虽有条文依据，仍需权利人书面确认，尤其是 crates.io 源码包这种发布后不可撤回的形态。

技术上已核实的事实：

- `cargo package -p mt-render --list` 不含这 5 个文件，只含 Latin Modern Math 与测试数据。
- 从 crates.io 下载 `mt-render` 的 0.1.1、0.1.2、0.2.1、0.8.0、0.9.0，以及 `mt-batch`、`mt-html` 的 0.8.0、0.9.0，用 `tar -tzf` 检查，包内都没有 `.ttf`。
- 字体进入 crate 目录只有 `9cc0717` 一次提交，`3b0143b` 把它们移出 crate 目录，此后不再出现在任何 crate 的打包清单里。
- `ci/release/package-linux.sh` 与 `ci/release/package-windows.ps1` 在 `crates/mt-render/assets/fonts/mathtype/` 检测到任意字体文件时，要求五个文件齐全且非空，随后用 `euclid-fonts` 特性构建。发布包只带 `NOTICE`，不带独立 `.ttf`。

开源替代字体也做过比对，结论是不能等价替换。哥特体与 Latin Modern Math 几乎同形，双线体只有 TeX Gyre Pagella Math 与 Asana Math 的有衬线样式接近，手写体没有任何开源字体对得上。换字体等于放弃预览与 MathType 的一致性。

## 决策

1. 公开仓库与全部 crate 源码包不含这 5 个字体文件。字体只放在私有 CI 凭据还原出的构建目录、开发机的 MathType 安装目录与构建时的临时目录。
2. 发布产物可以内嵌字体。发布构建从私有 CI 凭据取文件，编进可执行文件，产物里不出现独立的 `.ttf`。这是 2.4.2 第三条覆盖的形态。1.0 发布包是否启用，按决策 5 的截止日与答复决定。
3. 源码构建默认按 ADR 0004 第 3 条加载字体：先取 Latin Modern Math，再用 `MATHTYPE_RS_FONT_DIR` 或本机系统字体补槽位，缺字体时按既有规则回退。需要与 MathType 一致预览的源码构建用 `tools/fetch-fonts.sh` 取字体，再以 `euclid-fonts` 特性内嵌。
4. 用户本机没有 MathType 时，文档给出两条合法取得字体的路径：安装 MathType 试用版，到期后字体按 2.4 保留，或使用已取得书面确认并内嵌字体的发布包。不提供字体文件下载。
5. 向 Wiris 发书面确认，问三件事：公开源码仓库携带字体是否允许，发布二进制内嵌是否需要另行授权，crates.io 源码包携带是否允许。答复截止 2026-12-31。到期未答复按未获书面同意处理：1.0 发布包不内嵌字体，按 ADR 0004 运行时加载，crates.io 继续不发布携带字体的包。收到同意后由后续版本内嵌。发布操作在推标签前把仓库变量 `EMBED_EUCLID_FONTS` 设为 `false`，CI 跳过字体准备，打包脚本按无内嵌字体构建。
6. `assets/fonts/mathtype/NOTICE` 保留版权与来源，不写“非商用”与“不得对外再分发”，写明不得单独再分发、不得修改、随软件分发的依据是 2.4.2。
7. 不重写已发布 tag 的 git 历史，也不重打 tag。立即停止新增暴露：源码树只保留 `NOTICE`，发布包不出现独立的 `.ttf`，crates.io 源码包不含字体。已发布 tag 与旧分支上的历史暴露单独评估，结论记在本篇“后果”一节。
8. 本条取代 ADR 0004 第 1 条，以及“后果”第三条中“构建产物不再包含 MathType 字体”的表述，其余条款继续有效。

## 备选方案

- 按 2.4.2 把裸字体文件放进公开仓库。否决：这正是 2.4.3 禁止的 standalone 分发，MIT 或 Apache 也无法覆盖第三方字体，fork 会直接侵权。
- 全部换开源字体。否决：手写体没有等价字体，双线体换字体会与其余字面混排，预览一致性是本项目的主要卖点。
- 只让用户自装 MathType。否决：用户已明确不接受默认回退到 Latin Modern。此路只作兜底。
- 拿到书面授权后把字体放进 crates.io 源码包。保留，待答复。

## 后果

- 源码构建默认没有 Euclid 字体，开发者要与 MathType 完全一致的预览需自备字体。
- 发布产物无法只从公开仓库复现，发布构建依赖私有 CI 凭据。
- 5 个字体仍受 EULA 约束，不在 MIT 或 Apache 许可范围内，仓库的许可声明要单独列出。
- 若 Wiris 在截止日前拒绝内嵌或未答复，1.0 发布包按 ADR 0004 运行时加载，不携带字体。这不阻塞 1.0 发布，后续取得书面同意再内嵌。
- ADR 0001 的字体资源段已按本条改成源码树不含字体、发布产物在获准后内嵌。
- 已发布 tag 与旧分支仍能在历史里找到字体文件。本决策不重写历史，避免破坏已有克隆、校验和与引用，新 tag 不再包含字体。历史清理单独评估。
- crates.io 上已发布的版本本来不含字体，不受影响。

## 2026-12-05 修订

字体改存私有 GitHub 仓库 `ouyangjiahong26/mathtype-rs-euclid-fonts`。仓库保存五个 `.ttf`、`SHA256SUMS`、`NOTICE` 与 MathType EULA 原文，保持私有，不挂 Release 附件。公共仓库通过只读 SSH 部署密钥检出，密钥存为 `MATHTYPE_FONTS_DEPLOY_KEY`。决策 1 的私有 CI 凭据改为这条路径，三段 Base64 仓库密钥不再使用。

项目所有者同日决定按 EULA 2.4.2 随发布二进制内嵌五个字母面，接受未取得 Wiris 书面答复的风险。决策 5 的 2026-12-31 截止与未答复回退不再作为发布门禁。发布包仍不出现独立 `.ttf`，crates.io 源码包仍不含字体，不得单独再分发。

`ci/prepare-fonts.sh` 按 `ci/fonts.sha256` 核对字体，标签发布缺少部署密钥或字体时失败。仓库变量 `EMBED_EUCLID_FONTS` 保留为临时停用开关。
