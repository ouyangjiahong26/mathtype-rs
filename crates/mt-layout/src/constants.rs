//! Every tunable number the layout engine uses, in em units unless stated otherwise.
//!
//! The values follow the classic math typesetting tradition (Knuth, *The TeXbook*, chapters 17
//! and 18): inter-atom spacing is the 3/18, 4/18 and 5/18 em thin/medium/thick trio, and the
//! template gaps are the usual order of magnitude found in Computer Modern.

// ---------------------------------------------------------------------------------------------
// Inter-atom spacing (TeXbook chapter 18, rule 20)
// ---------------------------------------------------------------------------------------------

/// Space between two ordinary atoms, and the unit of the "thin" space (3/18 em).
pub const THIN_KERN: f64 = 3.0 / 18.0;

/// Space around binary operators and relations in the "medium" class (4/18 em).
pub const MEDIUM_KERN: f64 = 4.0 / 18.0;

/// Space around relations in the "thick" class (5/18 em).
pub const THICK_KERN: f64 = 5.0 / 18.0;

/// Gap between a Chinese, Japanese or Korean character and a Latin letter, a digit or an ordinary
/// math variable: Word's automatic Asian/Latin spacing, which MathType follows, of 1/4 em.
pub const CJK_LATIN_KERN: f64 = 0.25;

/// Space between a typed delimiter and the material inside its pair.
///
/// MathType's spacing table sets the gap a delimiter keeps from the material it encloses at 5% of
/// an em, and its preview of `f(x)` leaves that gap beside the letter, where the faces' own
/// bearings leave almost none.
pub const DELIMITER_SPACE: f64 = 0.05;

// ---------------------------------------------------------------------------------------------
// Fractions
// ---------------------------------------------------------------------------------------------

/// Thickness of the fraction rule.
pub const FRAC_RULE_THICKNESS: f64 = 0.04;

/// Clearance between the rule and the numerator above it, and the denominator below it.
pub const FRAC_RULE_GAP: f64 = 0.1;

/// Clearance used instead of [`FRAC_RULE_GAP`] when the fraction has no rule.
pub const FRAC_NOBAR_GAP: f64 = 0.2;

/// How far the numerator is raised and the denominator lowered for a slash fraction.
pub const FRAC_SLASH_SHIFT: f64 = 0.4;

/// Space between the numerator, the slash and the denominator of a slash fraction.
pub const FRAC_SLASH_KERN: f64 = 0.05;

// ---------------------------------------------------------------------------------------------
// Radicals
// ---------------------------------------------------------------------------------------------

/// Thickness of the radical's overbar.
pub const RADICAL_RULE_THICKNESS: f64 = 0.04;

/// Gap between the top of the radicand and the overbar.
pub const RADICAL_RULE_GAP: f64 = 0.1;

/// Space between the radical sign and the radicand.
pub const RADICAL_KERN: f64 = 0.05;

/// Gap between the raised root index and the overbar.
pub const RADICAL_INDEX_GAP: f64 = 0.1;

// ---------------------------------------------------------------------------------------------
// Scripts and limits
// ---------------------------------------------------------------------------------------------

/// Extra offset added to half [`SCRIPT_REFERENCE_HEIGHT`] when raising a superscript.
pub const SCRIPT_OFFSET: f64 = 0.15;

/// Height of the principal lowercase letter, half of which sets the standard superscript raise.
///
/// A superscript is raised by a fixed distance from the baseline, as in TeX's `sup_shift`, so a
/// tall base or the ink of an accent does not lift it. Only a base that has grown into a template,
/// see [`TALL_BASE_HEIGHT`], is cleared separately.
pub const SCRIPT_REFERENCE_HEIGHT: f64 = 0.45;

/// Extra offset added to the base depth when lowering a subscript.
pub const SUBSCRIPT_OFFSET: f64 = 0.15;

/// Space between a base and the scripts beside it.
pub const SCRIPT_KERN: f64 = 0.05;

/// Minimum clearance around a raised superscript: above a subscript, and above the top of a base
/// tall enough to anchor it there.
pub const SCRIPT_MIN_GAP: f64 = 0.07;

/// Base height above which a superscript is anchored to the base's top instead of the standard
/// raise.
///
/// The tallest ordinary glyphs, the parentheses, brackets, braces, slash and summation sign, reach
/// 0.75 em above the baseline. A base past this height has grown into a template, such as a
/// stretched delimiter, a fraction or a matrix, and the standard raise would leave the superscript
/// inside its ink.
pub const TALL_BASE_HEIGHT: f64 = 0.8;

/// Clearance between a base and limits stacked above or below it.
pub const LIMIT_GAP: f64 = 0.15;

// ---------------------------------------------------------------------------------------------
// Delimiters, radicals and accents that grow
// ---------------------------------------------------------------------------------------------

/// How far a delimiter is moved back towards the body it encloses.
pub const FENCE_KERN: f64 = 0.05;

/// Thickness of each stroke a tall angle bracket is drawn with.
pub const ANGLE_STROKE_THICKNESS: f64 = 0.04;

/// Ink height a double-bar fence keeps when the material it encloses is shorter, in em.
///
/// MathType records the two double-bar decorations in its expansion face and draws them as one
/// prepared glyph, so a short body does not shrink the bar to its plain character. The plain
/// `‖` is 0.694 em of ink sitting on the baseline; MathType's bar around a single dotted letter
/// comes out 12% taller, about 9.4 pt at 12 pt, which is this value. A fence shares the extra
/// height evenly above and below its body. A parallel sign laid out as a plain character is
/// stretched about its baseline, so whatever ink its face puts above and below the baseline grows
/// by the same factor.
pub const DOUBLE_BAR_MIN_EXTENT: f64 = 0.78;

/// How much wider a tall angle bracket grows per unit of height and base width.
///
/// MathType draws a tall angle bracket as two strokes meeting at mid-height instead of assembling
/// it from face pieces, and makes it `1 / ANGLE_WIDTH_DIVISOR` as wide as the height it spans.
pub const ANGLE_WIDTH_DIVISOR: f64 = 10.0;

/// Accent sizes tried in order; the first one wide enough to cover the base is used.
pub const ACCENT_SCALES: [f64; 6] = [1.0, 1.2, 1.45, 1.75, 2.1, 2.6];

/// Clearance between the base and the accent over or under it.
pub const ACCENT_GAP: f64 = 0.1;

/// Thickness of an accent drawn as a rule (`Bar`, `Line`, `Strike`).
pub const ACCENT_RULE_THICKNESS: f64 = 0.06;

/// Clearance between the two rules of a doubled line accent (`Line`). The rules are one rule
/// thickness apart, so the same gap reads the same at every size preset.
pub const ACCENT_DOUBLE_RULE_GAP: f64 = 0.06;

/// Width of a hat accent, in em.
///
/// MathType does not take the hat from a face: it draws two thin arms meeting at an apex. The
/// narrow hat keeps this width whatever its base is; the wide one stretches past it to cover the
/// base.
pub const ACCENT_HAT_WIDTH: f64 = 0.44;

/// Height of a hat accent's ink, in em.
///
/// The ink envelope is this tall. The apex sits `ACCENT_HAT_HEIGHT - ACCENT_HAT_THICKNESS` above
/// the ends of the two arms.
pub const ACCENT_HAT_HEIGHT: f64 = 0.18;

/// Thickness of each stroke a hat accent is drawn with.
///
/// MathType draws the hat at a fixed weight of its own rather than one the rule presets scale,
/// the way [`ANGLE_STROKE_THICKNESS`] fixes a stroked bracket. It reads like the fraction rule at
/// the default presets, and it replaces the heavy wedge a text face carries for U+02C6.
pub const ACCENT_HAT_THICKNESS: f64 = 0.04;

/// Shortest arrow a labeled arrow template draws, in em.
///
/// A label wider than this stretches the arrow to cover it; a narrow label leaves the shortest
/// shaft MathType draws.
pub const ARROW_MIN_WIDTH: f64 = 0.9;

/// Gap between the two arrows of a large-over-small or small-over-large pair, in em.
pub const ARROW_PAIR_GAP: f64 = 0.14;

/// Font scale of the smaller arrow in a size pair, relative to the larger one.
pub const ARROW_SMALL_SCALE: f64 = 0.72;

/// Height of the half circle an arc accent draws, in em.
pub const ARC_RISE: f64 = 0.28;

/// Shortest arc an arc accent draws, in em.
pub const ARC_MIN_WIDTH: f64 = 0.5;

/// Length of the tick at the left end of the joint status rule, in em.
pub const JOINT_STATUS_TICK: f64 = 0.35;

// ---------------------------------------------------------------------------------------------
// Matrices
// ---------------------------------------------------------------------------------------------

/// Minimum space between two matrix columns.
pub const MATRIX_COL_SEPARATION: f64 = 0.5;

/// Thickness of a matrix partition line, in em.
pub const MATRIX_RULE_THICKNESS: f64 = 0.04;

/// Length of one dash of a dashed matrix partition line, in em.
pub const MATRIX_LINE_DASH: f64 = 0.15;

/// Gap between the dashes or the dots of a matrix partition line, in em.
pub const MATRIX_LINE_GAP: f64 = 0.1;

/// Minimum baseline-to-baseline distance between the rows of a line stack, in em.
///
/// MathType measures line spacing from the baseline of one row to the baseline of the next and
/// writes a factory setting of 150% of the full typesize. A tall row pushes its neighbours past
/// this distance so that their ink stays apart by [`LINE_STACK_GAP`]. A style preset overrides
/// the distance through the `line-spacing` key of [`crate::Spacing`].
pub const LINE_SPACING: f64 = 1.5;

/// Minimum baseline-to-baseline distance between the rows of a matrix or table, in em.
///
/// This is MathType's matrix row spacing, a setting separate from the line spacing above even
/// though both start at 150%. A style preset overrides it through the `matrix-row-spacing` key
/// of [`crate::Spacing`].
pub const MATRIX_ROW_SPACING: f64 = 1.5;

/// Clear space kept between the ink of two rows of a table or line stack, in em.
///
/// MathType spaces the rows 150% of the full typesize apart, which leaves half a typesize of
/// clear space under a row whose ink is a full typesize tall. A row taller than that pushes its
/// neighbours apart, so the clear space stays this wide and the fixed 150% distance becomes the
/// minimum baseline-to-baseline distance instead of the only one.
pub const LINE_STACK_GAP: f64 = 0.5;

// ---------------------------------------------------------------------------------------------
// Placeholders and previews
// ---------------------------------------------------------------------------------------------

/// Width of the placeholder drawn for an empty argument slot.
pub const EMPTY_SLOT_WIDTH: f64 = 0.5;

/// Height of the placeholder drawn for an empty argument slot, above the baseline.
pub const EMPTY_SLOT_HEIGHT: f64 = 0.7;

/// Depth of the placeholder drawn for an empty argument slot, below the baseline.
pub const EMPTY_SLOT_DEPTH: f64 = 0.2;

/// Stroke width of the dashed outline drawn around an empty argument slot, in points.
pub const PLACEHOLDER_STROKE: f64 = 0.5;

/// Length of one dash (and of the gap after it) in the placeholder outline, in points.
pub const PLACEHOLDER_DASH: f64 = 1.0;

/// Padding added around the root box when building an SVG `viewBox`, in em.
pub const SVG_PADDING: f64 = 0.3;
