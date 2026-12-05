//! The choices the format dialog returns, and the rules that normalize them.
//!
//! The Win32 dialog reads control positions and text; everything that decides what those values
//! mean lives here, so the rules can run without a host. `wdSelectionNormal` is 2,
//! `wdSelectionInlineShape` is 3, `wdSelectionIP` is 1 and `wdMainTextStory` is 1.

/// Which objects a format run covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatScope {
    /// Only the objects inside the selection.
    Selection,
    /// Every equation object of the document.
    Document,
}

/// Where the baseline preferences come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatSource {
    /// A built-in style preset, or a preset file.
    Preset,
    /// The formula on the clipboard.
    Clipboard,
    /// The editor's `new-equation.ini`.
    NewEquation,
}

/// What the dialog returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatChoice {
    /// The objects to format.
    pub scope: FormatScope,
    /// Where the preferences come from.
    pub source: FormatSource,
    /// The preset id, display name or file path; `None` for the other sources.
    pub preset: Option<String>,
}

/// Normalize the dialog's positions and text into a choice.
///
/// Scope position 0 is the selection, anything else the document. Source position 1 is the
/// clipboard, 2 the new-equation preferences, anything else a style preset. A preset that is
/// blank after trimming falls back to the first built-in ("默认"). The preset is ignored for the
/// other sources, so the caller never passes a preset and a source to the batch operation
/// together.
pub fn format_choice(scope_index: i32, source_index: i32, preset: &str) -> FormatChoice {
    let scope = if scope_index == 0 {
        FormatScope::Selection
    } else {
        FormatScope::Document
    };
    let source = match source_index {
        1 => FormatSource::Clipboard,
        2 => FormatSource::NewEquation,
        _ => FormatSource::Preset,
    };
    let preset = if source == FormatSource::Preset {
        let trimmed = preset.trim().trim_matches('"').trim();
        Some(if trimmed.is_empty() {
            "默认".to_owned()
        } else {
            trimmed.to_owned()
        })
    } else {
        None
    };
    FormatChoice {
        scope,
        source,
        preset,
    }
}

/// What the host's Selection says about the range a bookmark would cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionKind {
    /// A normal text selection.
    Normal,
    /// One inline shape is selected.
    InlineShape,
    /// A collapsed caret.
    Empty,
    /// A story or range shape the format command does not handle.
    Unsupported,
}

/// Classify the selection from the host's own numbers.
///
/// Only the main text story and a single range are accepted. Header, footer, footnote, text box
/// and annotation selections live in other stories, whose bookmarks would not be in
/// `word/document.xml`; a multi-area selection would make the bookmark cover the gaps between
/// its areas. A table column selection is refused later, when the saved bookmark carries
/// `w:colFirst` or `w:colLast`.
pub fn classify_selection(
    story_type: i32,
    selection_type: i32,
    start: i32,
    end: i32,
    range_count: i32,
    inline_shape_count: i32,
) -> SelectionKind {
    if story_type != 1 || range_count != 1 {
        return SelectionKind::Unsupported;
    }
    match selection_type {
        1 => SelectionKind::Empty,
        2 if start < end => SelectionKind::Normal,
        2 => SelectionKind::Empty,
        3 if inline_shape_count == 1 => SelectionKind::InlineShape,
        _ => SelectionKind::Unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FormatChoice, FormatScope, FormatSource, SelectionKind, classify_selection, format_choice,
    };

    #[test]
    fn the_default_dialog_positions_are_the_document_and_the_default_preset() {
        assert_eq!(
            format_choice(1, 0, "默认"),
            FormatChoice {
                scope: FormatScope::Document,
                source: FormatSource::Preset,
                preset: Some("默认".to_owned()),
            }
        );
        assert_eq!(
            format_choice(0, 1, "ignored"),
            FormatChoice {
                scope: FormatScope::Selection,
                source: FormatSource::Clipboard,
                preset: None,
            }
        );
        assert_eq!(
            format_choice(0, 2, "Default.ini"),
            FormatChoice {
                scope: FormatScope::Selection,
                source: FormatSource::NewEquation,
                preset: None,
            }
        );
    }

    #[test]
    fn a_blank_preset_falls_back_to_the_first_builtin() {
        let choice = format_choice(1, 0, "   ");
        assert_eq!(choice.preset.as_deref(), Some("默认"));
        let choice = format_choice(1, 0, "  \"Default.ini\"  ");
        assert_eq!(choice.preset.as_deref(), Some("Default.ini"));
    }

    #[test]
    fn only_a_single_main_story_range_is_supported() {
        assert_eq!(classify_selection(1, 2, 5, 9, 1, 0), SelectionKind::Normal);
        assert_eq!(
            classify_selection(1, 3, 5, 9, 1, 1),
            SelectionKind::InlineShape
        );
        assert_eq!(classify_selection(1, 1, 5, 5, 1, 0), SelectionKind::Empty);
        assert_eq!(classify_selection(1, 2, 5, 5, 1, 0), SelectionKind::Empty);
        assert_eq!(
            classify_selection(2, 2, 5, 9, 1, 0),
            SelectionKind::Unsupported
        );
        assert_eq!(
            classify_selection(1, 2, 5, 9, 2, 0),
            SelectionKind::Unsupported
        );
        assert_eq!(
            classify_selection(1, 3, 5, 9, 1, 2),
            SelectionKind::Unsupported
        );
        assert_eq!(
            classify_selection(1, 6, 5, 9, 1, 0),
            SelectionKind::Unsupported
        );
    }
}
