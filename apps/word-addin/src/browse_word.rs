//! The Word side of the browse menus.
//!
//! Enumerates the live document's formulas, equation numbers and chapter/section breaks,
//! selects an entry, and answers the ribbon callbacks behind the “浏览” group. The labels,
//! tags and menu markup are host-independent and live in [`crate::browse`].

use std::collections::BTreeMap;

use mt_numbering::FieldKind;

use crate::browse::{self, Action, BreakMark, Category, Entry};
use crate::com::{Object, Variant};
use crate::commands::{Outcome, failed};
use crate::i18n::{Text, t};
use crate::word;

/// One listed object and the range that selects it.
struct Listed {
    /// What the menu shows and where the entry sits.
    entry: Entry,
    /// The range the host selects when the entry is chosen.
    range: Object,
}

/// The menu content for the control the host is opening, as `getContent` returns it.
///
/// A failure to read the document becomes a menu with one disabled line, so opening the menu
/// never fails outright; the reason goes to the status bar.
pub fn content(application: &Object, control: &Object) -> String {
    let category = control
        .get_string("Id")
        .ok()
        .and_then(|id| Category::from_control_id(&id));
    let Some(category) = category else {
        return browse::unavailable_menu_xml(Category::Equations);
    };
    match list(application, category) {
        Ok(listed) => browse::menu_xml(
            category,
            &listed
                .into_iter()
                .map(|listed| listed.entry)
                .collect::<Vec<_>>(),
        ),
        Err(reason) => {
            let _ = application.put_string("StatusBar", &t!(Text::StatusReason, reason = reason));
            browse::unavailable_menu_xml(category)
        }
    }
}

/// Runs the jump or step a clicked menu entry's tag names.
pub fn act(application: &Object, control: &Object) -> Outcome {
    let tag = control
        .get_string("Tag")
        .map_err(failed("the browse entry could not be read"))?;
    let (category, action) =
        browse::parse_tag(&tag).ok_or_else(|| format!("unknown browse entry {tag}"))?;
    let listed = list(application, category)?;
    let index = match action {
        Action::Jump(index) => {
            if index >= listed.len() {
                return Err("the document changed since the menu opened".to_string());
            }
            index
        }
        Action::Step(step) => {
            let selection =
                word::selection(application).map_err(failed("the selection could not be read"))?;
            let (start, end) = offsets(&selection)?;
            let entries: Vec<Entry> = listed.iter().map(|listed| listed.entry.clone()).collect();
            browse::step_index(&entries, (start, end), step)
                .ok_or_else(|| "the document holds no entries of this kind".to_string())?
        }
    };
    let chosen = &listed[index];
    if category == Category::Breaks {
        reveal_hidden_text(application)?;
    }
    chosen
        .range
        .call("Select", Vec::new())
        .map_err(failed("the entry could not be selected"))?;
    Ok(t!(Text::BrowseMovedTo, label = chosen.entry.label))
}

/// Shows the hidden break paragraphs; the user turns them off with the host's show/hide toggle.
fn reveal_hidden_text(application: &Object) -> Result<(), String> {
    application
        .get_object("ActiveWindow")
        .and_then(|window| window.get_object("View"))
        .and_then(|view| view.put("ShowHiddenText", Variant::boolean(true)))
        .map_err(failed("the hidden text could not be shown"))
}

/// The entries of one category, in document order.
fn list(application: &Object, category: Category) -> Result<Vec<Listed>, String> {
    let document =
        word::active_document(application).map_err(failed("the document could not be read"))?;
    let content = document
        .get_object("Content")
        .map_err(failed("the document could not be read"))?;
    match category {
        Category::Equations => equations(&content),
        Category::Numbers => numbers(&content),
        Category::Breaks => breaks(&content),
    }
}

/// Every formula in the main text story: Office Math and the equation objects.
fn equations(content: &Object) -> Result<Vec<Listed>, String> {
    let mut found: Vec<(i32, i32, Object)> = Vec::new();
    let omaths = content
        .get_object("OMaths")
        .map_err(failed("the formulas could not be read"))?;
    let count = omaths
        .get_i32("Count")
        .map_err(failed("the formulas could not be read"))?;
    for index in 1..=count {
        let Ok(equation) = word::item(&omaths, index) else {
            continue;
        };
        let Ok(range) = equation.get_object("Range") else {
            continue;
        };
        if let Ok((start, end)) = offsets(&range) {
            found.push((start, end, range));
        }
    }
    let shapes = content
        .get_object("InlineShapes")
        .map_err(failed("the equation objects could not be read"))?;
    let count = shapes
        .get_i32("Count")
        .map_err(failed("the equation objects could not be read"))?;
    for index in 1..=count {
        let Ok(shape) = word::item(&shapes, index) else {
            continue;
        };
        let Ok(prog_id) = shape
            .get_object("OLEFormat")
            .and_then(|format| format.get_string("ProgID"))
        else {
            continue;
        };
        if !browse::is_equation_prog_id(&prog_id) {
            continue;
        }
        let Ok(range) = shape.get_object("Range") else {
            continue;
        };
        if let Ok((start, end)) = offsets(&range) {
            found.push((start, end, range));
        }
    }
    found.sort_by_key(|(start, ..)| *start);
    Ok(found
        .into_iter()
        .enumerate()
        .map(|(index, (start, end, range))| Listed {
            entry: Entry {
                start,
                end,
                label: browse::equation_label(index),
            },
            range,
        })
        .collect())
}

/// Every equation number, as the `ZEqnNum` bookmark around it.
fn numbers(content: &Object) -> Result<Vec<Listed>, String> {
    let bookmarks = content
        .get_object("Bookmarks")
        .map_err(failed("the equation numbers could not be read"))?;
    let count = bookmarks
        .get_i32("Count")
        .map_err(failed("the equation numbers could not be read"))?;
    let mut found: Vec<(i32, i32, String, Object)> = Vec::new();
    for index in 1..=count {
        let Ok(bookmark) = word::item(&bookmarks, index) else {
            continue;
        };
        let Ok(name) = bookmark.get_string("Name") else {
            continue;
        };
        if !browse::is_number_bookmark(&name) {
            continue;
        }
        let Ok(range) = bookmark.get_object("Range") else {
            continue;
        };
        let Ok((start, end)) = offsets(&range) else {
            continue;
        };
        let display = range.get_string("Text").unwrap_or_default();
        found.push((start, end, display, range));
    }
    found.sort_by_key(|(start, ..)| *start);
    Ok(found
        .into_iter()
        .enumerate()
        .map(|(index, (start, end, display, range))| Listed {
            entry: Entry {
                start,
                end,
                label: browse::number_label(&display, index),
            },
            range,
        })
        .collect())
}

/// The fields of one break paragraph, keyed by where the paragraph starts.
struct BreakParagraph {
    /// The paragraph's end offset.
    end: i32,
    /// What its fields are.
    kinds: Vec<FieldKind>,
    /// Their instruction texts, for the chapter and section an equation section names.
    codes: Vec<String>,
    /// The paragraph, which selecting the entry shows.
    range: Object,
}

/// Every chapter or section break paragraph in the main text story, once per paragraph.
fn breaks(content: &Object) -> Result<Vec<Listed>, String> {
    let fields = content
        .get_object("Fields")
        .map_err(failed("the breaks could not be read"))?;
    let count = fields
        .get_i32("Count")
        .map_err(failed("the breaks could not be read"))?;
    let mut paragraphs: BTreeMap<i32, BreakParagraph> = BTreeMap::new();
    for index in 1..=count {
        let Ok(field) = word::item(&fields, index) else {
            continue;
        };
        let Ok(code) = field
            .get_object("Code")
            .and_then(|code| code.get_string("Text"))
        else {
            continue;
        };
        let Some(kind) = mt_numbering::field_kind(&code) else {
            continue;
        };
        if matches!(kind, FieldKind::Number) {
            continue;
        }
        let Ok(range) = field.get_object("Range") else {
            continue;
        };
        let Ok(paragraph) = range
            .get_object("Paragraphs")
            .and_then(|paragraphs| paragraphs.call_object("Item", vec![Variant::i32(1)]))
        else {
            continue;
        };
        let Ok(paragraph_range) = paragraph.get_object("Range") else {
            continue;
        };
        let Ok((start, end)) = offsets(&paragraph_range) else {
            continue;
        };
        let slot = paragraphs.entry(start).or_insert_with(|| BreakParagraph {
            end,
            kinds: Vec::new(),
            codes: Vec::new(),
            range: paragraph_range,
        });
        slot.kinds.push(kind);
        slot.codes.push(code);
    }
    Ok(paragraphs
        .into_iter()
        .enumerate()
        .map(|(index, (start, paragraph))| {
            let mut mark = BreakMark::of(&paragraph.kinds).unwrap_or_default();
            // A MathType equation section names its chapter and section in the macro's text;
            // the nested resets carry the same values when the host reports them separately.
            if paragraph.kinds.contains(&FieldKind::EquationSection) {
                if let Some((chapter, section)) = paragraph
                    .codes
                    .iter()
                    .find_map(|code| mt_numbering::equation_section_numbers(code))
                {
                    mark = BreakMark {
                        chapter: Some(chapter),
                        section: Some(section),
                    };
                }
            }
            Listed {
                entry: Entry {
                    start,
                    end: paragraph.end,
                    label: browse::break_label(mark, index),
                },
                range: paragraph.range,
            }
        })
        .collect())
}

/// The character offsets a range covers.
fn offsets(range: &Object) -> Result<(i32, i32), String> {
    let start = range
        .get_i32("Start")
        .map_err(failed("the position could not be read"))?;
    let end = range
        .get_i32("End")
        .map_err(failed("the position could not be read"))?;
    Ok((start, end))
}
