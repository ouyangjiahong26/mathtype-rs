//! The English texts. One row per text, in the order of `Text::ALL`.

use super::Text;

/// `(text, wording)` for every text.
pub(super) const TEXT: &[(Text, &str)] = &[
    // The bookmarks that locate a selection
    (
        Text::BookmarkNoId,
        "Bookmark \"{name}\" has no w:id, so its end marker cannot be paired.",
    ),
    (
        Text::BookmarkColumnSelection,
        "Formatting the equations of a table column selection is not supported yet; select a rectangular cell range or the whole document instead.",
    ),
    (
        Text::BookmarkMissing,
        "The document has no bookmark \"{name}\", so the selection could not be located.",
    ),
    (
        Text::BookmarkNoEnd,
        "Bookmark \"{name}\" has no paired end marker.",
    ),
    (
        Text::BookmarkEndNotUnique,
        "Bookmark \"{name}\" has more than one end marker.",
    ),
    (
        Text::BookmarkNotUnique,
        "The document has more than one bookmark named \"{name}\".",
    ),
    // The Browse menus
    (Text::BrowsePreviousEquation, "Previous equation"),
    (Text::BrowsePreviousNumber, "Previous number"),
    (Text::BrowsePreviousBreak, "Previous break"),
    (Text::BrowseNextEquation, "Next equation"),
    (Text::BrowseNextNumber, "Next number"),
    (Text::BrowseNextBreak, "Next break"),
    (Text::BrowseNoEquations, "(the document has no equations)"),
    (Text::BrowseNoNumbers, "(the document has no numbers)"),
    (Text::BrowseNoBreaks, "(the document has no breaks)"),
    (Text::BrowseUnavailable, "(the document could not be read)"),
    (Text::BrowseEquation, "Equation {number}"),
    (Text::BrowseNumber, "Number {number}"),
    (Text::BrowseNumberText, "Number {display}"),
    (
        Text::BrowseChapterSectionBreak,
        "Chapter break {chapter} (section {section})",
    ),
    (Text::BrowseChapterBreak, "Chapter break {chapter}"),
    (Text::BrowseSectionBreak, "Section break {section}"),
    (Text::BrowseBreak, "Break {number}"),
    // Running the Browse entries in Word
    (Text::StatusReason, "Equation: {reason}"),
    (Text::BrowseMovedTo, "Moved to {label}"),
    // The equation on the clipboard
    (
        Text::ClipNoPreferences,
        "The clipboard holds no MTEF equation that carries equation preferences.",
    ),
    (
        Text::ClipReadFailed,
        "The equation on the clipboard could not be read: {error}",
    ),
    (
        Text::ClipNoDeclaration,
        "The equation on the clipboard declares no font sizes, styles or spacing.",
    ),
    // Batch conversion
    (Text::BatchFailed, "Batch conversion failed: {error}"),
    (
        Text::BatchScopeSelection,
        "(the equations in the selection only)",
    ),
    (Text::BatchScopeDocument, "(the whole document)"),
    (
        Text::BatchSummary,
        "Batch conversion{scope}: {total} in all, {succeeded} succeeded, {failed} failed; saved as {docx}, report {report}",
    ),
    // Modifying a chapter/section break
    (
        Text::BreakNoneToModify,
        "There is no chapter/section break to modify: put the cursor after a break first.",
    ),
    (
        Text::BreakUnchanged,
        "The chapter/section break is unchanged",
    ),
    (
        Text::BreakDeleted,
        "The chapter/section break was deleted; the numbers are laid out again after the fields are updated",
    ),
    (
        Text::BreakNoResetField,
        "The chapter/section break holds no reset field to rewrite",
    ),
    (
        Text::BreakFieldNotSet,
        "The fields of the break were not set to the new values; update the fields and try again",
    ),
    (
        Text::BreakModified,
        "The chapter/section break was modified; the numbers are laid out again after the fields are updated",
    ),
    // Formatting equations
    (
        Text::ReadDocumentFailed,
        "The active document could not be read: {error}",
    ),
    (
        Text::ReadPathFailed,
        "The document path could not be read: {error}",
    ),
    (
        Text::SaveBeforeFormat,
        "Save the document before running \"Format Equations\".",
    ),
    (Text::FormatCancelled, "Format Equations was cancelled."),
    (Text::ReadFileFailed, "Reading {path} failed: {error}"),
    (
        Text::FormatSelectionEmpty,
        "The selection holds no equation objects; no file was written.",
    ),
    (
        Text::FormatFailed,
        "Formatting the equations failed: {error}",
    ),
    (Text::FormatScopeDocument, "the whole document"),
    (Text::FormatScopeSelection, "the {count} selected equations"),
    (Text::WriteFailed, "{path} could not be written: {error}"),
    (
        Text::FormatNothingToWrite,
        "No equation objects in {scope_note}; {docx} was not written, report {report}",
    ),
    (
        Text::FormatAllFailed,
        "No equation object could be written: all {total} failed, report {report}",
    ),
    (
        Text::FormatOpenCopyFailed,
        "The formatted copy could not be opened: {error}",
    ),
    (
        Text::FormatDone,
        "Format Equations finished ({scope_note}): {total} in all, {succeeded} succeeded, {failed} failed; saved as {docx}, report {report}",
    ),
    // Where the baseline of a format run comes from
    (
        Text::PresetReadFailed,
        "The style preset could not be read: {error}",
    ),
    (
        Text::ClipboardReadFailed,
        "The equation on the clipboard could not be read: {error}",
    ),
    (Text::BaselineClipboard, "the equation on the clipboard"),
    (Text::BaselineNewEquation, "the new-equation preferences"),
    (Text::DocumentNoDirectory, "The document has no directory."),
    (
        Text::NoAppData,
        "APPDATA was not found, so the new-equation preferences cannot be read.",
    ),
    (
        Text::NewEquationUnreadable,
        "The new-equation preferences cannot be read: {error}",
    ),
    // Locating the selection with a temporary bookmark
    (
        Text::ReadSelectionFailed,
        "The selection could not be read: {error}",
    ),
    (
        Text::ReadRangeFailed,
        "The range of the selection could not be read: {error}",
    ),
    (
        Text::ReadSelectionTypeFailed,
        "The type of the selection could not be read: {error}",
    ),
    (
        Text::ReadSelectedObjectFailed,
        "The object of the selection could not be read: {error}",
    ),
    (
        Text::SelectEquationsFirst,
        "Select equations first, or choose the whole document.",
    ),
    (
        Text::SelectionUnsupported,
        "Only a single selection in the main text is supported. Headers, footers, footnotes, text boxes, table columns and selections of several areas are not supported yet.",
    ),
    (Text::SaveFailed, "The document could not be saved: {error}"),
    (
        Text::ReadBookmarkFailed,
        "The bookmark could not be read: {error}",
    ),
    (
        Text::NoUniqueBookmarkName,
        "No unique temporary bookmark name could be made.",
    ),
    (
        Text::AddBookmarkFailed,
        "The temporary bookmark could not be added: {error}",
    ),
    (Text::ReadNamedFailed, "Reading {name} failed: {error}"),
    (
        Text::ReadDocumentXmlFailed,
        "The document XML could not be read: {error}",
    ),
    (
        Text::RemoveBookmarkFailed,
        "The temporary bookmark could not be removed: {error}",
    ),
    (
        Text::BookmarkLeftBehind,
        "The temporary bookmark \"{name}\" was not removed; remove it by hand and try again.",
    ),
    (
        Text::MappingAndCleanupFailed,
        "{mapping} Removing the temporary bookmark failed as well: {cleanup}",
    ),
    (
        Text::OrderChanged,
        "The order of the document's equation objects changed after the temporary bookmark was removed; formatting was stopped.",
    ),
    (
        Text::SharedPart,
        "The selected equations share the embedding part {part} with equations that are not selected, so only one of the two cannot be changed. Choose the whole document instead.",
    ),
    // The two dialogs
    (Text::DialogModifyBreak, "Modify Chapter/Section Break"),
    (
        Text::ChapterNumberInvalid,
        "The chapter number must be an integer from 1 on.",
    ),
    (
        Text::SectionNumberInvalid,
        "The section number must be an integer from 1 on.",
    ),
    (Text::DialogFormatTitle, "Format Equations"),
    (Text::SourcePreset, "Style preset"),
    (Text::SourceClipboard, "The equation on the clipboard"),
    (Text::SourceNewEquation, "New-equation preferences"),
    (Text::PresetDefault, "Default"),
    (Text::PresetClassic, "Classic MathType"),
    (Text::PresetCompact, "Compact"),
    (Text::PresetLargePrint, "Large print"),
    (Text::LabelScope, "Scope"),
    (Text::ScopeSelection, "Selected equations"),
    (Text::ScopeDocument, "Whole document"),
    (Text::LabelBaseline, "Baseline"),
    (Text::PresetHint, "Preset (built-in name or file path)"),
    (Text::ButtonOK, "OK"),
    (Text::ButtonCancel, "Cancel"),
    (Text::LabelChapter, "Chapter"),
    (Text::LabelSection, "Section"),
    (Text::ButtonDelete, "Delete"),
    // The status bar
    (
        Text::NotConnected,
        "Equation: the add-in is not connected to Word",
    ),
    // The hexadecimal tag a Browse entry carries
    (
        Text::HexOddLength,
        "The equation stream has an odd number of digits.",
    ),
    (Text::HexNotDigit, "{character} is not a hexadecimal digit"),
];
