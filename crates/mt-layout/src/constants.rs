//! Layout numbers that are not part of the spacing table, in em units unless stated otherwise.
//!
//! The tunable spacing dimensions live in [`crate::Spacing`], which holds MathType's factory
//! percentages. What remains here is fixed by the typeface design or the engine: the normal values
//! the three percentage-of-normal items scale, the weights of strokes drawn rather than taken from
//! a face, and the sizes of the placeholder and the arrow templates.

// ---------------------------------------------------------------------------------------------
// Inter-atom spacing normals (TeXbook chapter 18, rule 20)
// ---------------------------------------------------------------------------------------------

/// Normal space between two ordinary atoms, 3/18 em, that `non-operator-spacing` scales.
pub const THIN_KERN: f64 = 3.0 / 18.0;

/// Normal space around binary operators, 4/18 em, that `operator-spacing` scales.
pub const MEDIUM_KERN: f64 = 4.0 / 18.0;

/// Normal space around relations, 5/18 em, that `operator-spacing` scales.
pub const THICK_KERN: f64 = 5.0 / 18.0;

// ---------------------------------------------------------------------------------------------
// Scripts
// ---------------------------------------------------------------------------------------------

/// Base height above which a superscript is anchored to the base's top instead of the standard
/// raise.
///
/// The tallest ordinary glyphs, the parentheses, brackets, braces, slash and summation sign, reach
/// 0.75 em above the baseline. A base past this height has grown into a template, such as a
/// stretched delimiter, a fraction or a matrix, and the standard raise would leave the superscript
/// inside its ink.
pub const TALL_BASE_HEIGHT: f64 = 0.8;

// ---------------------------------------------------------------------------------------------
// Delimiters and accents that grow
// ---------------------------------------------------------------------------------------------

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
// Matrices and line stacks
// ---------------------------------------------------------------------------------------------

/// Length of one dash of a dashed matrix partition line, in em.
pub const MATRIX_LINE_DASH: f64 = 0.15;

/// Gap between the dashes or the dots of a matrix partition line, in em.
pub const MATRIX_LINE_GAP: f64 = 0.1;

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
