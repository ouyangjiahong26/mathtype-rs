//! The ribbon the add-in contributes to Word.

use mathtype_i18n::Language;

/// The ribbon markup returned from `GetCustomUI`, one file per language next to `Cargo.toml`.
/// The files differ only in the `label`, `screentip` and `supertip` of their controls, which a
/// test keeps true.
///
/// The `onAction` values are member names of the add-in object, which Office looks up with
/// `GetIDsOfNames` and calls through `Invoke`; `getImage` names the one callback that answers
/// every button's icon (see [`crate::icons`]). The command surface is the one every add-in shares
/// (ADR 0007): five groups, nineteen commands, in this order. The Equation Numbering Settings
/// command is a menu here, with the four numbering styles as its entries: Word's object model has
/// no input box to ask with. The modify-break and format commands draw their own dialogs instead,
/// because their values are free text or a combination of choices.
///
/// The Browse group is document navigation, not a command: it lists the document's own objects
/// and selects them, so it is not part of the shared surface and only this host has it. Its three
/// `dynamicMenu` controls ask `getContent="BrowseContent"` for their entries when opened; the
/// generated entries call [`crate::browse::JUMP_CALLBACK`] and [`crate::browse::STEP_CALLBACK`].
const CUSTOM_UI_ZH: &str = include_str!("../ribbon.zh-CN.xml");
const CUSTOM_UI_EN: &str = include_str!("../ribbon.en-US.xml");

/// The ribbon markup in `language`.
pub fn custom_ui_in(language: Language) -> &'static str {
    match language {
        Language::Chinese => CUSTOM_UI_ZH,
        Language::English => CUSTOM_UI_EN,
    }
}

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
    use super::{CUSTOM_UI_EN, CUSTOM_UI_ZH, custom_ui_in};
    use mathtype_i18n::Language;

    /// Both markups, with the language each is selected in.
    const BOTH: [(Language, &str); 2] = [
        (Language::Chinese, CUSTOM_UI_ZH),
        (Language::English, CUSTOM_UI_EN),
    ];

    /// The attributes whose value is text a user reads.
    const TEXT_ATTRIBUTES: [&str; 3] = ["label", "screentip", "supertip"];

    /// The markup with the values of its text attributes removed, and how many it had.
    fn without_texts(markup: &str) -> (String, usize) {
        let mut out = String::with_capacity(markup.len());
        let mut rest = markup;
        let mut texts = 0;
        loop {
            let next = TEXT_ATTRIBUTES
                .iter()
                .filter_map(|name| rest.find(&format!("{name}=\"")))
                .min();
            let Some(at) = next else {
                out.push_str(rest);
                return (out, texts);
            };
            let open = at + rest[at..].find('"').expect("the value opens");
            let close = open + 1 + rest[open + 1..].find('"').expect("the value closes");
            texts += 1;
            out.push_str(&rest[..=open]);
            out.push_str(&rest[close..close + 1]);
            rest = &rest[close + 1..];
        }
    }

    /// The callbacks the ribbon names, read out of the markup itself.
    fn actions(markup: &str) -> Vec<&str> {
        markup
            .split("onAction=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect()
    }

    /// The value of attribute `name` in an element's open tag.
    fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
        tag.split(&format!("{name}=\""))
            .nth(1)
            .and_then(|rest| rest.split('"').next())
    }

    /// The label of one element's own open tag (`<menu ... >` or `<button ... /`), the part
    /// before its first `>`, so a menu's children do not leak into the lookup.
    fn label_of(element: &str) -> &str {
        let open = element.split('>').next().expect("an element tag opens");
        attribute(open, "label").expect("the element is labelled")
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

    /// The labels of each group's commands, in markup order, leaving out the group named
    /// `navigation`, which is document navigation rather than a command.
    fn groups<'a>(markup: &'a str, navigation: &str) -> Vec<(&'a str, Vec<&'a str>)> {
        let mut out = Vec::new();
        let mut rest = markup;
        while let Some(at) = rest.find("<group") {
            rest = &rest[at..];
            let open_end = rest.find('>').expect("a group tag ends");
            let attributes = &rest[..open_end];
            let group = attribute(attributes, "label").expect("a group is labelled");
            let close = rest.find("</group>").expect("a group closes");
            let body = &rest[open_end..close];
            if group != navigation {
                out.push((group, commands(body)));
            }
            rest = &rest[close..];
        }
        out
    }

    #[test]
    fn the_markup_of_each_language_is_its_own_file() {
        for (language, markup) in BOTH {
            assert_eq!(custom_ui_in(language), markup, "{language:?}");
        }
    }

    #[test]
    fn both_languages_carry_the_same_ribbon() {
        // Everything but the wording of a control is the same in both files: the elements, their
        // ids, the callbacks they name and their order. The count of texts is compared too, so a
        // translation that dropped or added a text fails here.
        let (chinese, chinese_texts) = without_texts(CUSTOM_UI_ZH);
        let (english, english_texts) = without_texts(CUSTOM_UI_EN);
        assert_eq!(chinese, english);
        assert_eq!(chinese_texts, english_texts);
        assert_eq!(chinese_texts, 77);
        // A Chinese text copied into the English file is a control that was never translated.
        assert!(
            !CUSTOM_UI_EN
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }

    #[test]
    fn the_equation_insert_buttons_describe_their_equation_kind() {
        fn supertip<'a>(markup: &'a str, id: &str) -> &'a str {
            let needle = format!("<button id=\"{id}\"");
            let start = markup.find(&needle).expect("the button exists");
            let tag = markup[start..]
                .split('>')
                .next()
                .expect("the button tag ends");
            attribute(tag, "supertip").expect("the button has a supertip")
        }

        for id in ["btnInsertInline", "btnInsertDisplay"] {
            let zh = supertip(CUSTOM_UI_ZH, id);
            assert!(zh.contains("MathType 嵌入公式对象"), "{id}: {zh}");
            let en = supertip(CUSTOM_UI_EN, id);
            assert!(
                en.contains("MathType embedded equation object"),
                "{id}: {en}"
            );
        }
        for id in ["btnInsertNumberedRight", "btnInsertNumberedLeft"] {
            let zh = supertip(CUSTOM_UI_ZH, id);
            assert!(zh.contains("Word 原生公式"), "{id}: {zh}");
            assert!(zh.contains("SEQ"), "{id}: {zh}");
            assert!(!zh.contains("公式对象"), "{id}: {zh}");
            let en = supertip(CUSTOM_UI_EN, id);
            assert!(en.contains("Word native equation"), "{id}: {en}");
            assert!(en.contains("SEQ"), "{id}: {en}");
            assert!(!en.contains("equation object"), "{id}: {en}");
        }
    }

    #[test]
    fn the_ribbon_lists_the_command_surface_in_order() {
        // ADR 0007: the surface every add-in shares.
        for (language, markup) in BOTH {
            let navigation = match language {
                Language::Chinese => "浏览",
                Language::English => "Browse",
            };
            let expected: Vec<(&str, Vec<&str>)> = match language {
                Language::Chinese => vec![
                    (
                        "插入公式",
                        vec!["内联公式", "行间公式", "右编号公式", "左编号公式"],
                    ),
                    (
                        "编号",
                        vec![
                            "下一章",
                            "下一节",
                            "修改章节断点…",
                            "交叉引用",
                            "公式编号设置",
                        ],
                    ),
                    (
                        "编辑与转换",
                        vec![
                            "编辑公式",
                            "复制公式",
                            "转为公式",
                            "转为 LaTeX",
                            "智能切换",
                            "导出 PNG",
                        ],
                    ),
                    ("文档", vec!["格式化公式…", "批量转换…", "导出网页"]),
                    ("服务", vec!["检查转换服务"]),
                ],
                Language::English => vec![
                    (
                        "Insert Equation",
                        vec![
                            "Inline Equation",
                            "Display Equation",
                            "Right-numbered Equation",
                            "Left-numbered Equation",
                        ],
                    ),
                    (
                        "Numbering",
                        vec![
                            "Next Chapter",
                            "Next Section",
                            "Modify Chapter/Section Break…",
                            "Cross-reference",
                            "Equation Numbering Settings",
                        ],
                    ),
                    (
                        "Edit and Convert",
                        vec![
                            "Edit Equation",
                            "Copy Equation",
                            "Convert to Equation",
                            "Convert to LaTeX",
                            "Toggle TeX",
                            "Export PNG",
                        ],
                    ),
                    (
                        "Document",
                        vec!["Format Equations…", "Batch Convert…", "Export Web Page"],
                    ),
                    ("Service", vec!["Check Conversion Service"]),
                ],
            };
            assert_eq!(groups(markup, navigation), expected, "{language:?}");
        }
    }

    #[test]
    fn the_browse_group_lists_the_three_navigable_objects() {
        // Navigation, not a command: the group sits between Numbering and Edit and Convert and
        // holds no buttons of its own, only the three menus whose content the host asks for.
        for (language, markup) in BOTH {
            let start = markup
                .find("<group id=\"MathTypeRsBrowseGroup\"")
                .expect("the browse group");
            let numbering = markup
                .find("<group id=\"MathTypeRsNumberingGroup\"")
                .expect("the numbering group");
            let editing = markup
                .find("<group id=\"MathTypeRsEditGroup\"")
                .expect("the edit group");
            assert!(numbering < start && start < editing, "{language:?}");
            let end = start + markup[start..].find("</group>").expect("the group closes");
            let tags: Vec<&str> = markup[start..end]
                .split("<dynamicMenu")
                .skip(1)
                .map(|rest| rest.split('>').next().expect("a menu tag ends"))
                .collect();
            let labels: Vec<&str> = tags
                .iter()
                .map(|tag| attribute(tag, "label").expect("a menu is labelled"))
                .collect();
            let expected = match language {
                Language::Chinese => ["公式", "公式编号", "章节断点"],
                Language::English => ["Equations", "Equation Numbers", "Chapter/Section Breaks"],
            };
            assert_eq!(labels, expected, "{language:?}");
            for tag in tags {
                assert!(tag.contains("getContent=\"BrowseContent\""), "{tag}");
            }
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
        for (_, markup) in BOTH {
            assert_eq!(
                actions(markup),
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
                    "FormatEquations",
                    "BatchConvertDocument",
                    "ExportDocumentHtml",
                    "CheckService",
                ]
            );
            for action in actions(markup) {
                assert!(
                    crate::commands::Command::from_name(action).is_some(),
                    "{action} is not a command"
                );
            }
        }
    }

    #[test]
    fn the_numbering_styles_are_the_menu_of_the_settings_command() {
        // Word's object model has no input box to ask the style with, so the four styles are
        // the menu's entries, each naming its own command.
        let styles = [
            (
                Language::Chinese,
                [
                    "纯序号（plain）",
                    "章.序号（chapter）",
                    "章.节.序号（section）",
                    "按标题重排（paragraph）",
                ],
            ),
            (
                Language::English,
                [
                    "Sequence number only (plain)",
                    "Chapter.number (chapter)",
                    "Chapter.section.number (section)",
                    "Renumber by heading (paragraph)",
                ],
            ),
        ];
        for (language, labels) in styles {
            let markup = custom_ui_in(language);
            let menu = markup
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
                labels,
                "{language:?}"
            );
            for (_, action) in &entries {
                assert!(
                    crate::commands::Command::from_name(action).is_some(),
                    "{action} is not a command"
                );
            }
        }
    }

    #[test]
    fn the_format_command_is_a_single_button() {
        // The scope, source and preset are asked in a dialog; the ribbon only needs one button.
        for (language, label) in [
            (Language::Chinese, "格式化公式…"),
            (Language::English, "Format Equations…"),
        ] {
            let markup = custom_ui_in(language);
            assert!(!markup.contains("<menu id=\"btnFormatEquations\""));
            let start = markup
                .find("<button id=\"btnFormatEquations\"")
                .expect("the format button");
            let tag = markup[start..]
                .split('>')
                .next()
                .expect("the button tag ends");
            assert!(tag.contains(&format!("label=\"{label}\"")), "{tag}");
            assert!(tag.contains("onAction=\"FormatEquations\""), "{tag}");
            assert!(
                crate::commands::Command::from_name("FormatEquations").is_some(),
                "the button names a command"
            );
        }
    }

    #[test]
    fn every_icon_bearing_element_gets_its_image_from_the_shared_callback() {
        // The buttons outside menus and the settings menu itself share the one callback; the
        // menu's entries are plain text lines and draw no icon, so the menu bodies are cut
        // away before the buttons are counted.
        for (_, markup) in BOTH {
            let mut outside_menus = String::new();
            let mut rest = markup;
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
            assert_eq!(buttons.len(), 18);
            for button in buttons {
                let open_tag = button.split('>').next().expect("a button tag ends");
                assert!(open_tag.contains("getImage=\"GetImage\""), "{open_tag}");
                let id = attribute(open_tag, "id").expect("a button has an id");
                assert!(
                    crate::icons::ICONS.iter().any(|(name, _)| *name == id),
                    "{id} has no icon"
                );
            }
            // The numbering styles menu draws one icon of its own.
            for menu in markup.split("<menu").skip(1) {
                let open_tag = menu.split('>').next().expect("the menu tag opens");
                assert!(open_tag.contains("getImage=\"GetImage\""), "{open_tag}");
                let id = attribute(open_tag, "id").expect("the menu has an id");
                assert!(
                    crate::icons::ICONS.iter().any(|(name, _)| *name == id),
                    "{id} has no icon"
                );
            }
        }
    }

    #[test]
    fn the_tab_is_labelled_like_the_other_add_ins() {
        for (_, markup) in BOTH {
            assert!(markup.contains("label=\"MathType-rs\""));
            assert!(
                markup.contains(r#"xmlns="http://schemas.microsoft.com/office/2006/01/customui""#)
            );
        }
    }

    #[test]
    fn the_markup_is_balanced() {
        for (_, markup) in BOTH {
            let mut stack: Vec<&str> = Vec::new();
            let mut rest = markup;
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
}
