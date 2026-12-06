# ADR 0020：界面文字跟随系统显示语言，中文与英文各一套资源

日期：2026-12-06 · 状态：已接受

## 背景

到 1.2.0 为止，用户读到的文字都是源码里的中文字面量。编辑器的菜单、对话框与状态栏，命令行的帮助与报错，Word、WPS 与 LibreOffice 三个加载项的功能区与提示，Windows 安装向导的脚本文案，都只有中文。只有 LibreOffice 的 `Addons.xcu` 给标题配了英文。系统显示语言不是中文的用户打开的是全中文的界面，命令行报错也读不懂。

issue #198 要求把这些文字搬进语言资源，至少提供中文与英文两套，两套逐条对应。改动受四条约束。WPS 的 JS 加载项不保证运行时的功能区标签回调，功能区文件是静态的。三个加载项共用一套 19 条的命令面（ADR 0007），同一语言下三家的分组与命令名必须一致。14 个库 crate 的公开 API 已冻结（ADR 0014），样式预设的名称是数据，不能跟着界面语言变。安装向导由 Inno Setup 编译，它的官方安装包不带简体中文语言文件。

## 决策

1. 语言跟随系统显示语言，主语言是中文就用中文，否则用英文。判定顺序在 `apps/i18n` 的 `system_language`：环境变量 `LC_ALL`、`LC_MESSAGES`、`LANG` 中第一个设了非空值的先算，主语言标签是 `zh` 即为中文。三者都没设时，Windows 取 `GetUserDefaultUILanguage` 的主语言标识 0x04，其它系统取英文。LibreOffice 加载项的 `i18n.py` 与 WPS 的 `install-linux.sh` 用同一顺序。两处只看界面语言：WPS 的 `install.ps1` 取 `Get-UICulture`，安装向导用 Inno Setup 自己的语言匹配，它取用户界面语言，繁体中文系统落到英文。

2. 不提供手动切换。没有设置项，也没有命令行参数。改系统显示语言后，编辑器、Word 加载项与 LibreOffice 加载项在下一次启动时跟着变，WPS 加载项与安装向导的例外见“后果”。

3. Rust 侧的资源分两层。`apps/i18n`（包名 `mathtype-i18n`）负责选语言、查表与填 `{name}` 占位符，不随 crate 发布。编辑器的表在 `apps/mathtype/src/i18n`，Word 加载项的表在 `apps/word-addin/src/i18n`，各有一个 `Text` 枚举、`zh::TEXT` 与 `en::TEXT` 两张表，表按枚举顺序逐行对应。调用处写 `t!(Text::MenuFile)`，带参数时写 `t!(Text::StatusSavedTo, path = path.display())`。格式说明不进文案，由调用处先格式化参数。`main` 与加载项的宿主入口先调用 `init` 再输出。

4. 功能区标记按语言各放一份完整文件。Word 是 `apps/word-addin/ribbon.zh-CN.xml` 与 `ribbon.en-US.xml`，`GetCustomUI` 按已选定的语言返回。WPS 是 `apps/wps-addin/ribbon.zh-CN.xml` 与 `ribbon.en-US.xml`，安装脚本按系统语言选一份，装成 WPS 只认的 `ribbon.xml`，同时把语言写进两份 `main.js`，`main.js` 里的 `MESSAGES` 按它取文案。

5. LibreOffice 加载项的文案在 `mathtyper/i18n.py` 的 `MESSAGES`。功能区标题原本就在 `Addons.xcu` 里按 `zh-CN` 与 `en` 两个语言标记各存一份，保持不动：其它界面语言按 LibreOffice 的兜底顺序取 `en` 的值，它不读 `x-default`。内置样式预设在对话框里显示本地化名称，交给编辑器时用 id（`default`、`classic`、`compact`、`large-print`），Word 加载项的 `builtin_id` 负责换算。

6. Windows 安装向导用 Inno Setup 的 `[Languages]` 列出英文与简体中文，`ShowLanguageDialog=no`，`UsePreviousLanguage=no`，向导自己的六条文案放进 `[CustomMessages]`。简体中文语言文件 `installer/windows/ChineseSimplified.isl` 随仓库分发，取自 Inno Setup 标签 is-6_7_1 的官方文件，因为 Inno Setup 的官方安装包不带简体中文语言文件，CI 用 chocolatey 装的就是它。Inno Setup License 要求再分发源文件时保留许可条件全文，原文收在 `third-party-licenses/Inno-Setup-License.txt`。

7. 两套资源的对应关系由测试保证，缺一条、多一条或占位符不一致都失败。编辑器是 `cargo test -p mathtype-rs` 的 `i18n::tests::both_languages_carry_the_same_entries`，Word 加载项是 `cargo test -p mathtype-word-addin` 里的同名测试与 `ribbon::tests::both_languages_carry_the_same_ribbon`，WPS 是 `node --test apps/wps-addin/main.test.js` 里比较两套词典与两份功能区的测试，LibreOffice 是 `test_i18n.py` 的 `test_both_languages_carry_the_same_keys`。`test_command_surface_parity.py` 另外按语言核对三个加载项的分组与命令名。

8. 范围只限用户读到的文字。文件格式的头（公式库、小条、设置文件的头注释）、间距样张的示例公式、样式预设的名称是数据，不翻译。原本就是英文的文字保持英文：基础转换的报错、`export-html` 与 `--edit` 的输出、转换桥的诊断日志、代码注释。批量转换与格式化公式写出的报告文件保持中文：它由库 crate `mt-batch` 的 `to_text` 生成，既不是帮助也不是报错，库 crate 的公开 API 已冻结（ADR 0014），不在这期的范围。OLE 对象服务器在非 Windows 系统上的入口只为让工作区构建通过，它向标准错误打印的那句说明不随任何产物分发，保持原样。

## 备选方案

- 提供手动切换（设置项或命令行参数）：每个宿主要各做一个入口，Word 与 WPS 的功能区标签在运行时改不了，用户改了系统语言后还要记得改应用里的设置。
- 用 gettext 或 Fluent 这类本地化库：要新增依赖，文案搬进 `.po` 或 `.ftl` 文件后键写错要到运行时才发现，而枚举键写错编译不过。
- 编辑器、Word 加载项与 OLE 对象服务器各写一份选语言与查表的代码：三份判定规则会随时间漂移，所以抽成 `apps/i18n`，只让各自的表分开。
- WPS 功能区用 `getLabel` 回调在运行时切语言：WPS 各版本对分组与标签页的 `getLabel` 支持不一，金山的 `wpsjs` 模板只在按钮上用它，公开的加载项也有注明部分 WPS 不支持，所以改成安装时选文件。
- 编辑器与 Word 加载项共用一张表：两边重合的文字很少，共用会让加载项带上编辑器的全部文字。

## 后果

- 新增一条界面文字要改三处：枚举、中文表、英文表。漏掉一处，上面第 7 条的测试失败并指出是哪一条。
- WPS 加载项的语言在安装时固定。系统显示语言改变后，要重新运行 `install.ps1` 或 `install-linux.sh`。
- 繁体中文 Windows 上不一致：编辑器、Word 加载项、WPS 加载项与 LibreOffice 加载项按主语言 `zh` 显示中文资源，Windows 安装向导因 Inno Setup 排除简繁混选而显示英文。中文资源只有简体一套。
- 英文文案比中文长，布局没有自动化测试。在 1280 px 宽的屏幕上看过：Word 把 Browse、Edit and Convert 与 Document 三组折叠成按钮，点开才看到里面的命令。WPS 不折叠，功能区右缘出滚动箭头，Document 与 Service 两组要滚动才看得到。Word 的格式化对话框放得下。更宽的屏幕、编辑器的各个面板没有逐个看。
- 批量转换与格式化公式的报告文件仍是中文（第 8 条），英文用户读到的状态栏提示是英文，报告文件不是。
- 宿主自己的界面语言可以和 Windows 显示语言不同。核对用的机器 Windows 是英文显示语言，Word 与 WPS 是中文界面，两个加载项按第 1 条显示英文，夹在中文的宿主里。加载项要不要改跟宿主的界面语言，这里没有决定。
- 编辑器的集成测试断言中文消息，所以起子进程时固定 `LC_ALL=zh_CN.UTF-8`。单元测试不调用 `init`，看到的是中文。
- `docs/architecture.md` 的 crate 地图多一行 `apps/i18n`。ADR 0007 的“后果”补一条：命令面的标签按语言各有一套，一致性测试按语言分别比对。
