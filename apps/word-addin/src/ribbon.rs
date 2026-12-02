//! The ribbon the add-in contributes to Word.

/// The ribbon markup returned from `GetCustomUI`.
///
/// The `onAction` values are member names of the add-in object, which Office looks up with
/// `GetIDsOfNames` and calls through `Invoke`; `getImage` names the one callback that answers
/// every button's icon (see [`crate::icons`]). The command surface is the one every add-in shares
/// (ADR 0007): five groups, nineteen commands, in this order. The 公式编号设置 and 重设公式首选项
/// commands are menus here, with the four numbering styles or the four style presets as their
/// entries: Word's object model has no input box to ask with. The modify-break command draws
/// its own small dialog instead, because its values are free text.
///
/// The 浏览 group is document navigation, not a command: it lists the document's own objects and
/// selects them, so it is not part of the shared surface and only this host has it. Its three
/// `dynamicMenu` controls ask `getContent="BrowseContent"` for their entries when opened; the
/// generated entries call [`crate::browse::JUMP_CALLBACK`] and [`crate::browse::STEP_CALLBACK`].
pub const CUSTOM_UI: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<customUI xmlns="http://schemas.microsoft.com/office/2006/01/customui">
  <ribbon>
    <tabs>
      <tab id="MathTypeRsTab" label="MathType-rs">
        <group id="MathTypeRsInsertGroup" label="插入公式">
          <button id="btnInsertInline" label="内联公式" size="large"
                  onAction="InsertInlineEquation" getImage="GetImage"
                  screentip="在光标处插入内联公式"
                  supertip="选区里有 LaTeX 时以它为内容插入公式对象；没有选区时插入空对象并打开编辑器。双击对象可再次编辑。"/>
          <button id="btnInsertDisplay" label="行间公式" size="large"
                  onAction="InsertDisplayEquation" getImage="GetImage"
                  screentip="插入独立成段的公式"
                  supertip="以选区里的 LaTeX 插入公式对象，公式独占一段并居中。"/>
          <button id="btnInsertNumberedRight" label="右编号公式" size="large"
                  onAction="InsertNumberedRightEquation" getImage="GetImage"
                  screentip="插入右侧带编号的公式"
                  supertip="以选区里的 LaTeX 插入公式对象，右侧编号由 SEQ 域生成，按本文档的编号样式显示。"/>
          <button id="btnInsertNumberedLeft" label="左编号公式" size="large"
                  onAction="InsertNumberedLeftEquation" getImage="GetImage"
                  screentip="插入左侧带编号的公式"
                  supertip="以选区里的 LaTeX 插入公式对象，左侧编号由 SEQ 域生成，按本文档的编号样式显示。"/>
        </group>
        <group id="MathTypeRsNumberingGroup" label="编号">
          <button id="btnInsertChapterBreak" label="下一章"
                  onAction="InsertChapterBreak" getImage="GetImage"
                  screentip="插入章复位域"
                  supertip="在光标处插入复位域：章计数加一，公式计数清零，之后更新域时编号按新章重排。"/>
          <button id="btnInsertSectionBreak" label="下一节"
                  onAction="InsertSectionBreak" getImage="GetImage"
                  screentip="插入节复位域"
                  supertip="在光标处插入复位域：节计数加一，公式计数清零，之后更新域时编号按新节重排。"/>
          <button id="btnModifyBreak" label="修改章节断点…"
                  onAction="ModifyBreak" getImage="GetImage"
                  screentip="修改或删除光标前的章节断点"
                  supertip="取光标所在段之前最近的章节断点，在对话框里改它的章号或节号，或删除它。更新域后编号重排。"/>
          <button id="btnCrossReference" label="交叉引用"
                  onAction="InsertCrossReference" getImage="GetImage"
                  screentip="引用最近一个编号"
                  supertip="在光标处插入指向最近一个公式编号的 REF 域（超链接）。编号变化后更新域即同步。"/>
          <menu id="btnNumberEquations" label="公式编号设置"
                  getImage="GetImage"
                  screentip="为整篇文档的公式编号"
                  supertip="选择编号格式为纯序号、章.序号、章.节.序号或按标题重排，结果另存为 &lt;名&gt;-numbered.docx，原文档不变。">
            <button id="btnNumberPlain" label="纯序号（plain）"
                    onAction="NumberingSettingsPlain"/>
            <button id="btnNumberChapter" label="章.序号（chapter）"
                    onAction="NumberingSettingsChapter"/>
            <button id="btnNumberSection" label="章.节.序号（section）"
                    onAction="NumberingSettingsSection"/>
            <button id="btnNumberParagraph" label="按标题重排（paragraph）"
                    onAction="NumberingSettingsParagraph"/>
          </menu>
        </group>
        <group id="MathTypeRsBrowseGroup" label="浏览">
          <dynamicMenu id="btnBrowseEquations" label="公式"
                  getContent="BrowseContent"
                  screentip="在文档的公式之间浏览"
                  supertip="列出正文里的公式，选择条目即跳转并选中，或用上一个、下一个按文档顺序前后移动。"/>
          <dynamicMenu id="btnBrowseNumbers" label="公式编号"
                  getContent="BrowseContent"
                  screentip="在文档的公式编号之间浏览"
                  supertip="列出正文里的公式编号，编号按文档中显示的样子列出，选择条目即跳转并选中。"/>
          <dynamicMenu id="btnBrowseBreaks" label="章节断点"
                  getContent="BrowseContent"
                  screentip="在文档的章节断点之间浏览"
                  supertip="列出正文里的章断点与节断点，选择条目即跳转并选中，隐藏的断点随之显示。"/>
        </group>
        <group id="MathTypeRsEditGroup" label="编辑与转换">
          <button id="btnEditEquation" label="编辑公式"
                  onAction="EditEquation" getImage="GetImage"
                  screentip="编辑选中的公式对象"
                  supertip="把选中的公式对象交给公式编辑器，保存后写回文档。双击对象效果相同。"/>
          <button id="btnCopyEquation" label="复制公式"
                  onAction="CopyEquation" getImage="GetImage"
                  screentip="复制选中的公式对象"
                  supertip="把选中的公式写入系统剪贴板，可直接粘贴到其它程序。"/>
          <button id="btnLatexToEquation" label="转为公式"
                  onAction="ConvertSelectionToEquation" getImage="GetImage"
                  screentip="把选中的 LaTeX 转换为公式"
                  supertip="读取选区中的 LaTeX 源码，用公式核心排版后作为 Word 原生公式插入。"/>
          <button id="btnEquationToLatex" label="转为 LaTeX"
                  onAction="ConvertSelectionToLatex" getImage="GetImage"
                  screentip="把选中的公式转换为 LaTeX"
                  supertip="读取选区中的 Word 公式，写出等价的 LaTeX 源码替换选区。"/>
          <button id="btnToggleTex" label="智能切换"
                  onAction="TeXToggle" getImage="GetImage"
                  screentip="按选区内容双向转换"
                  supertip="选区里是公式就转成 LaTeX，是 LaTeX 就转成公式。"/>
          <button id="btnExportPng" label="导出 PNG"
                  onAction="ExportSelectionPng" getImage="GetImage"
                  screentip="把选中的 LaTeX 渲染成图片"
                  supertip="把选区中的 LaTeX 排版渲染为 PNG，写到文档所在目录。"/>
        </group>
        <group id="MathTypeRsDocumentGroup" label="文档">
          <menu id="btnFormatEquations" label="重设公式首选项…"
                  getImage="GetImage"
                  screentip="重设已有公式对象的首选项"
                  supertip="选择样式预设，把文档里每个公式对象的字号、样式与间距换成该预设，结果另存为 &lt;名&gt;-formatted.docx，原文档不变。">
            <button id="btnFormatDefault" label="默认"
                    onAction="FormatEquationsDefault"/>
            <button id="btnFormatClassic" label="经典 MathType"
                    onAction="FormatEquationsClassic"/>
            <button id="btnFormatCompact" label="紧凑"
                    onAction="FormatEquationsCompact"/>
            <button id="btnFormatLargePrint" label="大字号"
                    onAction="FormatEquationsLargePrint"/>
          </menu>
          <button id="btnBatchConvert" label="批量转换…" size="large"
                  onAction="BatchConvertDocument" getImage="GetImage"
                  screentip="整篇文档的公式批量转换"
                  supertip="读取整篇文档，把每个公式转换为 Office 原生公式（读取失败的公式对象跳过并记录），结果另存为 &lt;名&gt;-converted.docx；有选区时只转换选区内的公式（在选区两侧加书签定位）。"/>
          <button id="btnExportHtml" label="导出网页"
                  onAction="ExportDocumentHtml" getImage="GetImage"
                  screentip="把文档导出为网页"
                  supertip="把整个文档导出为网页目录：公式转为 MathML，图片写入 media/ 子目录，浏览器直接打开。"/>
        </group>
        <group id="MathTypeRsServiceGroup" label="服务">
          <button id="btnCheckBridge" label="检查转换服务"
                  onAction="CheckService" getImage="GetImage"
                  screentip="检查公式服务"
                  supertip="报告公式对象服务器是否已注册，以及本地转换服务（mathtype-rs --serve）是否在响应。"/>
        </group>
      </tab>
    </tabs>
  </ribbon>
</customUI>
"#;

/// Member ids of the object's fixed members, as the host spells them.
///
/// The extensibility ids are the ones the host's type library gives `IDTExtensibility2`; the
/// ribbon is also reachable by name, in case the host looks it up on the dispatch interface.
pub mod dispid {
    /// `DISPID_VALUE`: the default member. A host asking for it is given the add-in object, which
    /// is what `Application.COMAddIns("MathTypeRs.Addin").Object` needs.
    pub const DEFAULT: i32 = 0;

    /// `OnConnection`.
    pub const ON_CONNECTION: i32 = 1;
    /// `OnDisconnection`.
    pub const ON_DISCONNECTION: i32 = 2;
    /// `OnAddInsUpdate`.
    pub const ON_ADD_INS_UPDATE: i32 = 3;
    /// `OnStartupComplete`.
    pub const ON_STARTUP_COMPLETE: i32 = 4;
    /// `OnBeginShutdown`.
    pub const ON_BEGIN_SHUTDOWN: i32 = 5;
    /// `GetCustomUI`.
    pub const GET_CUSTOM_UI: i32 = 6;

    /// `GetImage`, the one callback behind every button's `getImage`.
    pub const GET_IMAGE: i32 = 7;
    /// `BrowseContent`, the one `getContent` behind the three browse menus.
    pub const BROWSE_CONTENT: i32 = 8;
    /// `BrowseJump`, what a generated entry's `onAction` calls.
    pub const BROWSE_JUMP: i32 = 9;
    /// `BrowseStep`, what a generated previous or next entry's `onAction` calls.
    pub const BROWSE_STEP: i32 = 10;

    /// The member id of the ribbon or connection member `name`, if it is one.
    pub fn fixed(name: &str) -> Option<i32> {
        let (name, dispid) = FIXED
            .iter()
            .find(|(member, _)| name.eq_ignore_ascii_case(member))?;
        let _ = name;
        Some(*dispid)
    }

    /// The fixed members of the object, by name.
    const FIXED: [(&str, i32); 11] = [
        ("Object", DEFAULT),
        ("OnConnection", ON_CONNECTION),
        ("OnDisconnection", ON_DISCONNECTION),
        ("OnAddInsUpdate", ON_ADD_INS_UPDATE),
        ("OnStartupComplete", ON_STARTUP_COMPLETE),
        ("OnBeginShutdown", ON_BEGIN_SHUTDOWN),
        ("GetCustomUI", GET_CUSTOM_UI),
        ("GetImage", GET_IMAGE),
        ("BrowseContent", BROWSE_CONTENT),
        ("BrowseJump", BROWSE_JUMP),
        ("BrowseStep", BROWSE_STEP),
    ];
}

#[cfg(test)]
mod tests {
    use super::CUSTOM_UI;

    /// The callbacks the ribbon names, read out of the markup itself.
    fn actions() -> Vec<&'static str> {
        CUSTOM_UI
            .split("onAction=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect()
    }

    /// The label of one element's own open tag (`<menu ... >` or `<button ... /`), the part
    /// before its first `>`, so a menu's children do not leak into the lookup.
    fn label_of(element: &str) -> &str {
        let open = element.split('>').next().expect("an element tag opens");
        open.split("label=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("the element is labelled")
    }

    /// The labels of one group's commands, in markup order. A `<menu>` is one command: its
    /// children are the styles of that one command, counted once under the menu's label.
    fn commands(body: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = body;
        while let Some(at) = rest.find("<menu") {
            out.extend(rest[..at].split("<button").skip(1).map(label_of));
            let end = rest[at..]
                .find("</menu>")
                .map(|at| at + "</menu>".len())
                .expect("a menu closes");
            out.push(label_of(&rest[at..at + end]));
            rest = &rest[at + end..];
        }
        out.extend(rest.split("<button").skip(1).map(label_of));
        out
    }

    /// The labels of each group's commands, in markup order. The 浏览 group is document
    /// navigation, not a command, so it is left out of the shared surface.
    fn groups() -> Vec<(&'static str, Vec<&'static str>)> {
        let mut out = Vec::new();
        let mut rest = CUSTOM_UI;
        while let Some(at) = rest.find("<group") {
            rest = &rest[at..];
            let open_end = rest.find('>').expect("a group tag ends");
            let attributes = &rest[..open_end];
            let group = attributes
                .split("label=\"")
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .expect("a group is labelled");
            let close = rest.find("</group>").expect("a group closes");
            let body = &rest[open_end..close];
            if group != "浏览" {
                out.push((group, commands(body)));
            }
            rest = &rest[close..];
        }
        out
    }

    #[test]
    fn the_ribbon_lists_the_command_surface_in_order() {
        // ADR 0007: the surface every add-in shares.
        assert_eq!(
            groups(),
            [
                (
                    "插入公式",
                    vec!["内联公式", "行间公式", "右编号公式", "左编号公式"]
                ),
                (
                    "编号",
                    vec![
                        "下一章",
                        "下一节",
                        "修改章节断点…",
                        "交叉引用",
                        "公式编号设置"
                    ]
                ),
                (
                    "编辑与转换",
                    vec![
                        "编辑公式",
                        "复制公式",
                        "转为公式",
                        "转为 LaTeX",
                        "智能切换",
                        "导出 PNG"
                    ]
                ),
                ("文档", vec!["重设公式首选项…", "批量转换…", "导出网页"]),
                ("服务", vec!["检查转换服务"]),
            ]
        );
    }

    #[test]
    fn the_browse_group_lists_the_three_navigable_objects() {
        // Navigation, not a command: the group sits between 编号 and 编辑与转换 and holds no
        // buttons of its own, only the three menus whose content the host asks for.
        let start = CUSTOM_UI
            .find("<group id=\"MathTypeRsBrowseGroup\"")
            .expect("the browse group");
        let numbering = CUSTOM_UI
            .find("<group id=\"MathTypeRsNumberingGroup\"")
            .expect("the numbering group");
        let editing = CUSTOM_UI
            .find("<group id=\"MathTypeRsEditGroup\"")
            .expect("the edit group");
        assert!(numbering < start && start < editing);
        let end = start
            + CUSTOM_UI[start..]
                .find("</group>")
                .expect("the group closes");
        let body = &CUSTOM_UI[start..end];
        let tags: Vec<&str> = body
            .split("<dynamicMenu")
            .skip(1)
            .map(|rest| rest.split('>').next().expect("a menu tag ends"))
            .collect();
        let labels: Vec<&str> = tags
            .iter()
            .map(|tag| {
                tag.split("label=\"")
                    .nth(1)
                    .and_then(|rest| rest.split('"').next())
                    .expect("a menu is labelled")
            })
            .collect();
        assert_eq!(labels, ["公式", "公式编号", "章节断点"]);
        for tag in tags {
            assert!(tag.contains("getContent=\"BrowseContent\""), "{tag}");
        }
        for callback in ["BrowseContent", "BrowseJump", "BrowseStep"] {
            assert!(
                super::dispid::fixed(callback).is_some(),
                "{callback} answers no member id"
            );
        }
    }

    #[test]
    fn every_button_names_a_callback_the_object_answers() {
        assert_eq!(
            actions(),
            [
                "InsertInlineEquation",
                "InsertDisplayEquation",
                "InsertNumberedRightEquation",
                "InsertNumberedLeftEquation",
                "InsertChapterBreak",
                "InsertSectionBreak",
                "ModifyBreak",
                "InsertCrossReference",
                "NumberingSettingsPlain",
                "NumberingSettingsChapter",
                "NumberingSettingsSection",
                "NumberingSettingsParagraph",
                "EditEquation",
                "CopyEquation",
                "ConvertSelectionToEquation",
                "ConvertSelectionToLatex",
                "TeXToggle",
                "ExportSelectionPng",
                "FormatEquationsDefault",
                "FormatEquationsClassic",
                "FormatEquationsCompact",
                "FormatEquationsLargePrint",
                "BatchConvertDocument",
                "ExportDocumentHtml",
                "CheckService",
            ]
        );
        for action in actions() {
            assert!(
                crate::commands::Command::from_name(action).is_some(),
                "{action} is not a command"
            );
        }
    }

    #[test]
    fn the_numbering_styles_are_the_menu_of_the_settings_command() {
        // Word's object model has no input box to ask the style with, so the four styles are
        // the menu's entries, each naming its own command.
        let menu = CUSTOM_UI
            .split("<menu id=\"btnNumberEquations\"")
            .nth(1)
            .expect("the settings menu");
        let menu = &menu[..menu.find("</menu>").expect("the settings menu closes")];
        let entries: Vec<(&str, &str)> = menu
            .split("<button")
            .skip(1)
            .map(|entry| {
                let label = label_of(entry);
                let action = entry
                    .split("onAction=\"")
                    .nth(1)
                    .and_then(|rest| rest.split('"').next())
                    .expect("a menu entry names a command");
                (label, action)
            })
            .collect();
        assert_eq!(
            entries.iter().map(|(label, _)| *label).collect::<Vec<_>>(),
            [
                "纯序号（plain）",
                "章.序号（chapter）",
                "章.节.序号（section）",
                "按标题重排（paragraph）"
            ]
        );
        for (_, action) in &entries {
            assert!(
                crate::commands::Command::from_name(action).is_some(),
                "{action} is not a command"
            );
        }
    }

    #[test]
    fn the_style_presets_are_the_menu_of_the_format_command() {
        // Word's object model has no input box to ask the preset with, so the four built-in
        // presets are the menu's entries, each naming its own command.
        let menu = CUSTOM_UI
            .split("<menu id=\"btnFormatEquations\"")
            .nth(1)
            .expect("the format menu");
        let menu = &menu[..menu.find("</menu>").expect("the format menu closes")];
        let entries: Vec<(&str, &str)> = menu
            .split("<button")
            .skip(1)
            .map(|entry| {
                let label = label_of(entry);
                let action = entry
                    .split("onAction=\"")
                    .nth(1)
                    .and_then(|rest| rest.split('"').next())
                    .expect("a menu entry names a command");
                (label, action)
            })
            .collect();
        assert_eq!(
            entries.iter().map(|(label, _)| *label).collect::<Vec<_>>(),
            ["默认", "经典 MathType", "紧凑", "大字号"]
        );
        for (_, action) in &entries {
            assert!(
                crate::commands::Command::from_name(action).is_some(),
                "{action} is not a command"
            );
        }
    }

    #[test]
    fn every_icon_bearing_element_gets_its_image_from_the_shared_callback() {
        // The buttons outside menus and the settings menu itself share the one callback; the
        // menu's entries are plain text lines and draw no icon, so the menu bodies are cut
        // away before the buttons are counted.
        let mut outside_menus = String::new();
        let mut rest = CUSTOM_UI;
        while let Some(at) = rest.find("<menu") {
            outside_menus.push_str(&rest[..at]);
            let end = rest[at..]
                .find("</menu>")
                .map(|at| at + "</menu>".len())
                .expect("a menu closes");
            rest = &rest[at + end..];
        }
        outside_menus.push_str(rest);
        let buttons: Vec<&str> = outside_menus.split("<button").skip(1).collect();
        assert_eq!(buttons.len(), 17);
        for button in buttons {
            assert!(button.contains("getImage=\"GetImage\""), "{button}");
            let id = button
                .split("id=\"")
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .expect("a button has an id");
            assert!(
                crate::icons::ICONS.iter().any(|(name, _)| *name == id),
                "{id} has no icon"
            );
        }
        // Both menus (the numbering styles and the style presets) draw one icon of their own.
        for menu in CUSTOM_UI.split("<menu").skip(1) {
            let open_tag = menu.split('>').next().expect("the menu tag opens");
            assert!(open_tag.contains("getImage=\"GetImage\""), "{open_tag}");
            let id = open_tag
                .split("id=\"")
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .expect("the menu has an id");
            assert!(
                crate::icons::ICONS.iter().any(|(name, _)| *name == id),
                "{id} has no icon"
            );
        }
    }

    #[test]
    fn the_tab_is_labelled_like_the_other_add_ins() {
        assert!(CUSTOM_UI.contains("label=\"MathType-rs\""));
        assert!(
            CUSTOM_UI.contains(r#"xmlns="http://schemas.microsoft.com/office/2006/01/customui""#)
        );
    }

    #[test]
    fn the_markup_is_balanced() {
        let mut stack: Vec<&str> = Vec::new();
        let mut rest = CUSTOM_UI;
        while let Some(at) = rest.find('<') {
            rest = &rest[at..];
            let end = rest.find('>').expect("every tag ends");
            let tag = &rest[1..end];
            rest = &rest[end + 1..];
            if tag.starts_with('?') || tag.starts_with('!') {
                continue;
            }
            if let Some(name) = tag.strip_prefix('/') {
                assert_eq!(
                    stack.pop(),
                    Some(name),
                    "a closing tag matches the last opening one"
                );
            } else if !tag.ends_with('/') {
                stack.push(tag.split_whitespace().next().expect("a tag has a name"));
            }
        }
        assert!(stack.is_empty(), "every element is closed: {stack:?}");
    }
}
