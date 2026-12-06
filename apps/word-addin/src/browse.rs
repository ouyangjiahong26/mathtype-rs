//! The browse menus' host-independent part.
//!
//! The three categories, how their entries are labelled and tagged, the menu markup the host
//! opens, and which entry a step lands on. Everything here is data in and data out, so the
//! tests run on any host; the Word object model lives in `browse_word`.

use mt_numbering::FieldKind;

use crate::i18n::{Text, t};

/// The generated menu item's `onAction` when it jumps to an entry.
pub const JUMP_CALLBACK: &str = "BrowseJump";
/// The generated menu item's `onAction` when it steps to the previous or next entry.
pub const STEP_CALLBACK: &str = "BrowseStep";

/// The namespace every custom UI fragment declares.
const CUSTOM_UI_NAMESPACE: &str = "http://schemas.microsoft.com/office/2006/01/customui";

/// The three kinds of document objects the browse menus list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// Every formula in the main text story.
    Equations,
    /// Every equation number, as the `ZEqnNum` bookmark around it.
    Numbers,
    /// Every chapter or section break paragraph.
    Breaks,
}

impl Category {
    /// The key the tags and the generated control ids carry.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Equations => "equations",
            Self::Numbers => "numbers",
            Self::Breaks => "breaks",
        }
    }

    /// The prefix of the generated control ids, unique among the three menus.
    pub const fn id_prefix(self) -> &'static str {
        match self {
            Self::Equations => "browseEquations",
            Self::Numbers => "browseNumbers",
            Self::Breaks => "browseBreaks",
        }
    }

    /// The id of the ribbon menu control that opens this category.
    pub const fn control_id(self) -> &'static str {
        match self {
            Self::Equations => "btnBrowseEquations",
            Self::Numbers => "btnBrowseNumbers",
            Self::Breaks => "btnBrowseBreaks",
        }
    }

    /// The label of the step that goes to the previous entry.
    pub fn previous_label(self) -> &'static str {
        match self {
            Self::Equations => t!(Text::BrowsePreviousEquation),
            Self::Numbers => t!(Text::BrowsePreviousNumber),
            Self::Breaks => t!(Text::BrowsePreviousBreak),
        }
    }

    /// The label of the step that goes to the next entry.
    pub fn next_label(self) -> &'static str {
        match self {
            Self::Equations => t!(Text::BrowseNextEquation),
            Self::Numbers => t!(Text::BrowseNextNumber),
            Self::Breaks => t!(Text::BrowseNextBreak),
        }
    }

    /// The disabled line an empty menu shows.
    pub fn empty_label(self) -> &'static str {
        match self {
            Self::Equations => t!(Text::BrowseNoEquations),
            Self::Numbers => t!(Text::BrowseNoNumbers),
            Self::Breaks => t!(Text::BrowseNoBreaks),
        }
    }

    /// The category a menu control id names.
    pub fn from_control_id(id: &str) -> Option<Self> {
        [Self::Equations, Self::Numbers, Self::Breaks]
            .into_iter()
            .find(|category| category.control_id() == id)
    }

    /// The category a tag key names.
    fn from_key(key: &str) -> Option<Self> {
        [Self::Equations, Self::Numbers, Self::Breaks]
            .into_iter()
            .find(|category| category.key() == key)
    }
}

/// One entry of a browse menu, with where it sits in the host's character offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The offset the entry starts at.
    pub start: i32,
    /// The offset just past the entry.
    pub end: i32,
    /// The line the menu shows.
    pub label: String,
}

/// The direction a step moves in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Toward the start of the document, wrapping to the last entry.
    Previous,
    /// Toward the end of the document, wrapping to the first entry.
    Next,
}

/// What a tag says to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Jump to the entry at this index of the freshly enumerated list.
    Jump(usize),
    /// Step from the current selection.
    Step(Step),
}

/// The tag of a jump to `index`.
pub fn jump_tag(category: Category, index: usize) -> String {
    format!("{}:{index}", category.key())
}

/// The tag of a step.
pub fn step_tag(category: Category, step: Step) -> String {
    let direction = match step {
        Step::Previous => -1,
        Step::Next => 1,
    };
    format!("{}:{direction}", category.key())
}

/// The category and action a tag names, or `None` when it names neither.
pub fn parse_tag(tag: &str) -> Option<(Category, Action)> {
    let (key, payload) = tag.split_once(':')?;
    let category = Category::from_key(key)?;
    let action = match payload {
        "-1" => Action::Step(Step::Previous),
        "1" => Action::Step(Step::Next),
        digits => Action::Jump(digits.parse().ok()?),
    };
    Some((category, action))
}

/// The label of the `index`-th formula, one-based.
pub fn equation_label(index: usize) -> String {
    t!(Text::BrowseEquation, number = index + 1)
}

/// The label of the `index`-th number: the text of its bookmark, or the order when that is empty.
pub fn number_label(display: &str, index: usize) -> String {
    let display = display.trim();
    if display.is_empty() {
        t!(Text::BrowseNumber, number = index + 1)
    } else {
        t!(Text::BrowseNumberText, display = display)
    }
}

/// The counters a break paragraph sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BreakMark {
    /// The chapter counter the paragraph resets to.
    pub chapter: Option<usize>,
    /// The section counter the paragraph resets to.
    pub section: Option<usize>,
}

impl BreakMark {
    /// The mark a paragraph's field kinds add up to, or `None` when none of them is a break.
    pub fn of(kinds: &[FieldKind]) -> Option<Self> {
        let mut mark = Self::default();
        let mut is_break = false;
        for kind in kinds {
            match kind {
                FieldKind::ChapterBreak(value) => {
                    mark.chapter = Some(*value);
                    is_break = true;
                }
                FieldKind::SectionBreak(value) => {
                    mark.section = Some(*value);
                    is_break = true;
                }
                FieldKind::EquationSection => is_break = true,
                FieldKind::Number => {}
            }
        }
        is_break.then_some(mark)
    }
}

/// The label of the `index`-th break paragraph.
pub fn break_label(mark: BreakMark, index: usize) -> String {
    match (mark.chapter, mark.section) {
        (Some(chapter), Some(section)) => t!(
            Text::BrowseChapterSectionBreak,
            chapter = chapter,
            section = section
        ),
        (Some(chapter), None) => t!(Text::BrowseChapterBreak, chapter = chapter),
        (None, Some(section)) => t!(Text::BrowseSectionBreak, section = section),
        (None, None) => t!(Text::BrowseBreak, number = index + 1),
    }
}

/// Whether a `ProgID` names an equation object the browse list includes.
pub fn is_equation_prog_id(id: &str) -> bool {
    id.starts_with("MathTypeRs")
        || id.eq_ignore_ascii_case("Equation.DSMT4")
        || id.eq_ignore_ascii_case("Equation.3")
}

/// Whether a bookmark name is one of MathType's equation numbers.
pub fn is_number_bookmark(name: &str) -> bool {
    name.strip_prefix(mt_numbering::BOOKMARK_PREFIX)
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit()))
}

/// The entry a step from `selection` lands on, wrapping at both ends.
///
/// A selection that sits inside an entry steps from that entry. Any other selection, including
/// one that spans several entries, lands on the first entry after it or the last one before it.
pub fn step_index(entries: &[Entry], selection: (i32, i32), step: Step) -> Option<usize> {
    if entries.is_empty() {
        return None;
    }
    let last = entries.len() - 1;
    let (start, end) = selection;
    let inside = entries.iter().position(|entry| {
        entry.start <= start && (entry.end > end || (entry.end == end && entry.start == start))
    });
    let index = if let Some(at) = inside {
        match step {
            Step::Next => (at + 1) % entries.len(),
            Step::Previous => (at + last) % entries.len(),
        }
    } else {
        match step {
            Step::Next => entries.iter().position(|entry| entry.start > end),
            Step::Previous => entries.iter().rposition(|entry| entry.end <= start),
        }
        .unwrap_or(match step {
            Step::Next => 0,
            Step::Previous => last,
        })
    };
    Some(index)
}

/// The custom UI markup of one browse menu, as the host asks for it when the menu opens.
pub fn menu_xml(category: Category, entries: &[Entry]) -> String {
    let prefix = category.id_prefix();
    let mut xml = format!("<menu xmlns=\"{CUSTOM_UI_NAMESPACE}\">");
    xml.push_str(&button(
        &format!("{prefix}Previous"),
        category.previous_label(),
        Some((STEP_CALLBACK, &step_tag(category, Step::Previous))),
    ));
    xml.push_str(&button(
        &format!("{prefix}Next"),
        category.next_label(),
        Some((STEP_CALLBACK, &step_tag(category, Step::Next))),
    ));
    xml.push_str(&format!("<menuSeparator id=\"{prefix}Separator\"/>"));
    if entries.is_empty() {
        xml.push_str(&button(
            &format!("{prefix}Empty"),
            category.empty_label(),
            None,
        ));
    } else {
        for (index, entry) in entries.iter().enumerate() {
            xml.push_str(&button(
                &format!("{prefix}{index}"),
                &entry.label,
                Some((JUMP_CALLBACK, &jump_tag(category, index))),
            ));
        }
    }
    xml.push_str("</menu>");
    xml
}

/// The menu a category shows when the document could not be read.
pub fn unavailable_menu_xml(category: Category) -> String {
    let prefix = category.id_prefix();
    format!(
        "<menu xmlns=\"{CUSTOM_UI_NAMESPACE}\"><button id=\"{prefix}Unavailable\" \
         label=\"{}\" enabled=\"false\"/></menu>",
        escape(t!(Text::BrowseUnavailable))
    )
}

/// One button of a generated menu; without an action it is a disabled line.
fn button(id: &str, label: &str, action: Option<(&str, &str)>) -> String {
    match action {
        Some((action, tag)) => format!(
            "<button id=\"{id}\" label=\"{}\" onAction=\"{action}\" tag=\"{}\"/>",
            escape(label),
            escape(tag)
        ),
        None => format!(
            "<button id=\"{id}\" label=\"{}\" enabled=\"false\"/>",
            escape(label)
        ),
    }
}

/// The text with the characters an XML attribute cannot carry replaced.
///
/// Besides the markup characters, a host's display text can hold control characters: Word's
/// `Range.Text` ends table cells with U+0007 and paragraphs with U+000D. U+0007 is not a legal
/// XML character, and U+000D is normalised to a space inside an attribute, so both become spaces
/// before the label reaches the markup.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            ch if ch.is_control() => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(start: i32, end: i32, label: &str) -> Entry {
        Entry {
            start,
            end,
            label: label.to_string(),
        }
    }

    #[test]
    fn the_three_categories_are_told_apart_by_key_and_control_id() {
        for category in [Category::Equations, Category::Numbers, Category::Breaks] {
            assert_eq!(
                Category::from_control_id(category.control_id()),
                Some(category)
            );
            assert_eq!(Category::from_key(category.key()), Some(category));
        }
        assert_eq!(Category::from_control_id("btnInsertInline"), None);
        assert_eq!(Category::from_control_id(""), None);
    }

    #[test]
    fn a_tag_round_trips_through_its_text() {
        for category in [Category::Equations, Category::Numbers, Category::Breaks] {
            assert_eq!(
                parse_tag(&jump_tag(category, 7)),
                Some((category, Action::Jump(7)))
            );
            assert_eq!(
                parse_tag(&step_tag(category, Step::Previous)),
                Some((category, Action::Step(Step::Previous)))
            );
            assert_eq!(
                parse_tag(&step_tag(category, Step::Next)),
                Some((category, Action::Step(Step::Next)))
            );
        }
        assert_eq!(parse_tag("equations"), None);
        assert_eq!(parse_tag("equations:x"), None);
        assert_eq!(parse_tag("equations:-2"), None);
        assert_eq!(parse_tag("other:0"), None);
    }

    #[test]
    fn the_menu_lists_the_steps_first_and_then_the_entries() {
        let xml = menu_xml(
            Category::Equations,
            &[entry(10, 20, "公式 1"), entry(30, 40, "公式 2")],
        );
        assert!(xml.starts_with(&format!("<menu xmlns=\"{CUSTOM_UI_NAMESPACE}\">")));
        assert!(xml.contains("label=\"上一个公式\" onAction=\"BrowseStep\" tag=\"equations:-1\""));
        assert!(xml.contains("label=\"下一个公式\" onAction=\"BrowseStep\" tag=\"equations:1\""));
        assert!(xml.contains("label=\"公式 1\" onAction=\"BrowseJump\" tag=\"equations:0\""));
        assert!(xml.contains("label=\"公式 2\" onAction=\"BrowseJump\" tag=\"equations:1\""));
        assert!(xml.contains("<menuSeparator id=\"browseEquationsSeparator\"/>"));
        assert!(xml.ends_with("</menu>"));
        assert!(!xml.contains("enabled=\"false\""), "{xml}");
    }

    #[test]
    fn an_empty_menu_carries_one_disabled_line() {
        let xml = menu_xml(Category::Breaks, &[]);
        assert!(xml.contains("label=\"（文档里没有断点）\" enabled=\"false\""));
        assert!(!xml.contains("BrowseJump"), "{xml}");
        assert!(
            xml.contains("BrowseStep"),
            "the steps stay available: {xml}"
        );
    }

    #[test]
    fn labels_are_escaped_into_the_markup() {
        let xml = menu_xml(Category::Numbers, &[entry(0, 1, "编号 \"<&>\"")]);
        assert!(
            xml.contains("label=\"编号 &quot;&lt;&amp;&gt;&quot;\""),
            "{xml}"
        );
    }

    #[test]
    fn control_characters_in_a_label_become_spaces() {
        // `Range.Text` ends table cells with U+0007, which is not legal XML, and paragraphs
        // with U+000D, which an attribute normalises to a space.
        let xml = menu_xml(Category::Numbers, &[entry(0, 1, "编号 \u{7}(1)\r")]);
        assert!(xml.contains("label=\"编号  (1) \""), "{xml}");
        assert!(!xml.chars().any(char::is_control), "{xml}");
    }

    #[test]
    fn an_unreadable_document_gets_a_disabled_menu() {
        let xml = unavailable_menu_xml(Category::Numbers);
        assert!(xml.contains("label=\"（无法读取文档）\" enabled=\"false\""));
        assert!(xml.starts_with("<menu xmlns="));
    }

    #[test]
    fn the_labels_name_the_object_and_what_it_shows() {
        assert_eq!(equation_label(0), "公式 1");
        assert_eq!(number_label("(2.1)", 0), "编号 (2.1)");
        assert_eq!(number_label("   ", 4), "编号 5");
        assert_eq!(
            break_label(
                BreakMark {
                    chapter: Some(2),
                    section: Some(1)
                },
                0
            ),
            "章断点 2（第 1 节）"
        );
        assert_eq!(
            break_label(
                BreakMark {
                    chapter: Some(3),
                    section: None
                },
                0
            ),
            "章断点 3"
        );
        assert_eq!(
            break_label(
                BreakMark {
                    chapter: None,
                    section: Some(4)
                },
                0
            ),
            "节断点 4"
        );
        assert_eq!(break_label(BreakMark::default(), 2), "章节断点 3");
    }

    #[test]
    fn a_paragraphs_field_kinds_add_up_to_one_break_mark() {
        assert_eq!(BreakMark::of(&[FieldKind::Number]), None);
        assert_eq!(
            BreakMark::of(&[FieldKind::ChapterBreak(4), FieldKind::Number]),
            Some(BreakMark {
                chapter: Some(4),
                section: None
            })
        );
        assert_eq!(
            BreakMark::of(&[
                FieldKind::EquationSection,
                FieldKind::ChapterBreak(2),
                FieldKind::SectionBreak(3)
            ]),
            Some(BreakMark {
                chapter: Some(2),
                section: Some(3)
            })
        );
        assert_eq!(
            BreakMark::of(&[FieldKind::EquationSection]),
            Some(BreakMark::default())
        );
    }

    #[test]
    fn only_the_equation_carriers_are_listed() {
        assert!(is_equation_prog_id("MathTypeRs.Equation.1"));
        assert!(is_equation_prog_id("Equation.DSMT4"));
        assert!(is_equation_prog_id("equation.dsmt4"));
        assert!(is_equation_prog_id("Equation.3"));
        assert!(!is_equation_prog_id("Excel.Sheet.12"));
        assert!(!is_equation_prog_id("Word.Picture.8"));
        assert!(is_number_bookmark("ZEqnNum100000"));
        assert!(!is_number_bookmark("ZEqnNum"));
        assert!(!is_number_bookmark("ZEqnNum12x"));
        assert!(!is_number_bookmark("_Toc123"));
    }

    #[test]
    fn a_step_from_inside_an_entry_moves_to_its_neighbour() {
        let entries = [
            entry(10, 20, "公式 1"),
            entry(30, 40, "公式 2"),
            entry(50, 60, "公式 3"),
        ];
        // The selection is exactly the second entry.
        assert_eq!(step_index(&entries, (30, 40), Step::Next), Some(2));
        assert_eq!(step_index(&entries, (30, 40), Step::Previous), Some(0));
        // The caret sits inside it.
        assert_eq!(step_index(&entries, (35, 35), Step::Next), Some(2));
        assert_eq!(step_index(&entries, (35, 35), Step::Previous), Some(0));
        // The caret sits at its leading edge.
        assert_eq!(step_index(&entries, (30, 30), Step::Next), Some(2));
        assert_eq!(step_index(&entries, (30, 30), Step::Previous), Some(0));
    }

    #[test]
    fn a_step_between_entries_lands_on_the_neighbouring_one() {
        let entries = [
            entry(10, 20, "公式 1"),
            entry(30, 40, "公式 2"),
            entry(50, 60, "公式 3"),
        ];
        assert_eq!(step_index(&entries, (22, 22), Step::Next), Some(1));
        assert_eq!(step_index(&entries, (22, 22), Step::Previous), Some(0));
        assert_eq!(step_index(&entries, (0, 0), Step::Next), Some(0));
        assert_eq!(step_index(&entries, (70, 70), Step::Previous), Some(2));
    }

    #[test]
    fn a_step_from_the_ends_wraps_around() {
        let entries = [entry(10, 20, "公式 1"), entry(30, 40, "公式 2")];
        assert_eq!(step_index(&entries, (10, 20), Step::Previous), Some(1));
        assert_eq!(step_index(&entries, (30, 40), Step::Next), Some(0));
        assert_eq!(step_index(&entries, (0, 0), Step::Previous), Some(1));
        assert_eq!(step_index(&entries, (90, 90), Step::Next), Some(0));
    }

    #[test]
    fn a_selection_spanning_entries_steps_past_the_whole_span() {
        let entries = [
            entry(10, 20, "公式 1"),
            entry(30, 40, "公式 2"),
            entry(50, 60, "公式 3"),
        ];
        assert_eq!(step_index(&entries, (25, 35), Step::Next), Some(2));
        assert_eq!(step_index(&entries, (25, 35), Step::Previous), Some(0));
        // A caret just past the second entry steps over it.
        assert_eq!(step_index(&entries, (40, 40), Step::Next), Some(2));
        assert_eq!(step_index(&entries, (40, 40), Step::Previous), Some(1));
    }

    #[test]
    fn stepping_an_empty_list_lands_nowhere() {
        assert_eq!(step_index(&[], (0, 0), Step::Next), None);
        assert_eq!(step_index(&[], (0, 0), Step::Previous), None);
    }
}
