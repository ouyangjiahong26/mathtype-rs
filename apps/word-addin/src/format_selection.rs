//! What a format run does with a host selection.
//!
//! The host reports a selection as a story, a selection type, two document positions and an
//! inline-shape count. Those numbers decide whether the selection is usable and whether two
//! targets may share an embedding part.
//!
//! Word's Selection exposes one Range and no range collection or count. A discontiguous
//! selection reports `wdSelectionNormal` and its Range is only the most recently selected
//! subrange, so a selection-scoped run covers that subrange and not the earlier ones. The only
//! Selection member for this case, `ShrinkDiscontiguousSelection`, changes the selection and is
//! not used.

/// What the host's Selection says about the range a bookmark would cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionKind {
    /// A normal text selection.
    Normal,
    /// One inline shape is selected.
    InlineShape,
    /// A collapsed caret.
    Empty,
    /// A story or selection type the format command does not handle.
    Unsupported,
}

/// Word's `wdSelectionInlineShape`: one inline shape is selected.
pub const WD_SELECTION_INLINE_SHAPE: i32 = 7;

/// Classify the selection from the host's own numbers.
///
/// The numbers are Word's: `wdMainTextStory` is 1, and the selection types are `wdSelectionIP`
/// 1, `wdSelectionNormal` 2 and `wdSelectionInlineShape` 7. Only the main text story and the
/// handled selection types are accepted. Header, footer, footnote, text box and annotation
/// selections live in other stories, whose bookmarks would not be in `word/document.xml`. Word's
/// `Selection` exposes no range count, so a discontiguous selection is indistinguishable from a
/// normal one and covers only its last subrange through `Selection.Range`. A table column
/// selection is refused later, when the saved bookmark carries `w:colFirst` or `w:colLast`.
pub fn classify_selection(
    story_type: i32,
    selection_type: i32,
    start: i32,
    end: i32,
    inline_shape_count: i32,
) -> SelectionKind {
    if story_type != 1 {
        return SelectionKind::Unsupported;
    }
    match selection_type {
        1 => SelectionKind::Empty,
        2 if start < end => SelectionKind::Normal,
        2 => SelectionKind::Empty,
        WD_SELECTION_INLINE_SHAPE if inline_shape_count == 1 => SelectionKind::InlineShape,
        _ => SelectionKind::Unsupported,
    }
}

/// A selected target that shares its embedding part with an unselected one.
///
/// Rewriting that part would change both objects, so the caller refuses the selection. Parts are
/// compared only when both targets have one; a missing part cannot be shared.
pub fn shared_part<'a>(parts: &'a [Option<String>], indices: &[usize]) -> Option<&'a str> {
    let selected: std::collections::HashSet<&str> = indices
        .iter()
        .filter_map(|index| index.checked_sub(1))
        .filter_map(|position| parts.get(position)?.as_deref())
        .collect();
    for (position, part) in parts.iter().enumerate() {
        if indices.contains(&(position + 1)) {
            continue;
        }
        if let Some(part) = part.as_deref() {
            if selected.contains(part) {
                return Some(part);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{SelectionKind, classify_selection, shared_part};

    #[test]
    fn only_a_single_main_story_range_is_supported() {
        // Word reports a discontiguous selection as wdSelectionNormal too, with Range on its
        // last subrange, and Selection exposes no count to tell the two apart.
        assert_eq!(classify_selection(1, 2, 5, 9, 0), SelectionKind::Normal);
        assert_eq!(
            classify_selection(1, 7, 5, 9, 1),
            SelectionKind::InlineShape
        );
        assert_eq!(classify_selection(1, 1, 5, 5, 0), SelectionKind::Empty);
        assert_eq!(classify_selection(1, 2, 5, 5, 0), SelectionKind::Empty);
        assert_eq!(
            classify_selection(2, 2, 5, 9, 0),
            SelectionKind::Unsupported
        );
        assert_eq!(
            classify_selection(1, 3, 5, 9, 0),
            SelectionKind::Unsupported
        );
        assert_eq!(
            classify_selection(1, 7, 5, 9, 2),
            SelectionKind::Unsupported
        );
        assert_eq!(
            classify_selection(1, 6, 5, 9, 0),
            SelectionKind::Unsupported
        );
    }

    #[test]
    fn a_part_shared_with_an_unselected_target_is_reported() {
        let parts = [
            Some("word/embeddings/a.bin".to_owned()),
            Some("word/embeddings/a.bin".to_owned()),
            Some("word/embeddings/b.bin".to_owned()),
        ];
        assert_eq!(
            shared_part(&parts, &[1]),
            Some("word/embeddings/a.bin"),
            "selecting the first object would rewrite the second"
        );
        assert_eq!(
            shared_part(&parts, &[1, 2]),
            None,
            "both objects sharing the part are selected"
        );
        assert_eq!(shared_part(&parts, &[3]), None);
    }

    #[test]
    fn a_missing_part_is_never_shared() {
        let parts = [None, Some("word/embeddings/a.bin".to_owned())];
        assert_eq!(shared_part(&parts, &[1]), None);
        assert_eq!(shared_part(&parts, &[2]), None);
    }
}
