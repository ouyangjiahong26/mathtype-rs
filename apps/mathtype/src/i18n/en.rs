//! The English texts. One row per text, in the order of `Text::ALL`.

use super::Text;

/// `(text, wording)` for every text.
pub(super) const TEXT: &[(Text, &str)] = &[
    // Shortcut keys
    (
        Text::ShortcutUnknownModifier,
        "Unknown modifier \"{token}\" (Ctrl, Shift, Alt)",
    ),
    (
        Text::ShortcutModifierTwice,
        "Modifier \"{token}\" is given twice",
    ),
    (Text::ShortcutUnknownKey, "Unknown key \"{key_name}\""),
    (
        Text::ShortcutKeyUnusable,
        "{key} cannot be used as a shortcut",
    ),
    (
        Text::ShortcutKeyConfirms,
        "{key} confirms and cancels, so it needs a modifier",
    ),
    (
        Text::ShortcutKeyTypes,
        "{key} types a character, so it needs Ctrl or Alt",
    ),
    (Text::CategorySelection, "Selection"),
    (Text::CategoryCursor, "Cursor movement"),
    (Text::CategoryFormat, "Format and alignment"),
    (Text::CategoryNudge, "Nudging"),
    (Text::CategoryOneShot, "One-shot styles"),
    (Text::CategoryToolbar, "Toolbar navigation"),
    (Text::LabelTemplate, "Template"),
    // Commands of the shortcut table
    (Text::CmdNew, "New"),
    (
        Text::CmdNewTip,
        "Opens a new equation window; the current equation stays in its window.",
    ),
    (Text::CmdOpen, "Open"),
    (Text::CmdOpenTip, "Opens an existing equation file."),
    (Text::CmdSave, "Save"),
    (
        Text::CmdSaveTip,
        "Writes the equation file. Also works while a text box has the keyboard.",
    ),
    (Text::CmdSaveAs, "Save As"),
    (
        Text::CmdSaveAsTip,
        "Writes a copy under another path or format; later saves go to the new file.",
    ),
    (Text::CmdPrint, "Print"),
    (
        Text::CmdPrintTip,
        "Typesets PostScript and hands it to the system print command.",
    ),
    (Text::CmdUndo, "Undo"),
    (Text::CmdUndoTip, "Undoes the last step."),
    (Text::CmdRedo, "Redo"),
    (Text::CmdRedoTip, "Redoes an undone step."),
    (Text::CmdRedoAlt, "Redo (alternate)"),
    (
        Text::CmdRedoAltTip,
        "Redoes an undone step; a second key for the same action as \"Redo\".",
    ),
    (Text::CmdCut, "Cut"),
    (
        Text::CmdCutTip,
        "Puts the selection on the clipboard and removes it from the equation. The key is fixed by the platform.",
    ),
    (Text::CmdCopy, "Copy"),
    (
        Text::CmdCopyTip,
        "Puts the selection, or the whole equation when nothing is selected, on the clipboard. The key is fixed by the platform.",
    ),
    (Text::CmdPaste, "Paste"),
    (
        Text::CmdPasteTip,
        "Inserts the equation on the clipboard at the cursor. The key is fixed by the platform.",
    ),
    (Text::CmdClear, "Clear"),
    (
        Text::CmdClearTip,
        "Deletes the selection without putting it on the clipboard.",
    ),
    (Text::CmdBackspace, "Backspace"),
    (
        Text::CmdBackspaceTip,
        "Deletes the selection, or the character before the cursor, or enters the previous construct when nothing is selected.",
    ),
    (Text::CmdDelete, "Delete"),
    (
        Text::CmdDeleteTip,
        "Deletes the selection, or the character or construct after the cursor when nothing is selected.",
    ),
    (Text::CmdInsertSymbols, "Insert Symbols"),
    (
        Text::CmdInsertSymbolsTip,
        "Browses the faces and inserts characters.",
    ),
    (Text::CmdSelectAll, "Select All"),
    (Text::CmdSelectAllTip, "Selects the whole equation."),
    (Text::CmdSelectSlot, "Select Slot"),
    (
        Text::CmdSelectSlotTip,
        "Selects everything in the slot the cursor is in.",
    ),
    (Text::CmdExtendLeft, "Extend Selection Left"),
    (
        Text::CmdExtendLeftTip,
        "Extends the selection one character or construct to the left.",
    ),
    (Text::CmdExtendRight, "Extend Selection Right"),
    (
        Text::CmdExtendRightTip,
        "Extends the selection one character or construct to the right.",
    ),
    (Text::CmdExtendWordLeft, "Extend Selection Left by Word"),
    (
        Text::CmdExtendWordLeftTip,
        "Extends the selection one word to the left.",
    ),
    (Text::CmdExtendWordRight, "Extend Selection Right by Word"),
    (
        Text::CmdExtendWordRightTip,
        "Extends the selection one word to the right.",
    ),
    (Text::CmdExtendUp, "Extend Selection Up"),
    (
        Text::CmdExtendUpTip,
        "Extends the selection to the slot above; a template in the way is selected as a whole.",
    ),
    (Text::CmdExtendDown, "Extend Selection Down"),
    (
        Text::CmdExtendDownTip,
        "Extends the selection to the slot below; a template in the way is selected as a whole.",
    ),
    (Text::CmdMoveLeft, "Move Cursor Left"),
    (
        Text::CmdMoveLeftTip,
        "Moves the cursor one step left, entering the previous slot at the start of a row.",
    ),
    (Text::CmdMoveRight, "Move Cursor Right"),
    (
        Text::CmdMoveRightTip,
        "Moves the cursor one step right, entering the next slot at the end of a row.",
    ),
    (Text::CmdMoveUp, "Move Cursor Up"),
    (
        Text::CmdMoveUpTip,
        "Moves the cursor to the slot or row above.",
    ),
    (Text::CmdMoveDown, "Move Cursor Down"),
    (
        Text::CmdMoveDownTip,
        "Moves the cursor to the slot or row below.",
    ),
    (Text::CmdNextSlot, "Next Slot"),
    (Text::CmdNextSlotTip, "Moves the cursor to the next slot."),
    (Text::CmdPrevSlot, "Previous Slot"),
    (
        Text::CmdPrevSlotTip,
        "Moves the cursor to the previous slot.",
    ),
    (Text::CmdLineStart, "Start of Row"),
    (
        Text::CmdLineStartTip,
        "Moves the cursor to the start of the row.",
    ),
    (Text::CmdLineEnd, "End of Row"),
    (
        Text::CmdLineEndTip,
        "Moves the cursor to the end of the row.",
    ),
    (Text::CmdShowAll, "Show All"),
    (
        Text::CmdShowAllTip,
        "Draws a grey mark for each explicit space and a red mark for each alignment point.",
    ),
    (Text::CmdShowNesting, "Show Nesting"),
    (
        Text::CmdShowNestingTip,
        "Draws a sunken grey background for each slot, which shows where the cursor is.",
    ),
    (Text::CmdRuler, "Ruler"),
    (
        Text::CmdRulerTip,
        "Shows or hides the ruler above the canvas.",
    ),
    (Text::CmdZoom100, "Zoom 100%"),
    (
        Text::CmdZoom100Tip,
        "Sets the canvas zoom to 100%; the display only.",
    ),
    (Text::CmdZoom200, "Zoom 200%"),
    (
        Text::CmdZoom200Tip,
        "Sets the canvas zoom to 200%; the display only.",
    ),
    (Text::CmdZoom400, "Zoom 400%"),
    (
        Text::CmdZoom400Tip,
        "Sets the canvas zoom to 400%; the display only.",
    ),
    (Text::CmdZoom800, "Zoom 800%"),
    (
        Text::CmdZoom800Tip,
        "Sets the canvas zoom to 800%; the display only.",
    ),
    (
        Text::CmdAlignLeftTip,
        "Aligns the pile or matrix on the left.",
    ),
    (Text::CmdAlignCenterTip, "Centers the pile or matrix."),
    (
        Text::CmdAlignRightTip,
        "Aligns the pile or matrix on the right.",
    ),
    (
        Text::CmdAlignAtRelationTip,
        "Splits each row at its first relation: the left part is right-aligned, the right part left-aligned.",
    ),
    (
        Text::CmdAlignAtDecimalTip,
        "Splits each row at its first decimal point.",
    ),
    (Text::CmdRotateFence, "Rotate Fence Alignment"),
    (
        Text::CmdRotateFenceTip,
        "Cycles through the fence alignments.",
    ),
    (Text::CmdNudgeLeft, "Nudge Left"),
    (
        Text::CmdNudgeLeftTip,
        "Moves the selection one screen pixel to the left.",
    ),
    (Text::CmdNudgeRight, "Nudge Right"),
    (
        Text::CmdNudgeRightTip,
        "Moves the selection one screen pixel to the right.",
    ),
    (Text::CmdNudgeUp, "Nudge Up"),
    (
        Text::CmdNudgeUpTip,
        "Moves the selection one screen pixel up.",
    ),
    (Text::CmdNudgeDown, "Nudge Down"),
    (
        Text::CmdNudgeDownTip,
        "Moves the selection one screen pixel down.",
    ),
    (Text::CmdResetNudge, "Reset Nudging"),
    (
        Text::CmdResetNudgeTip,
        "Clears the position offset of the selection.",
    ),
    (
        Text::CmdOneShotGreek,
        "Greek Symbol Style for Next Character",
    ),
    (
        Text::CmdOneShotTip,
        "Applies to the next character typed only.",
    ),
    (
        Text::CmdOneShotVector,
        "Vector-Matrix Style for Next Character",
    ),
    (Text::CmdOneShotUser1, "User 1 Style for Next Character"),
    (Text::CmdOneShotUser2, "User 2 Style for Next Character"),
    (Text::CmdFocusSymbols, "Go to Symbol Palette Buttons"),
    (
        Text::CmdFocusSymbolsTip,
        "Moves the keyboard focus to the symbol palette buttons; choose with the arrow keys and open with Enter.",
    ),
    (
        Text::CmdFocusSymbolsAlt,
        "Go to Symbol Palette Buttons (alternate)",
    ),
    (
        Text::CmdFocusSymbolsAltTip,
        "A second key for the same action as \"Go to Symbol Palette Buttons\".",
    ),
    (Text::CmdFocusTemplates, "Go to Template Palette Buttons"),
    (
        Text::CmdFocusTemplatesTip,
        "Moves the keyboard focus to the template palette buttons.",
    ),
    (Text::CmdFocusSmallBar, "Go to Small Bar"),
    (
        Text::CmdFocusSmallBarTip,
        "Moves the keyboard focus to the Small Bar.",
    ),
    (Text::CmdFocusCategoryBar, "Go to Category Bar"),
    (
        Text::CmdFocusCategoryBarTip,
        "Moves the keyboard focus to the strip of entries of the current category.",
    ),
    (Text::CmdFocusCategoryTabs, "Go to Category Tabs"),
    (
        Text::CmdFocusCategoryTabsTip,
        "Press it, then a digit 1 to 7, to move the focus to that category tab. The digits cannot be changed.",
    ),
    // The shortcut settings page
    (Text::ShortcutNoted, "{text} ({chord})"),
    (Text::ShortcutUnknownId, "Unknown entry ID \"{id}\""),
    (
        Text::ShortcutDuplicateId,
        "Entry \"{id}\" is already written on line {first}",
    ),
    (Text::ShortcutIdMessage, "\"{id}\": {message}"),
    (
        Text::ShortcutFixedId,
        "The key of \"{id}\" is fixed by the platform and cannot be changed",
    ),
    (
        Text::ShortcutDoubleAssign,
        "{chord} is assigned to both \"{first}\" and \"{second}\"",
    ),
    (
        Text::ShortcutReassigned,
        "Moved {chord} from \"{from}\" to \"{to}\"",
    ),
    (Text::ShortcutNoKey, "\"{name}\" has no key"),
    (
        Text::ShortcutAlreadyFactory,
        "\"{name}\" already uses its factory key",
    ),
    (
        Text::ShortcutAllFactoryAlready,
        "Every entry already uses its factory key",
    ),
    (
        Text::ShortcutAllRestored,
        "Restored the factory keys of every entry",
    ),
    (Text::ShortcutAssigned, "Assigned {chord} to \"{name}\""),
    (Text::ShortcutRemoved, "Removed the key of \"{name}\""),
    (
        Text::ShortcutFixedOwn,
        "The key of \"{name}\" is fixed by the platform and cannot be changed",
    ),
    (
        Text::ShortcutHeldByFixed,
        "{chord} is held by \"{owner}\", whose key is fixed, and cannot be assigned",
    ),
    (Text::ShortcutThisKey, "This key"),
    (
        Text::ShortcutIntro,
        "Assign keyboard shortcuts to commands, symbols and templates. Click a row to select it, then click \"Record Key\" and press the new combination.",
    ),
    (Text::ShortcutAllCategories, "All categories"),
    (Text::LabelSearch, "Search"),
    (Text::ShortcutSearchHint, "Name, description or key"),
    (Text::ShortcutUnassigned, "Not assigned"),
    (Text::ShortcutModified, "{chord} (modified)"),
    (Text::ShortcutNoMatches, "No entry matches"),
    (
        Text::ShortcutSelectRow,
        "Select a row, then assign, replace or remove its key here.",
    ),
    (Text::ShortcutRestoreAll, "Restore All Factory Keys"),
    (
        Text::ShortcutRestoreAllTip,
        "Returns every entry to its factory key; the keys you added are cleared",
    ),
    (
        Text::ShortcutCurrentAndFactory,
        "Current key: {current}, factory key: {factory}",
    ),
    (
        Text::ShortcutTakenBy,
        "{chord} is already used by \"{owner}\"",
    ),
    (Text::ButtonOverwrite, "Overwrite"),
    (
        Text::ShortcutPressKey,
        "Press the new key, or Esc to cancel",
    ),
    (Text::ShortcutReplaceKey, "Replace Key"),
    (Text::ShortcutRecordKey, "Record Key"),
    (Text::ButtonRemove, "Remove"),
    (Text::ShortcutRestoreSelected, "Restore This Entry"),
    (
        Text::ShortcutRestoreSelectedTip,
        "Returns this entry to its factory key",
    ),
    // Palette names
    (Text::PaletteRelations, "Relational Operators"),
    (Text::PaletteSpaces, "Spacing & Ellipses"),
    (Text::PaletteSpacesShort, "Spacing"),
    (Text::PaletteEmbellishments, "Embellishments"),
    (Text::PaletteOperators, "Operators"),
    (Text::PaletteArrows, "Arrows"),
    (Text::PaletteLogic, "Logical Operators"),
    (Text::PaletteLogicShort, "Logic"),
    (Text::PaletteSetTheory, "Set Theory"),
    (Text::PaletteMiscellaneous, "Miscellaneous"),
    (Text::PaletteMiscellaneousShort, "Misc"),
    (Text::PaletteGreekLowercase, "Lowercase Greek"),
    (Text::PaletteGreekUppercase, "Uppercase Greek"),
    (Text::PaletteFences, "Fences"),
    (Text::PaletteFractions, "Fractions & Radicals"),
    (Text::PaletteFractionsShort, "Fractions"),
    (Text::PaletteScripts, "Subscripts & Superscripts"),
    (Text::PaletteScriptsShort, "Scripts"),
    (Text::PaletteSummation, "Summation"),
    (Text::PaletteIntegrals, "Integrals"),
    (Text::PaletteBars, "Overbars & Underbars"),
    (Text::PaletteLabeledArrows, "Labeled Arrows"),
    (Text::PaletteLabeledArrowsShort, "Labeled Arrows"),
    (Text::PaletteProducts, "Products & Set Theory"),
    (Text::PaletteProductsShort, "Products & Sets"),
    (Text::PaletteMatrixTemplates, "Matrix Templates"),
    (Text::CategoryAlgebra, "Algebra"),
    (Text::CategoryDerivatives, "Derivatives"),
    (Text::CategoryStatistics, "Statistics"),
    (Text::CategoryMatrices, "Matrices"),
    (Text::CategorySets, "Sets"),
    (Text::CategoryTrigonometry, "Trigonometry"),
    (Text::CategoryGeometry, "Geometry"),
    // Palette entries
    (
        Text::ItemTemplateDescription,
        "Inserts the template of the \"{palette}\" palette.",
    ),
    (
        Text::ItemSymbolDescription,
        "Inserts the symbol of the \"{palette}\" palette, character U+{code}.",
    ),
    (
        Text::ItemEntryDescription,
        "Inserts the entry of the \"{palette}\" palette.",
    ),
    (Text::ItemSymbolName, "Symbol U+{code}"),
    (Text::ItemSymbolNameWithFace, "Symbol U+{code} ({face})"),
    (Text::ItemAlignName, "Alignment point"),
    (Text::SpaceZeroWidth, "Zero-width space"),
    (Text::SpaceOnePointName, "1 pt space"),
    (Text::SpaceEmName, "{eighteenths}/18 em space"),
    (Text::DelimNone, "none"),
    // Names of the constructs an entry shows
    (Text::LabelMatrix, "Matrix"),
    (Text::KindCases, "Cases"),
    (Text::KindAligned, "Aligned"),
    (Text::KindArray, "Array"),
    (Text::KindPile, "Pile"),
    (Text::KindLongDivision, "Long division"),
    (Text::KindUnknown, "Unknown table"),
    (Text::AccentHat, "Hat"),
    (Text::AccentWideHat, "Wide hat"),
    (Text::AccentTilde, "Tilde"),
    (Text::AccentWideTilde, "Wide tilde"),
    (Text::AccentBar, "Bar"),
    (Text::AccentVector, "Vector arrow"),
    (Text::AccentDot, "Dot"),
    (Text::AccentDoubleDot, "Double dot"),
    (Text::AccentTripleDot, "Triple dot"),
    (Text::AccentQuadDot, "Four dots"),
    (Text::AccentBreve, "Breve"),
    (Text::AccentCheck, "Check"),
    (Text::AccentAcute, "Acute"),
    (Text::AccentGrave, "Grave"),
    (Text::AccentCircle, "Circle"),
    (Text::AccentOverBrace, "Overbrace"),
    (Text::AccentUnderBrace, "Underbrace"),
    (Text::AccentOverBracket, "Overbracket"),
    (Text::AccentUnderBracket, "Underbracket"),
    (Text::AccentOverParen, "Overparen"),
    (Text::AccentUnderParen, "Underparen"),
    (Text::AccentArrowRight, "Right arrow"),
    (Text::AccentArrowLeft, "Left arrow"),
    (Text::AccentHarpoonRight, "Right harpoon"),
    (Text::AccentHarpoonLeft, "Left harpoon"),
    (Text::AccentDoubleArrow, "Double-headed arrow"),
    (Text::AccentLine, "Line"),
    (Text::AccentStrike, "Strike-through"),
    (Text::AccentStrikeUp, "Upward strike-through"),
    (Text::AccentStrikeDown, "Downward strike-through"),
    (Text::AccentCrossStrike, "Crossed strike-through"),
    (Text::AccentArc, "Arc"),
    (Text::AccentJointStatus, "Joint status"),
    (Text::AccentUnknown, "Unknown accent"),
    (Text::ArrowRight, "Right arrow"),
    (Text::ArrowLeft, "Left arrow"),
    (Text::ArrowDoubleHeaded, "Double-headed arrow"),
    (Text::ArrowDouble, "Opposing arrows"),
    (Text::ArrowLargeOverSmall, "Large over small arrows"),
    (Text::ArrowSmallOverLarge, "Small over large arrows"),
    (Text::ArrowHarpoons, "Harpoons"),
    (
        Text::ArrowLargeOverSmallHarpoons,
        "Large over small harpoons",
    ),
    (
        Text::ArrowSmallOverLargeHarpoons,
        "Small over large harpoons",
    ),
    (Text::ArrowUnknown, "Unknown arrow"),
    (Text::OpSum, "Sum"),
    (Text::OpProduct, "Product"),
    (Text::OpCoproduct, "Coproduct"),
    (Text::OpIntersection, "Big intersection"),
    (Text::OpUnion, "Big union"),
    (Text::OpIntegral, "Integral"),
    (Text::OpDoubleIntegral, "Double integral"),
    (Text::OpTripleIntegral, "Triple integral"),
    (Text::OpContourIntegral, "Contour integral"),
    (Text::OpAreaIntegral, "Area integral"),
    (Text::OpVolumeIntegral, "Volume integral"),
    (
        Text::OpCounterClockwiseLoop,
        "Counter-clockwise loop integral",
    ),
    (Text::OpClockwiseLoop, "Clockwise loop integral"),
    (Text::LabelLimitsBoth, "Limits above and below"),
    (Text::LabelLimitBelow, "Lower limit"),
    (Text::LabelLimitAbove, "Upper limit"),
    (Text::LimitsScriptsBoth, "Sub- and superscript"),
    (Text::LabelSubscript, "Subscript"),
    (Text::LabelSuperscript, "Superscript"),
    (Text::LimitsNone, "No limits"),
    (Text::LabelsBoth, "Labels above and below"),
    (Text::LabelAbove, "Label above"),
    (Text::LabelBelow, "Label below"),
    (Text::LabelsNone, "No label"),
    (Text::TplFraction, "Fraction"),
    (Text::TplSmallFraction, "Small fraction"),
    (Text::TplDiagonalFraction, "Diagonal fraction"),
    (Text::TplSmallDiagonalFraction, "Small diagonal fraction"),
    (Text::TplSlashFraction, "Slash fraction"),
    (Text::TplBinomial, "Binomial"),
    (Text::TplSquareRoot, "Square root"),
    (Text::TplNthRoot, "nth root"),
    (
        Text::TplLongDivisionWithQuotient,
        "Long division with quotient",
    ),
    (Text::TplLeftScripts, "Left {scripts}"),
    (Text::TplBigOperator, "{operator} ({limits})"),
    (Text::TplLargeOperator, "Large operator ({limits})"),
    (Text::TplOverBar, "Overbar"),
    (Text::TplUnderBar, "Underbar"),
    (Text::TplOverArrow, "Arrow over"),
    (Text::TplUnderArrow, "Arrow under"),
    (Text::TplLabeledAccent, "{accent} with label"),
    (Text::TplFence, "Delimiters {pair}"),
    (Text::TplBraKet, "Bra-ket"),
    (Text::TplMatrixShape, "{rows}×{cols} {kind}"),
    (Text::TplAccent, "Accent ({accent})"),
    (Text::TplUnderAccent, "Accent below ({accent})"),
    (Text::TplLabeledArrow, "{arrow} with label ({labels})"),
    (Text::TplFunction, "Function {name}"),
    (Text::TplUnknown, "Unknown template"),
    // The Define Spacing dialog
    (Text::SpacingUnitPercent, "Percent (%)"),
    (Text::SpacingUnitPoint, "Point (pt)"),
    (Text::SpacingUnitCentimetre, "Centimetre (cm)"),
    (Text::SpacingUnitInch, "Inch (in)"),
    (Text::SpacingUnitPica, "Pica (pi)"),
    (Text::SpacingGroupRows, "Rows and matrices"),
    (Text::SpacingLineSpacing, "Line spacing"),
    (
        Text::SpacingLineSpacingHint,
        "Minimum distance between the baselines of two neighboring rows of a pile; a line spacing set for one row wins",
    ),
    (Text::SpacingMatrixRows, "Matrix row spacing"),
    (
        Text::SpacingMatrixRowsHint,
        "Minimum distance between the baselines of two neighboring rows of a matrix or table",
    ),
    (Text::SpacingMatrixColumns, "Matrix column spacing"),
    (
        Text::SpacingMatrixColumnsHint,
        "Minimum gap between two neighboring columns of a matrix",
    ),
    (Text::SpacingSuperscriptHeight, "Superscript height"),
    (
        Text::SpacingSuperscriptHeightHint,
        "Rise of the superscript's ink bottom above the baseline",
    ),
    (Text::SpacingSubscriptDepth, "Subscript depth"),
    (
        Text::SpacingSubscriptDepthHint,
        "Drop of the subscript's ink bottom below the baseline",
    ),
    (Text::SpacingScriptGap, "Superscript-subscript gap"),
    (
        Text::SpacingScriptGapHint,
        "Minimum gap between the superscript and the subscript",
    ),
    (Text::SpacingGroupLimits, "Limits"),
    (Text::SpacingLimitHeight, "Limit height"),
    (
        Text::SpacingLimitHeightHint,
        "Rise of the upper limit's ink bottom above the top edge of the base",
    ),
    (Text::SpacingLimitDepth, "Limit depth"),
    (
        Text::SpacingLimitDepthHint,
        "Drop of the lower limit's ink bottom below the baseline of the base",
    ),
    (Text::SpacingLimitLineSpacing, "Limit line spacing"),
    (
        Text::SpacingLimitLineSpacingHint,
        "Line spacing when an upper or lower limit has several rows",
    ),
    (Text::SpacingGroupFractions, "Fractions"),
    (Text::SpacingNumeratorHeight, "Numerator height"),
    (
        Text::SpacingNumeratorHeightHint,
        "Height of the numerator's ink bottom above the top of the fraction bar",
    ),
    (Text::SpacingDenominatorDepth, "Denominator depth"),
    (
        Text::SpacingDenominatorDepthHint,
        "Depth of the denominator's ink bottom below the bottom of the fraction bar",
    ),
    (Text::SpacingBarOverhang, "Fraction bar overhang"),
    (
        Text::SpacingBarOverhangHint,
        "How far the fraction bar extends sideways past the numerator and denominator",
    ),
    (Text::SpacingBarThickness, "Fraction bar thickness"),
    (
        Text::SpacingBarThicknessHint,
        "Line width of the fraction bar",
    ),
    (
        Text::SpacingScriptBarThickness,
        "Script fraction bar thickness",
    ),
    (
        Text::SpacingScriptBarThicknessHint,
        "Line width of the fraction bar of script-size fractions",
    ),
    (Text::SpacingFractionGap, "Slash and rule-less fraction gap"),
    (
        Text::SpacingFractionGapHint,
        "Gap between the parts of a slash fraction or of a fraction without a bar",
    ),
    (Text::SpacingFenceOverhang, "Delimiter overhang"),
    (
        Text::SpacingFenceOverhangHint,
        "How far the delimiters extend above and below the content",
    ),
    (Text::SpacingDelimiterSpace, "Delimiter space"),
    (
        Text::SpacingDelimiterSpaceHint,
        "Space between brackets typed as characters and the material they enclose",
    ),
    (Text::SpacingGroupAdjustments, "Spacing adjustments"),
    (Text::SpacingOperator, "Operator spacing"),
    (
        Text::SpacingOperatorHint,
        "Scale factor for the space around operators; the normal values are 4/18 em and 5/18 em",
    ),
    (Text::SpacingNonOperator, "Non-operator spacing"),
    (
        Text::SpacingNonOperatorHint,
        "Scale factor for the space around non-operator atoms; the normal value is 3/18 em",
    ),
    (Text::SpacingCharacterWidth, "Character width adjustment"),
    (
        Text::SpacingCharacterWidthHint,
        "Extra width added to every character",
    ),
    (Text::SpacingMinimumGap, "Minimum gap"),
    (
        Text::SpacingMinimumGapHint,
        "Minimum gap between neighboring ink",
    ),
    (Text::SpacingGroupRadicals, "Radicals and accents"),
    (Text::SpacingRadicalGapVertical, "Radical vertical gap"),
    (
        Text::SpacingRadicalGapVerticalHint,
        "Gap between the top of the radicand and the radical's bar",
    ),
    (Text::SpacingRadicalGapHorizontal, "Radical horizontal gap"),
    (
        Text::SpacingRadicalGapHorizontalHint,
        "Horizontal gap between the radical sign and the radicand",
    ),
    (Text::SpacingRadicalWidth, "Radical width"),
    (
        Text::SpacingRadicalWidthHint,
        "Scale factor for the width of the radical glyph; the normal value is the width of the face",
    ),
    (Text::SpacingAccentGap, "Accent gap"),
    (
        Text::SpacingAccentGapHint,
        "Gap between an accent and the base it marks",
    ),
    (Text::SpacingPrimeHeight, "Prime height"),
    (
        Text::SpacingPrimeHeightHint,
        "Rise of the prime's ink bottom above the baseline",
    ),
    (Text::SpacingGroupBoxes, "Boxes and strike-throughs"),
    (Text::SpacingBoxThickness, "Box border thickness"),
    (
        Text::SpacingBoxThicknessHint,
        "Line width of the box border",
    ),
    (Text::SpacingStrikeThickness, "Strike-through thickness"),
    (
        Text::SpacingStrikeThicknessHint,
        "Line width of the strike-through and of accents drawn as lines",
    ),
    (
        Text::SpacingMatrixLineThickness,
        "Matrix partition line thickness",
    ),
    (
        Text::SpacingMatrixLineThicknessHint,
        "Line width of the matrix row and column partition lines",
    ),
    (Text::SpacingRadicalStrokeThickness, "Radical bar thickness"),
    (
        Text::SpacingRadicalStrokeThicknessHint,
        "Line width of the radical's bar",
    ),
    (Text::DefineSpacingTitle, "Define Spacing"),
    (
        Text::DefineSpacingIntro,
        "The spacing definitions of the whole equation. The canvas and the exports are laid out with this table, and all 30 items are written to the MTEF stream. Items 16, 17 and 22 are shown as percentages of the normal value only.",
    ),
    (Text::LabelUnit, "Unit"),
    (
        Text::DefineSpacingForNewHint,
        "Stores this spacing table as the default spacing of new equations; it takes effect at the next new equation",
    ),
    (
        Text::DefineSpacingFactoryHint,
        "Returns the whole spacing table to MathType's defaults",
    ),
    (
        Text::SpacingRelativeHint,
        "{hint}, as a percentage of the normal value",
    ),
    // The command line and the editor window
    (Text::CliParseFailed, "Cannot parse the equation: {error}"),
    (
        Text::CliCopied,
        "Copied to the clipboard (MTEF, HTML, LaTeX, PNG)",
    ),
    (Text::EditorTitle, "Equation Editor - {name}"),
    (
        Text::CliUsage,
        "mathtype-rs [options] [<text>]\n\
        \n\
        Formats: latex, mathml, omml, mtef, svg, png, emf, eps\n\
        \n\
        --version        print the version and exit\n\
        --from <format>  input format; inferred from the text when omitted\n\
        --to <format>    output format (default: svg)\n\
        --in <file>      read the input from a file instead of the argument\n\
        --out <file>     write the result to a file instead of standard output\n\
        --size <points>  full size used when laying the equation out (default: 18)\n\
        --scale <factor> device pixels per point for png (default: 3)\n\
        --font-report    list the file, family, version and PostScript name of every preview face\n\
        \n\
        MATHTYPE_RS_FONT_DIR  directory holding the preview fonts. A face it lacks falls back\n\
        to the machine for the text, sans, mono, symbol, extra, fence, CJK\n\
        and Euclid faces, and to Latin Modern Math for the letter faces.\n\
        The directory may hold the Euclid letter faces eumat1.ttf,\n\
        eumat1b.ttf, eumat2.ttf, eufrak.ttf, eufrakb.ttf, the Euclid\n\
        definitions euclid.ttf, euclidi.ttf, euclidb.ttf, euclidbi.ttf,\n\
        eucsym.ttf, eucsymi.ttf, eucsymb.ttf, eucsymbi.ttf, euextra.ttf,\n\
        euextrab.ttf, and times.ttf, timesi.ttf, timesbd.ttf, timesbi.ttf,\n\
        arial.ttf, ariali.ttf, arialbd.ttf, arialbi.ttf, cour.ttf,\n\
        symbol.ttf, mtextra.ttf, fences.ttf, simsun.ttc, simsun.ttf (CJK;\n\
        otherwise the system's SimSun, Noto CJK, Source Han Serif,\n\
        PingFang or Songti is used). Tiger.ttf, Symbol Tiger.ttf and\n\
        Mt Extra Tiger.ttf replace the fences, symbol and extra faces.\n\
        \n\
        Examples:\n\
        mathtype-rs '\\frac{a}{b}' --to omml\n\
        mathtype-rs --from omml --to latex --in equation.xml\n\
        mathtype-rs batch-convert doc.docx --to omath --mode replace --json   # convert every equation of the document\n\
        mathtype-rs format-equations doc.docx --preset compact   # reset the preferences of the existing equation objects\n\
        mathtype-rs docx main.tex -o out.docx --preset school-thesis --bibliography refs.bib   # LaTeX to docx (document layout preset, equations as embedded objects)\n\
        mathtype-rs export-html doc.docx web/  # --script=mathjax|katex|none, --math=mathml|image\n\
        mathtype-rs palette-sheet target/visual   # glyph sheet of the palette Greek letters next to typed ones\n\
        mathtype-rs spacing-sheet target/visual-spacing   # spacing sheets of the four presets, with their spacing tables\n\
        mathtype-rs number doc.docx --style chapter --side right   # number equations (--at numbers the Nth one only)\n\
        mathtype-rs crossref doc.docx --to 2   # cross-reference (--to latest means the most recent)\n\
        mathtype-rs modify-break doc.docx --at 2 --chapter 5   # change an existing break (--delete removes it)\n\
        mathtype-rs --serve --idle 900        # loopback HTTP on a temporary port; exits\n\
                                                       # by itself after 900s without requests\n\
                 mathtype-rs --serve 8760              # the explicit fixed port (old clients)\n\
                 mathtype-rs --serve --allow-origin http://127.0.0.1:4000",
    ),
    (Text::PrintExitCode, "{program} exited with code {status}"),
    (Text::PrintCannotRun, "Cannot run {program}: {error}"),
    (
        Text::PrefsNewUnreadable,
        "The new-equation preferences cannot be read: {error}",
    ),
    // Labels of the editor's values
    (Text::DisplaySmall, "Small"),
    (Text::DisplayMedium, "Medium"),
    (Text::DisplayLarge, "Large"),
    (Text::SaveFormatObject, "MathType object (.bin)"),
    (Text::SaveFormatStream, "MTEF stream (.mtef)"),
    (Text::FaceItalic, "Italic"),
    (Text::FaceUpright, "Upright"),
    (Text::FaceBold, "Bold"),
    (Text::FaceBoldItalic, "Bold Italic"),
    (Text::FaceSansSerif, "Sans-serif"),
    (Text::FaceSansSerifBold, "Sans-serif Bold"),
    (Text::FaceSansSerifItalic, "Sans-serif Italic"),
    (Text::FaceSansSerifBoldItalic, "Sans-serif Bold Italic"),
    (Text::FaceMonospace, "Monospace"),
    (Text::FaceSymbol, "Symbol face"),
    (Text::FaceExtra, "Extra face"),
    (Text::FaceFences, "Fences face"),
    (Text::FaceScript, "Script"),
    (Text::FaceBoldScript, "Bold Script"),
    (Text::FaceFraktur, "Fraktur"),
    (Text::FaceBoldFraktur, "Bold Fraktur"),
    (Text::FaceDoubleStruck, "Double-struck"),
    (Text::FaceEuclid, "Euclid"),
    (Text::FaceEuclidItalic, "Euclid Italic"),
    (Text::FaceEuclidBold, "Euclid Bold"),
    (Text::FaceEuclidBoldItalic, "Euclid Bold Italic"),
    (Text::FaceEuclidSymbol, "Euclid Symbol"),
    (Text::FaceEuclidSymbolItalic, "Euclid Symbol Italic"),
    (Text::FaceEuclidSymbolBold, "Euclid Symbol Bold"),
    (
        Text::FaceEuclidSymbolBoldItalic,
        "Euclid Symbol Bold Italic",
    ),
    (Text::FaceEuclidExtra, "Euclid Extra"),
    (Text::FaceEuclidExtraBold, "Euclid Extra Bold"),
    (Text::FaceDefault, "Face"),
    (Text::AlignLeft, "Align Left"),
    (
        Text::AlignLeftHint,
        "Aligns the whole pile or matrix on the left.",
    ),
    (Text::AlignCenter, "Center"),
    (Text::AlignCenterHint, "Centers the whole pile or matrix."),
    (Text::AlignRight, "Align Right"),
    (
        Text::AlignRightHint,
        "Aligns the whole pile or matrix on the right.",
    ),
    (Text::AlignAtRelation, "Align at Relation"),
    (
        Text::AlignAtRelationHint,
        "Splits each row at its first relation, right-aligning the left part and left-aligning the right part.",
    ),
    (Text::AlignAtDecimal, "Align at Decimal Point"),
    (
        Text::AlignAtDecimalHint,
        "Splits each row at its first decimal point.",
    ),
    (Text::LineNone, "None"),
    (Text::LineSolid, "Solid"),
    (Text::LineDashed, "Dashed"),
    (Text::LineDotted, "Dotted"),
    (Text::LineUnknown, "Unknown line style"),
    (Text::BoundaryTop, "Top edge"),
    (Text::BoundaryBottom, "Bottom edge"),
    (Text::RowBoundary, "Gap between rows {boundary}"),
    (Text::BoundaryStyle, "{name}: {style}"),
    (Text::BoundaryLeft, "Left edge"),
    (Text::BoundaryRight, "Right edge"),
    (Text::ColumnBoundary, "Gap between columns {boundary}"),
    (Text::SizeFull, "Full"),
    (Text::SizeScriptScript, "Sub-subscript"),
    (Text::LabelSymbol, "Symbol"),
    (Text::SizeSubSymbol, "Sub-symbol"),
    (Text::LabelUser1, "User 1"),
    (Text::LabelUser2, "User 2"),
    (Text::StyleMath, "Math"),
    (Text::StyleTextMode, "Text"),
    (Text::StyleFunction, "Function"),
    (Text::StyleVariable, "Variable"),
    (Text::StyleGreekSymbol, "Greek Symbol"),
    (Text::StyleVectorMatrix, "Vector-Matrix"),
    (Text::SizeBody, "Text"),
    (Text::SizeUser1, "User 1 (% of Full)"),
    (Text::SizeUser2, "User 2 (% of Full)"),
    (Text::SizeStep, "Smaller/Larger step"),
    (Text::SlotLowercaseGreek, "Lowercase Greek"),
    (Text::SlotVector, "Vector"),
    (Text::SlotNumber, "Number"),
    (Text::UnitPoint, "Point"),
    (Text::UnitInch, "Inch"),
    (Text::UnitCentimetre, "Centimetre"),
    (Text::UnitPica, "Pica"),
    (Text::AlignUnknown, "Unknown alignment"),
    (
        Text::PresetStatus,
        "Full {full}pt · Script {script}pt / {scriptscript}pt · Symbol {symbol}pt · User {user1}% / {user2}% · Variable {variable} · {alignment}",
    ),
    // Start-up and opening
    (Text::StartupMigrated, "Moved old user data: {files}"),
    (Text::SepList, ", "),
    (
        Text::StartupMigrationFailed,
        "Moving the old user data failed: {error}",
    ),
    (
        Text::StartupSettingsUnreadable,
        "The settings cannot be read: {error}",
    ),
    (
        Text::StartupLibraryUnreadable,
        "The formula library cannot be read: {error}",
    ),
    (
        Text::LoadKeptRecords,
        "The equation holds {count} records that could not be kept on reading, in the fields {fields}. Saving without editing writes them back as they were; save a copy after editing.",
    ),
    (Text::LoadCannotRead, "Cannot read {path}: {error}"),
    (Text::LoadCannotParse, "{path} cannot be parsed: {message}"),
    (
        Text::OpenedWithLoss,
        "Opened {path}. The equation holds {count} records that could not be kept on reading, in the fields {fields}. Saving without editing writes them back as they were; save a copy after editing.",
    ),
    (Text::StatusOpened, "Opened {path}"),
    (Text::StatusNewWindow, "Opened a new equation window"),
    (
        Text::StatusNewWindowFailed,
        "Opening a new window failed: {error}",
    ),
    // Status messages of the file commands
    (
        Text::SaveOverwriteLoss,
        "The equation holds {count} records that could not be kept on reading, in the fields {fields}; saving over the file loses them. Use \"Save As\" to keep a copy.",
    ),
    (Text::StatusSavedTo, "Saved to {path}"),
    (
        Text::StatusSavedWithLoss,
        "Saved to {path}; the target format does not carry {count} pieces of information, in the fields {fields}",
    ),
    (Text::StatusSaveFailed, "Saving failed: {error}"),
    (Text::StatusSaveAsFailed, "Save As failed: {message}"),
    (
        Text::StatusSaveAsWriteFailed,
        "Save As failed: cannot write {path}: {error}",
    ),
    (Text::StatusSavedAs, "Saved a copy to {path}"),
    (
        Text::StatusSavedAsWithLoss,
        "Saved a copy to {path}; the target format does not carry {count} pieces of information, in the fields {fields}",
    ),
    (Text::StatusPrintFailed, "Printing failed: {message}"),
    (
        Text::StatusPrintWriteFailed,
        "Printing failed: cannot write {path}: {error}",
    ),
    (
        Text::StatusHandedToPrinter,
        "Handed the equation to {PRINT_COMMAND}",
    ),
    // Status messages of the preferences, presets and library
    (
        Text::StatusFactoryRestored,
        "Restored the equation preferences to the factory settings",
    ),
    (
        Text::StatusLoadedNewPrefs,
        "Loaded the new-equation preferences \"{name}\"",
    ),
    (
        Text::StatusSavedNewPrefs,
        "Saved \"{name}\" as the new-equation preferences",
    ),
    (
        Text::StatusNewPrefsSaveFailed,
        "Saving the new-equation preferences failed: {message}",
    ),
    (
        Text::StatusLoadedPrefs,
        "Loaded the equation preferences \"{name}\" from {path}",
    ),
    (
        Text::StatusLoadPrefsFailed,
        "Loading the equation preferences failed: {message}",
    ),
    (
        Text::StatusWrotePrefs,
        "Wrote the equation preferences \"{name}\" to {path}",
    ),
    (
        Text::StatusSavePrefsFailed,
        "Saving the equation preferences failed: {error}",
    ),
    (Text::StatusImportedPreset, "Imported the preset \"{name}\""),
    (
        Text::StatusImportPresetFailed,
        "Importing the preset failed: {message}",
    ),
    (
        Text::StatusExportedPreset,
        "Wrote the preset \"{name}\" to {path}",
    ),
    (
        Text::StatusExportPresetFailed,
        "Exporting the preset failed: {error}",
    ),
    (
        Text::StatusStoredInLibrary,
        "Stored the equation \"{name}\" in the formula library",
    ),
    (
        Text::StatusLibrarySaveFailed,
        "Saving to the formula library failed: {message}",
    ),
    (
        Text::StatusImportedLibrary,
        "Imported the formula library, {count} entries",
    ),
    (
        Text::StatusImportLibraryFailed,
        "Importing the formula library failed: {error}",
    ),
    (
        Text::StatusWroteLibrary,
        "Wrote the formula library to {path}",
    ),
    (
        Text::StatusSaveLibraryFailed,
        "Saving a copy of the formula library failed: {message}",
    ),
    (Text::StatusInserted, "Inserted \"{name}\""),
    (
        Text::StatusInsertFailed,
        "Inserting \"{name}\" failed: {message}",
    ),
    // The side panel
    (Text::PanelStylePresets, "Style presets"),
    (Text::PanelPresetFile, "Preset file"),
    (Text::PanelImportPreset, "Import preset"),
    (Text::PanelExportPreset, "Export preset"),
    (Text::PanelFormulaLibrary, "Formula library"),
    (Text::LabelName, "Name"),
    (Text::PanelSaveEquation, "Save current equation"),
    (Text::PanelSearchLibrary, "Search"),
    (Text::PanelSearchHint, "Name or content"),
    (Text::ButtonDelete, "Delete"),
    (Text::PanelLibraryFile, "Library file"),
    (Text::PanelImportLibrary, "Import library"),
    (Text::PanelSaveLibrary, "Save library as"),
    // Status messages of the clipboard commands and exports
    (
        Text::StatusCopiedAll,
        "Copied the whole equation to the clipboard",
    ),
    (
        Text::StatusCopiedSelection,
        "Copied the selection to the clipboard",
    ),
    (Text::StatusCopyFailed, "Copying failed: {message}"),
    (
        Text::StatusCutSelection,
        "Cut the selection to the clipboard",
    ),
    (Text::StatusCutFailed, "Cutting failed: {message}"),
    (Text::StatusPasted, "Pasted the equation from the clipboard"),
    (
        Text::StatusPastedMatrix,
        "Pasted the table text as a matrix",
    ),
    (Text::StatusPasteFailed, "Pasting failed: {message}"),
    (Text::StatusDeletedSelection, "Deleted the selection"),
    (
        Text::StatusCopiedSource,
        "Copied the {format} source to the clipboard",
    ),
    (Text::StatusExported, "Exported {format} to {path}"),
    (
        Text::StatusExportWriteFailed,
        "Cannot write {path}: {error}",
    ),
    (Text::StatusExportFailed, "Exporting failed: {message}"),
    // The Format menu
    (
        Text::ZoomClamped,
        "The zoom factor is outside {ZOOM_MIN} to {ZOOM_MAX}; using {clamped}",
    ),
    (
        Text::StatusNotInTable,
        "The cursor is not in a pile or matrix",
    ),
    (Text::StackAlignTop, "Top-aligned"),
    (
        Text::StackAlignTopHint,
        "The top line sits on the baseline of the row",
    ),
    (Text::StackAlignMiddle, "Middle-aligned"),
    (
        Text::StackAlignMiddleHint,
        "The middle line sits on the baseline of the row",
    ),
    (Text::StackAlignBottom, "Bottom-aligned"),
    (
        Text::StackAlignBottomHint,
        "The bottom line sits on the baseline of the row",
    ),
    (Text::MatrixInsertRowAbove, "Insert Row Above"),
    (
        Text::MatrixInsertRowAboveHint,
        "Inserts a row above the row the cursor is in; the cursor moves to the new row",
    ),
    (Text::MatrixInsertRowBelow, "Insert Row Below"),
    (
        Text::MatrixInsertRowBelowHint,
        "Inserts a row below the row the cursor is in; the cursor moves to the new row",
    ),
    (Text::MatrixInsertColumnLeft, "Insert Column Left"),
    (
        Text::MatrixInsertColumnLeftHint,
        "Inserts a column left of the column the cursor is in; the cursor moves to the new column",
    ),
    (Text::MatrixInsertColumnRight, "Insert Column Right"),
    (
        Text::MatrixInsertColumnRightHint,
        "Inserts a column right of the column the cursor is in; the cursor moves to the new column",
    ),
    (Text::MatrixDeleteRow, "Delete Row"),
    (
        Text::MatrixDeleteRowHint,
        "Deletes the row the cursor is in; a matrix keeps at least one row",
    ),
    (Text::MatrixDeleteColumn, "Delete Column"),
    (
        Text::MatrixDeleteColumnHint,
        "Deletes the column the cursor is in; a matrix keeps at least one column",
    ),
    (Text::MatrixModify, "Modify Matrix…"),
    (
        Text::MatrixModifyHint,
        "Column alignment, row and column counts, and partition lines",
    ),
    (Text::MenuLineSpacing, "Line Spacing…"),
    (
        Text::MenuLineSpacingHint,
        "Changes the line spacing of the row the cursor is in, not the default of the whole equation",
    ),
    (Text::MenuDefineSpacing, "Define Spacing…"),
    (
        Text::MenuDefineSpacingHint,
        "Changes the spacing definitions of the whole equation: line spacing, fractions, radicals, scripts and delimiters",
    ),
    (Text::MenuFenceAlignment, "Fence Alignment…"),
    (
        Text::MenuFenceAlignmentHint,
        "Changes how the delimiters at the cursor or in the selection sit vertically against their row",
    ),
    (Text::FormatInline, "Inline equation"),
    (
        Text::FormatInlineHint,
        "Checked, the equation sits in the running text; unchecked, it stands on its own line",
    ),
    (Text::MenuResetNudge, "Reset Nudging"),
    (
        Text::MenuResetNudgeHint,
        "Clears the nudging of the selected items; other items keep theirs",
    ),
    (Text::StatusNotInMatrix, "The cursor is not in a matrix"),
    (Text::StatusMatrixOneRow, "A matrix keeps at least one row"),
    (
        Text::StatusMatrixOneColumn,
        "A matrix keeps at least one column",
    ),
    (
        Text::StatusMatrixOneEach,
        "A matrix keeps at least one row and one column",
    ),
    // The Style and Size menus
    (
        Text::StyleMathHint,
        "Assigns variables, functions, numbers and symbols per character",
    ),
    (
        Text::StyleTextHint,
        "Typesets the selection or the next keystroke as text",
    ),
    (
        Text::StyleFunctionHint,
        "Function name: upright, with function spacing",
    ),
    (Text::StyleVariableHint, "Variable: italic letters"),
    (
        Text::StyleGreekSymbolHint,
        "Greek symbol: italic Greek letters",
    ),
    (Text::StyleVectorMatrixHint, "Vectors and matrices: bold"),
    (
        Text::StyleUser1Hint,
        "User 1 style; the font comes from the preset's User 1 slot",
    ),
    (
        Text::StyleUser2Hint,
        "User 2 style; the font comes from the preset's User 2 slot",
    ),
    (Text::StyleOther, "Other…"),
    (
        Text::StyleOtherHint,
        "Any face for the selection or the next keystroke",
    ),
    (Text::StyleDefine, "Define…"),
    (Text::StyleDefineHint, "Changes which font each style uses"),
    (Text::MenuColor, "Color…"),
    (
        Text::StatusColorChanged,
        "Equation color changed to #{r}{g}{b}",
    ),
    (
        Text::MenuColorHint,
        "The color of the equation; the canvas and the SVG, PNG, EMF and EPS exports follow it",
    ),
    (
        Text::SizeMenuHint,
        "Assigns a type size to the selection or the next keystroke",
    ),
    (
        Text::SizeOtherHint,
        "A size in points for the selection or the next keystroke, outside the type sizes",
    ),
    (Text::SizeSmaller, "Smaller"),
    (
        Text::SizeSmallerHint,
        "Makes the selected characters {step} pt smaller",
    ),
    (Text::SizeLarger, "Larger"),
    (
        Text::SizeLargerHint,
        "Makes the selected characters {step} pt larger",
    ),
    (Text::SizeRestore, "Restore Original Size"),
    (
        Text::SizeRestoreHint,
        "Returns the selected characters to their type size",
    ),
    (
        Text::SizeDefineHint,
        "Changes the seven type sizes, the User percentages and the Smaller/Larger step",
    ),
    (Text::SizeEquation, "Equation size"),
    (
        Text::SizeEquationHint,
        "The size in points the equation is laid out at, and exported at",
    ),
    // The Small Bar
    (
        Text::StatusAddedToSmallBar,
        "Added the selection to the Small Bar",
    ),
    (
        Text::StatusSmallBarSaveFailed,
        "Saving the Small Bar failed: {message}",
    ),
    (
        Text::StatusInsertedSmallBar,
        "Inserted an entry of the Small Bar",
    ),
    (
        Text::SmallBarDropHint,
        "Drag a selection here to add an entry",
    ),
    // The Define window
    (Text::DefineTitle, "Define"),
    (Text::DefineSizes, "Sizes"),
    (Text::MenuStyle, "Styles"),
    (Text::DefineOtherSize, "Other size"),
    (Text::DefineOtherStyle, "Other style"),
    (
        Text::DefineSizesIntro,
        "Changes the seven type sizes and the Smaller/Larger step; the whole equation and its exports use this table.",
    ),
    (Text::ButtonFactory, "Factory settings"),
    (
        Text::DefineFactoryHint,
        "Returns the seven type sizes and the step to MathType's defaults",
    ),
    (
        Text::DefineStylesIntro,
        "Which font each style uses; changing one changes the whole equation.",
    ),
    (
        Text::DefineOtherSizeIntro,
        "A size in points for the selection or the next keystroke, outside the type sizes.",
    ),
    (Text::ButtonApply, "Apply"),
    (
        Text::DefineRestoreSizeHint,
        "Clears the size in points and returns to the type size",
    ),
    (
        Text::DefineOtherStyleIntro,
        "A font for the selection or the next keystroke, outside the style slots.",
    ),
    // The Settings window
    (Text::SettingsTitle, "Settings"),
    (Text::SettingsFunctions, "Function recognition"),
    (Text::SettingsWorkspace, "Workspace appearance"),
    (Text::SettingsClipboard, "Cut and Copy"),
    (Text::SettingsShortcuts, "Custom shortcuts"),
    (
        Text::SettingsFunctionsIntro,
        "When a word typed in Math style is on this list, the recognized part is typeset in Function style; the rest stays a variable.",
    ),
    (Text::SettingsNewFunction, "New function name"),
    (Text::SettingsFunctionHint, "e.g. sin"),
    (Text::ButtonAdd, "Add"),
    (
        Text::SettingsFunctionPresent,
        "\"{name}\" is already on the list",
    ),
    (Text::SettingsRestoreFunctions, "Restore factory list"),
    (
        Text::SettingsRestoreFunctionsHint,
        "Restores the function names MathType recognizes by default",
    ),
    (Text::SettingsFunctionCount, "{count} function names"),
    (
        Text::SettingsWorkspaceIntro,
        "The four canvas colors and the outline of empty slots. The colors affect the canvas only; exported pictures and printing do not change.",
    ),
    (Text::WorkspaceBackground, "Background"),
    (Text::WorkspaceSpaces, "Explicit spaces"),
    (Text::WorkspaceAlignment, "Alignment marks"),
    (Text::WorkspaceEmptySlot, "Empty slot"),
    (Text::WorkspaceEmptySlotWidth, "Empty slot outline width"),
    (
        Text::WorkspaceEmptySlotWidthHint,
        "Line width of the dashed outline of an empty argument slot",
    ),
    (
        Text::SettingsClipboardIntro,
        "The format copy and cut put on the clipboard.",
    ),
    (Text::ClipboardMtef, "MathType data (MTEF)"),
    (Text::ClipboardHtml, "HTML (MathML and OMML)"),
    (Text::ClipboardLatex, "LaTeX text"),
    (Text::ClipboardPng, "PNG image"),
    (
        Text::StatusSettingsSaveFailed,
        "Saving the settings failed: {message}",
    ),
    // The preference file dialogs
    (Text::PrefsLoadTitle, "Load equation preferences from file"),
    (Text::LabelFile, "File"),
    (Text::PrefsUseForNew, "For new equations"),
    (Text::ButtonLoad, "Load"),
    (Text::ButtonCancel, "Cancel"),
    (Text::PrefsSaveTitle, "Save equation preferences to file"),
    (Text::ButtonSave, "Save"),
    // The line spacing and fence alignment dialogs
    (Text::LineSpacingTitle, "Line Spacing"),
    (
        Text::LineSpacingIntro,
        "The distance from this row's baseline to the next row's baseline. It changes the row the cursor is in only, not the default of the whole equation.",
    ),
    (
        Text::LineSpacingHint,
        "The distance from this row's baseline to the next row's baseline",
    ),
    (
        Text::LineSpacingFactoryHint,
        "Clears the value of this row and uses the default line spacing of the style preset",
    ),
    (Text::LineSpacingCurrent, "This row: {points} pt"),
    (Text::LineSpacingDefault, "This row uses the default"),
    (
        Text::StatusNotInFence,
        "The cursor is not in a delimiter and no delimiter is selected",
    ),
    (Text::FenceAlignTitle, "Fence Alignment"),
    (
        Text::FenceAlignIntro,
        "How the delimiters sit vertically against their row; changes the delimiters at the cursor or in the selection.",
    ),
    (
        Text::FenceAlignAxisHint,
        "Delimiters centered on the math axis; content aligned to the row by its math axis",
    ),
    (
        Text::FenceAlignAxisTip,
        "Delimiters centered on the math axis and stretched symmetrically to cover the content",
    ),
    (
        Text::FenceAlignContentHint,
        "Delimiters centered on the content; content aligned to the row by its math axis",
    ),
    (
        Text::FenceAlignContentTip,
        "Delimiters centered snugly on the content",
    ),
    (
        Text::FenceAlignBothHint,
        "Delimiters and content both centered",
    ),
    (
        Text::FenceAlignBothTip,
        "Content centered on the math axis; the delimiters follow the content",
    ),
    // The export, unsaved-changes, symbol, matrix, save and open dialogs
    (Text::ExportWebTitle, "Export Web Page"),
    (
        Text::ExportWebIntro,
        "Exports the whole Word document as a web page directory: equations become MathML, pictures go into the media/ directory.",
    ),
    (Text::LabelDocument, "Document"),
    (Text::ExportWebOutDir, "Output directory"),
    (Text::ButtonExport, "Export"),
    (
        Text::ExportWebNeedDocument,
        "Fill in the document path first",
    ),
    (Text::ExportWebCannotRead, "Cannot read {path}: {error}"),
    (Text::ExportWebCannotOpen, "Cannot open {path}: {error}"),
    (Text::StatusExportedWeb, "Exported the web page to {path}"),
    (
        Text::StatusExportedWebLoss,
        "Exported the web page to {path}; the page does not carry {count} pieces of information, in the fields {fields}",
    ),
    (
        Text::StatusExportWebFailed,
        "Exporting the web page failed: {message}",
    ),
    (Text::UnsavedTitle, "Unsaved changes"),
    (
        Text::UnsavedExitPrompt,
        "The equation has unsaved changes; quitting now loses them.",
    ),
    (Text::UnsavedSaveAndExit, "Save and quit"),
    (Text::UnsavedQuitWithoutSaving, "Quit without saving"),
    (Text::UnsavedDiscard, "Discard changes and quit"),
    (Text::UnsavedKeepEditing, "Keep editing"),
    (Text::StatusInsertedSymbol, "Inserted U+{code}"),
    (Text::SymbolTitle, "Insert Symbol"),
    (Text::SymbolFace, "Face"),
    (
        Text::SymbolNoGlyph,
        "This face has no glyph available on this machine.",
    ),
    (Text::ButtonPreviousPage, "Previous page"),
    (Text::ButtonNextPage, "Next page"),
    (
        Text::SymbolPage,
        "Page {page} of {pages}, {total} characters in all",
    ),
    (Text::SymbolSelected, "Selected: U+{code}, face: {face}"),
    (
        Text::SymbolHint,
        "Click a character to insert it at the cursor.",
    ),
    (Text::ButtonClose, "Close"),
    (Text::MatrixTitle, "Modify Matrix"),
    (Text::MatrixNoCursor, "The cursor is not in a matrix."),
    (Text::MatrixColumnAlignment, "Column alignment"),
    (Text::MatrixCellAlignment, "Cell alignment"),
    (Text::CellTop, "Top"),
    (Text::CellBaseline, "Baseline"),
    (Text::CellBottom, "Bottom"),
    (
        Text::MatrixCellAlignmentNotForPiles,
        "Each row of a pile is one cell, so cell alignment does not apply",
    ),
    (Text::MatrixRows, "Rows"),
    (Text::MatrixColumns, "Columns"),
    (Text::MatrixRowLines, "Row partition lines"),
    (Text::MatrixColumnLines, "Column partition lines"),
    (
        Text::MatrixLinesHint,
        "Click a partition line button to cycle through none, solid, dashed and dotted.",
    ),
    (Text::SaveAsTitle, "Save As"),
    (
        Text::SaveAsIntro,
        "Writes the current equation to a new file. Afterwards, saving writes back to this file and format.",
    ),
    (Text::SaveAsPathHint, "File path, e.g. /tmp/equation.bin"),
    (Text::LabelFormat, "Format"),
    (Text::SaveAsNeedPath, "Fill in the path to save to."),
    (
        Text::OpenIntro,
        "Open an equation file: .bin, .mtef, .tex, .mml or .omml.",
    ),
    (Text::OpenPathHint, "File path, e.g. /tmp/equation.tex"),
    (Text::OpenNeedPath, "Fill in the path to open."),
    (
        Text::UnsavedContinuePrompt,
        "The current equation has unsaved changes; continuing loses them.",
    ),
    (Text::UnsavedDontSave, "Don't save"),
    // The menu bar
    (Text::MenuFile, "File"),
    (
        Text::MenuNewHint,
        "Opens a new equation window; the current equation stays in its window",
    ),
    (Text::MenuOpen, "Open…"),
    (Text::MenuOpenHint, "Opens an existing equation file"),
    (Text::MenuSaveNoted, "Writes the equation file"),
    (Text::MenuSaveAs, "Save As…"),
    (
        Text::MenuSaveAsHint,
        "Writes a copy under another path or format; later saves go to the new file",
    ),
    (
        Text::MenuPrintHint,
        "Typesets PostScript and hands it to the system print command lp",
    ),
    (Text::MenuExport, "Export {format}"),
    (
        Text::MenuExportHint,
        "Renders an image file with the current style preset",
    ),
    (Text::MenuExportWeb, "Export Web Page…"),
    (
        Text::MenuExportWebHint,
        "Typesets the equation as a web page (MathML or a picture)",
    ),
    (
        Text::RecentRemoveHint,
        "{path}\n\
        Alt-click to remove it from the list",
    ),
    (Text::MenuEdit, "Edit"),
    (
        Text::MenuCutHint,
        "Puts the selection on the clipboard and removes it from the equation",
    ),
    (
        Text::MenuCopyHint,
        "The selection, or the whole equation when nothing is selected. The \"Cut and Copy\" settings decide which format is written",
    ),
    (
        Text::MenuPasteHint,
        "Reads the clipboard in the order MTEF, MathML, then text, and inserts at the cursor; table text becomes a matrix",
    ),
    (
        Text::MenuClearHint,
        "Deletes the selection without putting it on the clipboard",
    ),
    (Text::MenuInsertSymbols, "Insert Symbols…"),
    (
        Text::MenuInsertSymbolsHint,
        "Browses the faces and inserts characters",
    ),
    (Text::MenuSelectAllHint, "Selects the whole equation"),
    (Text::MenuCopyAs, "Copy as {format}"),
    (
        Text::MenuCopyAsHint,
        "Puts only this source format on the clipboard",
    ),
    (Text::MenuView, "View"),
    (Text::MenuZoom, "Zoom"),
    (
        Text::MenuZoomHint,
        "Enlarges the canvas display only; exports keep the equation size",
    ),
    (Text::ZoomCustom, "Custom factor"),
    (Text::ZoomRange, "{ZOOM_MIN} to {ZOOM_MAX}, canvas only"),
    (
        Text::MenuShowAllHint,
        "Draws a grey mark for each explicit space and a red mark for each alignment point",
    ),
    (
        Text::MenuShowNestingHint,
        "Draws a sunken grey background for each slot, which shows where the cursor is",
    ),
    (Text::MenuRulerHint, "The ruler above the canvas"),
    (Text::MenuRulerUnit, "Ruler units"),
    (Text::MenuStylePanel, "Styles and library"),
    (
        Text::MenuStylePanelHint,
        "The style presets and formula library panel on the right",
    ),
    (Text::ViewSymbolRow, "Symbol palette row"),
    (
        Text::ViewSymbolRowHint,
        "Toolbar row one: the symbol palette buttons",
    ),
    (Text::ViewTemplateRow, "Template palette row"),
    (
        Text::ViewTemplateRowHint,
        "Toolbar row two: the template palette buttons",
    ),
    (Text::ViewCategoryTabs, "Category tabs"),
    (
        Text::ViewCategoryTabsHint,
        "The tab strip of the seven categories: Algebra, Derivatives and so on",
    ),
    (Text::ViewCategoryBar, "Category bar"),
    (
        Text::ViewCategoryBarHint,
        "The strip of entries of the current category",
    ),
    (Text::MenuDisplaySize, "Display size"),
    (
        Text::MenuDisplaySizeHint,
        "The size of the toolbar palette cells and palette buttons",
    ),
    (Text::MenuSize, "Size"),
    (Text::ZoomEquation, "Equation zoom"),
    (Text::ZoomCanvasFactor, "Canvas factor"),
    (
        Text::ZoomCanvasFactorHint,
        "Enlarges the canvas display only, without changing the equation size or the exports; 1.00 is the original size",
    ),
    (Text::ZoomRestore, "Restore 1.00"),
    (
        Text::ZoomRestoreHint,
        "Returns the canvas factor to the original size",
    ),
    (Text::MenuSettings, "Settings"),
    (Text::MenuPreferences, "Equation preferences"),
    (
        Text::MenuPreferencesHint,
        "The whole set of typesetting parameters: sizes, spacing, style slots and alignment",
    ),
    (Text::MenuRestoreFactory, "Restore factory settings"),
    (
        Text::MenuRestoreFactoryHint,
        "Returns the current equation to MathType's factory values; the new-equation preferences stay",
    ),
    (Text::MenuLoadNewPrefs, "Load new-equation preferences"),
    (
        Text::MenuLoadNewPrefsHint,
        "Applies the saved new-equation preferences to the current equation",
    ),
    (Text::MenuLoadFromFile, "Load from file…"),
    (
        Text::MenuLoadFromFileHint,
        "Reads a style preset file, also for new equations",
    ),
    (Text::MenuSaveAsNewPrefs, "Save as new-equation preferences"),
    (
        Text::MenuSaveAsNewPrefsHint,
        "Stores the current equation's preferences as the defaults for new equations",
    ),
    (Text::MenuSaveToFile, "Save to file…"),
    (
        Text::MenuSaveToFileHint,
        "Writes the current equation's preferences as a style preset file",
    ),
    (Text::MenuFunctions, "Function recognition…"),
    (
        Text::MenuFunctionsHint,
        "Maintains the list of names recognized as functions while typing",
    ),
    (Text::MenuWorkspace, "Workspace appearance…"),
    (
        Text::MenuWorkspaceHint,
        "The colors of spaces, alignment marks, empty slots and the background, and the empty slot outline width",
    ),
    (Text::MenuClipboard, "Cut and Copy…"),
    (
        Text::MenuClipboardHint,
        "The format copy and cut put on the clipboard",
    ),
    (Text::MenuShortcuts, "Custom shortcuts…"),
    (
        Text::MenuShortcutsHint,
        "Assigns keyboard shortcuts to commands, symbols and templates",
    ),
    (Text::MenuHelp, "Help"),
    (Text::HelpHowToType, "How to type"),
    (
        Text::HelpHowToTypeHint,
        "Type characters straight into the equation; insert symbols and templates from the palettes or with shortcuts",
    ),
    (
        Text::HelpTyping,
        "Type characters straight into the equation on the canvas. Insert symbols and templates from the toolbar palettes or with shortcuts; import LaTeX source from a file or the clipboard.",
    ),
    (Text::HelpArrowKeys, "How the arrow keys move"),
    (
        Text::HelpArrowKeysHint,
        "Moves between slots (denominators, exponents, inside fences…)",
    ),
    (
        Text::HelpArrowKeysBody,
        "Left and Right move between items and in and out of slots, Up and Down move between the slots above and below within one construct, and Tab jumps to the next slot.",
    ),
    (Text::HelpPalettes, "How the palettes work"),
    (
        Text::HelpPalettesHint,
        "Click a palette button to open its entries",
    ),
    (
        Text::HelpPalettesBody,
        "Each toolbar button is a palette: click it to see every symbol and template of that kind, and click an entry to insert it at the cursor.",
    ),
    (Text::MenuHelpPage, "Help and Updates…"),
    (
        Text::MenuHelpPageHint,
        "Version, update check, quick help, documentation and feedback links",
    ),
    (Text::HelpTitle, "Help and Updates"),
    (Text::HelpVersion, "Version {version}"),
    (Text::HelpCheckUpdate, "Check for updates"),
    (Text::HelpChecking, "Checking for updates…"),
    (
        Text::HelpUpToDate,
        "You are using the latest version ({version}).",
    ),
    (
        Text::HelpUpdateAvailable,
        "A newer version {version} is available (you have {current}).",
    ),
    (Text::HelpOpenRelease, "Open the release page to download"),
    (
        Text::HelpUpdateFailed,
        "Could not check for updates. Check your network connection and try again.",
    ),
    (Text::HelpUsageSection, "Quick help"),
    (Text::HelpChannelsSection, "Documentation and feedback"),
    (Text::HelpDocsHome, "Project home and installation"),
    (Text::HelpDocsTutorial, "From LaTeX to docx tutorial"),
    (Text::HelpFeedback, "Report a problem or request a feature"),
    (Text::HelpReleases, "Release notes"),
    (Text::MenuUndoNoted, "Undoes the last step"),
    (Text::MenuRedoNoted, "Redoes an undone step"),
    // The clipboard
    (
        Text::ClipOwnerScriptWriteFailed,
        "Writing the clipboard owner script failed: {error}",
    ),
    (
        Text::ClipPayloadWriteFailed,
        "Writing the payload failed: {error}",
    ),
    (Text::ClipNoFormat, "No clipboard format is selected"),
    (
        Text::ClipOwnerStartFailed,
        "Starting the clipboard owner failed: {error}",
    ),
    (
        Text::ClipOwnerExited,
        "The clipboard owner exited after starting ({status})",
    ),
    (
        Text::ClipOwnerExitedWith,
        "The clipboard owner exited after starting ({status}): {detail}",
    ),
    (
        Text::ClipOwnerNeedsXlib,
        "\n\
        Copying and pasting need the xlib module of python3 and the xclip command",
    ),
    (
        Text::ClipOwnerStatusFailed,
        "Reading the clipboard owner's status failed: {error}",
    ),
    (
        Text::ClipIsImage,
        "The clipboard holds a picture, which cannot be turned back into an editable equation",
    ),
    (
        Text::ClipNoEquation,
        "The clipboard holds no recognizable equation format",
    ),
    (
        Text::ClipReadFailed,
        "Reading the equation on the clipboard failed: {error}",
    ),
    (
        Text::ClipNoPreferences,
        "The equation on the clipboard declares no sizes, styles or spacing",
    ),
    (
        Text::ClipNoMtefWithPreferences,
        "The clipboard holds no MTEF equation with equation preferences",
    ),
    (
        Text::ClipTargetsFailed,
        "Reading the list of clipboard formats failed: {error}",
    ),
    (
        Text::ClipUnavailable,
        "The clipboard is unavailable (xclip could not read it)",
    ),
    (
        Text::ClipTargetReadFailed,
        "Reading the clipboard format {target} failed: {error}",
    ),
    (
        Text::ClipTargetEmpty,
        "The clipboard format {target} is empty",
    ),
    // The clipboard on macOS
    (
        Text::ClipPasteboardWriteRefused,
        "Writing to the clipboard failed: NSPasteboard refused every format",
    ),
    (
        Text::ClipPasteboardUnavailable,
        "The clipboard is unavailable",
    ),
    // The clipboard on Windows
    (
        Text::ClipWriteFailed,
        "Writing to the clipboard failed: {error}",
    ),
    (
        Text::ClipRegisterFailed,
        "Cannot register the clipboard format {name}",
    ),
    (Text::ClipBusy, "The clipboard is busy; try again shortly"),
    (
        Text::ClipEmptyFailed,
        "Emptying the clipboard failed: {error}",
    ),
    (
        Text::ClipWriteFailedPlain,
        "Writing to the clipboard failed",
    ),
    (
        Text::ClipAllocFailed,
        "Allocating clipboard memory failed: {error}",
    ),
    (Text::ClipLockFailed, "Locking the clipboard memory failed"),
    // The docx subcommand
    (
        Text::DocxUsage,
        "mathtype-rs docx <main tex> -o <output docx> [--preset NAME|FILE] [--bibliography refs.bib] [--csl style.csl] [--pandoc PATH]\n\
        \n\
        --preset       document layout preset; the built-in one is school-thesis, or give an INI file\n\
        --equation-numbering  equation numbering style plain, chapter or section; overrides the preset\n\
        --equation-start      first number of each numbering sequence; overrides the preset\n\
        --bibliography bibliography library handed to pandoc (--citeproc)\n\
        --csl          citation style handed to pandoc\n\
        --pandoc       the pandoc executable (overrides the preset's binary)",
    ),
    (
        Text::DocxMissingValue,
        "{name} needs a value\n\
        {USAGE}",
    ),
    (
        Text::DocxBadNumbering,
        "--equation-numbering takes plain, chapter or section, not {name}",
    ),
    (
        Text::DocxBadStart,
        "--equation-start needs a positive whole number, not {text}",
    ),
    (
        Text::DocxZeroStart,
        "--equation-start needs a positive whole number and cannot be 0",
    ),
    (
        Text::DocxUnknownOption,
        "Unknown option {other}\n\
        {USAGE}",
    ),
    (
        Text::DocxTooManyInputs,
        "Only one main tex file can be given; {name} is one too many\n\
        {USAGE}",
    ),
    (
        Text::DocxNoInput,
        "The main tex file is missing\n\
        {USAGE}",
    ),
    (
        Text::DocxNoOutput,
        "The output file (-o) is missing\n\
        {USAGE}",
    ),
    (
        Text::DocxNumberingNeedsPreset,
        "Equation numbering belongs to the layout stage; --equation-numbering and --equation-start need --preset",
    ),
    (Text::DocxCannotRead, "Cannot read {path}: {error}"),
    (
        Text::DocxNotADocx,
        "pandoc's output is not a readable docx: {error}",
    ),
    (
        Text::DocxLayoutFailed,
        "Applying the document layout preset failed: {error}",
    ),
    (
        Text::DocxNumberingWriteFailed,
        "Writing the numbering settings failed: {error}",
    ),
    (
        Text::DocxWriteFailed,
        "Writing the docx with the layout applied failed: {error}",
    ),
    (Text::DocxFailureLine, "#{index} {location}: {error}"),
    (
        Text::DocxNotAllConverted,
        "Not every equation was converted: {total} in all, {succeeded} converted\n\
        {failures}",
    ),
    (Text::DocxCannotWrite, "Cannot write {path}: {error}"),
    (
        Text::DocxAppliedLayout,
        "Applied the document layout preset \"{name}\"",
    ),
    (
        Text::DocxNoEquations,
        "The document has no equations; the equation stage is skipped",
    ),
    (
        Text::DocxConverted,
        "{count} equations were converted to MathType embedded objects",
    ),
    (Text::DocxWrote, "Wrote {path}"),
    (
        Text::DocxPresetUnreadable,
        "Cannot read the preset {value}: {error}",
    ),
    (Text::DocxPresetError, "{value}: {error}"),
    (
        Text::DocxInputCycle,
        "\\input is nested more than {MAX_INPUT_DEPTH} levels; check for a circular reference",
    ),
    (
        Text::DocxInputUnreadable,
        "Cannot read {path}, the file of \\input{{{name}}}: {error}",
    ),
    (
        Text::DocxPandocMissing,
        "pandoc ({pandoc}) was not found. Install pandoc, then use --pandoc to name its path.",
    ),
    (
        Text::DocxPandocCannotRun,
        "Cannot run pandoc ({pandoc}): {error}",
    ),
    (
        Text::DocxPandocWaitFailed,
        "Waiting for pandoc failed: {error}",
    ),
    (Text::DocxPandocFailed, "pandoc failed"),
    (
        Text::DocxHandoffFailed,
        "Handing the LaTeX to pandoc failed: {error}",
    ),
    (
        Text::DocxPandocStderr,
        "{prefix}:\n\
        {stderr}",
    ),
    (Text::DocxPandocNoOutput, "pandoc wrote no docx"),
    // The batch-convert and format-equations subcommands
    (
        Text::BatchUsage,
        "mathtype-rs batch-convert <in.docx> [--to latex|mathml|omath|png|ole] [--mode report|replace|export] [--dpi N] [--size pt] [--out <path>] [--json] [--dry-run]\n\
        \n\
        --to      target format (default latex)\n\
        --mode    report=list only, document unchanged; export=one output file per item, document unchanged; replace=replace inside the document (default report)\n\
        --dpi     image resolution (default 300)\n\
        --size    type size of the images in points (default 12)\n\
        --out     replace: output docx path (default <name>-converted.docx); report/export: output directory (default <name>-batch)\n\
        --json    also write a machine-readable report.json\n\
        --dry-run print the preview statistics only and do nothing",
    ),
    (Text::BatchUnreadable, "[unreadable]"),
    (
        Text::BatchInterrupted,
        "interrupted; stopping after this item's predecessors; the items already done are kept",
    ),
    (
        Text::BatchSummary,
        "Batch conversion{outcome}: {total} in all, {succeeded} succeeded, {failed} failed{failures}",
    ),
    (Text::BatchAborted, " (aborted)"),
    (Text::BatchDone, " (done)"),
    (Text::BatchFailuresHead, "; failures:"),
    //
    (
        Text::FormatUsage,
        "mathtype-rs format-equations <in.docx> (--preset <id|name|file> | --from <clipboard|new-equation>) [--only <1,3>] [--out <path>] [--json]\n\
        \n\
        --preset  id or name of a built-in preset (default, classic, compact, large-print), or a preset file\n\
        --from    take the preferences of the equation on the clipboard (clipboard), or the editor's new-equation preferences (new-equation)\n\
        --only    handle only the objects with these numbers, 1-based and comma-separated; the numbers count the formatable embedded objects in document order\n\
        --out     output docx path (default <name>-formatted.docx)\n\
        --json    also write a machine-readable report.json\n\
        \n\
        --preset and --from are mutually exclusive. Resets the sizes, styles and spacing of every embedded equation object without changing how it is embedded or any other part. The equation tree keeps neither colors nor ruler records; such records are not written back, and the per-item results give the number of skipped items.",
    ),
    (
        Text::FormatInterrupted,
        "Interrupted; the current item was not processed, the items already done are kept",
    ),
    (
        Text::FormatNoObjects,
        "The document has no equation objects; no document was written",
    ),
    (
        Text::FormatSummary,
        "Formatting equations{outcome}: {total} in all, {succeeded} succeeded, {failed} failed{failures}",
    ),
    (Text::FormatFailuresHead, ", failures:"),
    // The formula library, the recent files and the Small Bar
    (Text::LibraryUntitled, "Untitled equation"),
    //
    (
        Text::SmallBarUnreadable,
        "The Small Bar cannot be read: {error}",
    ),
    (
        Text::SmallBarSkipped,
        "{count} Small Bar entries could not be restored and were skipped (lines {lines})",
    ),
    (
        Text::RecentWriteFailed,
        "The recent file list cannot be written: {error}",
    ),
    // The settings
    (Text::SettingsNameEmpty, "A function name cannot be empty"),
    (
        Text::SettingsNameTooLong,
        "A function name has at most {MAX_FUNCTION_LEN} characters; this one has {length}",
    ),
    (
        Text::SettingsNameLettersOnly,
        "A function name can contain letters only",
    ),
    // The palette and spacing sheets
    (
        Text::PaletteSheetColumns,
        "Palette\tEntry\tTemplate\n\
        ",
    ),
    (
        Text::PaletteSheetReadme,
        "Glyph sheet of the palette Greek letters\n\
        \n\
        One picture per Greek letter, named after the code point of the character, for example U+03B1.png.\n\
        \n\
        Each picture shows one row in three parts: the character inserted by the palette entry, a quad space, and the same character typed by hand. The two paths should draw the same glyph. When they differ, the two parts visibly differ.\n\
        \n\
        The template entries have a picture of their own, named T-<palette number>-<entry number>.png; templates.txt lists the palette and template name of every file. Every empty slot in the picture is filled with the sample letter a, so the shape of the construct can be seen.\n\
        \n\
        Files of the same name this command wrote before (U+*.png, T-*.png, README.txt, templates.txt, font-report.txt) are removed first, so an entry removed from a palette leaves no old picture behind; other files are left alone.\n\
        \n\
        Where the fonts come from is in font-report.txt in the same directory. A font slot marked as a substitute or missing makes the glyphs fall back to Latin Modern Math; the pictures cannot show face differences then and serve as a shape reference only.\n\
        ",
    ),
    //
    (
        Text::SpacingSheetTitle,
        "# Spacing sheets\n\
        \n\
        ",
    ),
    (
        Text::SpacingSheetFormula,
        "Formula: {FORMULA}\n\
        \n\
        ",
    ),
    (
        Text::SpacingSheetTableIntro,
        "One line per preset. The values are the items of the spacing table, as percentages of the full size. Items 16, 17 and 22 are relative to the normal value.\n\
        The last six items go into the style preset only: not into the dialog, and not into MTEF.\n\
        \n\
        Preset\t",
    ),
    (
        Text::SpacingSheetReadme,
        "Spacing sheets\n\
        \n\
        One picture per built-in preset, named spacing-<preset id>.png. The four presets are, in order, default, classic MathType, compact and large-print. The differences between the four pictures of the same formula come from each preset's sizes and spacing table.\n\
        \n\
        spacing-sheet.txt lists the spacing table each picture uses. Values are percentages of the full size; items 16, 17 and 22 (operator spacing, non-operator spacing, radical width) are relative to the normal value. The last six items go into the style preset only: not into the dialog, and not into MTEF.\n\
        \n\
        Files of the same name this command wrote before (spacing-*.png, spacing-sheet.txt, README.txt, font-report.txt) are removed first; other files are left alone.\n\
        \n\
        Where the fonts come from is in font-report.txt in the same directory. A font slot marked as a substitute or missing makes the glyphs fall back to Latin Modern Math; the pictures cannot show face differences then and serve as a shape reference only.\n\
        ",
    ),
    // Messages the conversion bridge hands to the add-ins
    (
        Text::BridgeBinaryDocument,
        "The document is in the Word 97-2003 or WPS binary format (.doc, .wps), or it is an encrypted .docx. The conversion service can only rewrite unencrypted .docx files; save a copy as a Word document (.docx) and try again.",
    ),
    (
        Text::BridgeCountMismatch,
        "The selection and the conversion bridge see different numbers of equation objects ({expected} requested, {found} in the document); format the whole document instead",
    ),
    (Text::BridgeNoEquation, "The editor produced no equation"),
];
