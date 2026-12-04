//! The layout engine: walks the equation tree and produces positioned boxes.
//!
//! The engine is a direct translation of the classic math typesetting rules (Knuth, *The TeXbook*,
//! chapters 17 and 18) to the shape of [`mt_core`]'s tree:
//!
//! * a row is laid out left to right, inserting inter-atom spacing between neighbours according to
//!   their [`Class`], with a leading or trailing binary operator demoted to an ordinary atom;
//! * arguments of templates (fraction rule, radicand, scripts, limits, accents, table cells) are
//!   laid out one nesting level deeper, which selects `script_scale` and then
//!   `script_script_scale`;
//! * templates are placed around their arguments by the constants in [`crate::constants`], and
//!   the pieces that have to grow (delimiters, radicals, accents) are fitted to the material they
//!   cover.
//!
//! Every number is in points and every leaf records the position it must be drawn at, so no
//! metric lookup happens a second time when the boxes are drawn.

use std::cell::RefCell;

use mt_core::faces::{SYMBOL_RADICAL, is_integral_sign};
use mt_core::{
    Accent, AccentKind, ArrowKind, BigOp, Char, Class, Delim, Fence, FenceAlign, Font, Frac,
    FracKind, LabeledArrow, Limits, LineStyle, Math, MathStyle, Matrix, MatrixKind, Node, Path,
    Scripts, Side, Size, Sqrt, Styled, TextRun, VerticalAlign, is_cjk,
};

use crate::constants::*;
use crate::spacing::Spacing;
use crate::variants::math_variant;
use crate::{Box, FontMetrics, LayoutStyle, PieceFace};

/// A laid-out box together with its extents in points, relative to its own baseline origin.
struct Laid {
    node: Box,
    w: f64,
    h: f64,
    d: f64,
    /// How far past `w` a superscript must start so that it clears the glyph's ink, in points.
    ///
    /// Only a box laid out from a single glyph carries one; every composition reports zero,
    /// which leaves a superscript at the advance width as before.
    italic_correction: f64,
    /// Top of the material a superscript beside this box has to clear, in points.
    ///
    /// Normally the box's own height. An accent raises the box but is not material the superscript
    /// must clear, so an accented box reports its base's value and leaves the superscript where the
    /// baseline puts it.
    script_top: f64,
}

impl Laid {
    fn new(node: Box, w: f64, h: f64, d: f64) -> Self {
        Self {
            node,
            w,
            h,
            d,
            italic_correction: 0.0,
            script_top: h,
        }
    }
}

/// Everything the recursion needs to know about where it is.
#[derive(Clone)]
struct Ctx<'a> {
    metrics: &'a dyn FontMetrics,
    style: &'a LayoutStyle,
    /// Nesting level, which selects the size factor.
    level: u8,
    /// Whether the material is a limit slot, whose line stacks take the limit line spacing.
    limit_line: bool,
    /// Face imposed by an enclosing [`Node::Styled`].
    font_override: Option<Font>,
    /// Size factor applied on top of the nesting level, used to draw a large operator's own glyph
    /// at display size while its scripts stay at script size.
    scale: f64,
    /// Points the material at this level is set at, when a size class or an explicit size named
    /// them. It applies to the material at this level only: nested slots take their own
    /// positional size, the way typesizes work, and a level change drops it.
    own_size: Option<f64>,
    /// Set while row anchors are being recorded.
    tracking: Option<Tracking<'a>>,
}

/// Where the node being laid out sits in the tree and where its rows are recorded.
#[derive(Clone)]
struct Tracking<'a> {
    recorder: &'a Recorder,
    /// Path of the node being laid out, as [`mt_core::Path`] addresses it.
    path: Path,
}

/// Collects the row anchors of one layout run.
#[derive(Default)]
struct Recorder {
    rows: RefCell<Vec<RowAnchor>>,
}

impl<'a> Ctx<'a> {
    fn at_level(&self, level: u8) -> Self {
        Self {
            level,
            own_size: None,
            ..self.clone()
        }
    }

    /// Context for a limit slot, which spaces its own lines with the limit line spacing.
    fn limit_line(&self) -> Self {
        Self {
            limit_line: true,
            ..self.clone()
        }
    }

    /// Context for material drawn `factor` times larger or smaller than this one.
    fn scaled(&self, factor: f64) -> Self {
        Self {
            scale: self.scale * factor,
            ..self.clone()
        }
    }

    /// Context for the node held in slot `slot` of the node being laid out.
    fn slot(&self, slot: usize) -> Self {
        match &self.tracking {
            Some(tracking) => Self {
                tracking: Some(Tracking {
                    recorder: tracking.recorder,
                    path: tracking.path.child(slot),
                }),
                ..self.clone()
            },
            None => self.clone(),
        }
    }

    /// Reserve the anchor of the row about to be laid out, so rows come out outermost first.
    fn begin_row(&self, ox: f64, oy: f64) -> Option<usize> {
        let tracking = self.tracking.as_ref()?;
        let mut rows = tracking.recorder.rows.borrow_mut();
        rows.push(RowAnchor {
            path: tracking.path.clone(),
            origin: (ox, oy),
            offsets: Vec::new(),
            advances: Vec::new(),
            width: 0.0,
            height: 0.0,
            depth: 0.0,
        });
        Some(rows.len() - 1)
    }

    /// Fill in the geometry of a row reserved by [`Ctx::begin_row`].
    fn finish_row(&self, anchor: Option<usize>, shape: RowShape) {
        if let (Some(anchor), Some(tracking)) = (anchor, self.tracking.as_ref()) {
            let mut rows = tracking.recorder.rows.borrow_mut();
            let row = &mut rows[anchor];
            row.offsets = shape.offsets;
            row.advances = shape.advances;
            row.width = shape.width;
            row.height = shape.height;
            row.depth = shape.depth;
        }
    }

    /// Move the anchors recorded for this subtree, after its box was moved by `(dx, dy)`.
    ///
    /// Templates lay their arguments out at the origin and place them afterwards, so the anchors
    /// of everything below this node — this node's own row included — follow the same shift.
    fn shift_rows(&self, dx: f64, dy: f64) {
        let Some(tracking) = self.tracking.as_ref() else {
            return;
        };
        let prefix = tracking.path.as_slice();
        for anchor in tracking.recorder.rows.borrow_mut().iter_mut() {
            if anchor.path.as_slice().starts_with(prefix) {
                anchor.origin.0 += dx;
                anchor.origin.1 += dy;
            }
        }
    }

    /// Font size in points at this nesting level and scale.
    fn size(&self) -> f64 {
        match self.own_size {
            Some(size) => size,
            None => self.style.size_at(self.level) * self.scale,
        }
    }

    /// `units` em expressed in points at this nesting level.
    fn em(&self, units: f64) -> f64 {
        units * self.size()
    }

    /// A spacing dimension expressed as a percentage of the full typesize, in points.
    ///
    /// MathType's distance dimensions are percentages of the full typesize, so they do not scale
    /// down with the nesting level.
    fn percent(&self, value: f64) -> f64 {
        self.style.size * value / 100.0
    }
}

/// Baseline origin of one row box plus the x offset of every insertion point in that row.
///
/// Insertion points are the places an editor can put a caret between two items, so a row of `n`
/// items has `n + 1` of them: the row's left edge, the start of each item, and the row's right
/// edge.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RowAnchor {
    /// Path of the row, exactly as [`mt_core::Path`] addresses it (root row = `Path::root()`).
    pub path: Path,
    /// `(x, y)` of the row's baseline-left corner, in root-box coordinates.
    pub origin: (f64, f64),
    /// One entry per insertion position: `offsets.len() == row.len() + 1`, offset 0 is the row's
    /// left edge, offset `i` is the x where item `i` starts, the last entry is the row's right
    /// edge. Offsets are relative to `origin.0`.
    pub offsets: Vec<f64>,
    /// One entry per item: the advance the item takes, without the inter-atom spacing on either
    /// side of it. An empty row has no items and so no advances.
    ///
    /// The insertion offsets of a row cut at its alignment points jump over the column gaps, so
    /// the width of an item cannot be read back from them. This list carries it.
    pub advances: Vec<f64>,
    /// Width of the row's own box in points, relative to `origin.0`.
    ///
    /// An empty row takes it from the placeholder it draws, which its single insertion offset
    /// does not cover.
    pub width: f64,
    /// Extent of the row above the baseline in points.
    pub height: f64,
    /// Extent of the row below the baseline in points.
    pub depth: f64,
}

impl RowAnchor {
    /// A row at `path` whose baseline-left corner is `origin`, with the given insertion offsets.
    pub fn new(path: Path, origin: (f64, f64), offsets: Vec<f64>) -> Self {
        Self {
            path,
            origin,
            offsets,
            advances: Vec::new(),
            width: 0.0,
            height: 0.0,
            depth: 0.0,
        }
    }

    /// The advance of every item in the row.
    pub fn with_advances(mut self, advances: Vec<f64>) -> Self {
        self.advances = advances;
        self
    }

    /// The row's own width and vertical extents, in points.
    pub fn with_extent(mut self, width: f64, height: f64, depth: f64) -> Self {
        self.width = width;
        self.height = height;
        self.depth = depth;
        self
    }
}

/// The geometry of one laid-out row, gathered while it is laid out and recorded when it is done.
#[derive(Default)]
struct RowShape {
    offsets: Vec<f64>,
    advances: Vec<f64>,
    width: f64,
    height: f64,
    depth: f64,
}

/// Lay `math` out, using `metrics` for glyph shapes and `style` for sizes.
///
/// The result is always an [`Box::HBox`] carrying the extents of the whole equation. Glyph and
/// rule coordinates are absolute within that box, measured from the baseline of its leftmost item,
/// with `y` growing downwards.
pub fn layout(math: &Math, metrics: &dyn FontMetrics, style: &LayoutStyle) -> Box {
    top_level(layout_tree(math, metrics, style, None))
}

/// Like [`layout`], but also report the caret geometry of every row it visited.
///
/// Anchors come out outermost first, in the same coordinate space as the returned box, and cover
/// the root row as well as every row inside a template slot. An empty row reports a single
/// insertion point at its left edge, matching its zero-length contents.
pub fn layout_with_anchors(
    math: &Math,
    metrics: &dyn FontMetrics,
    style: &LayoutStyle,
) -> (Box, Vec<RowAnchor>) {
    let recorder = Recorder::default();
    let root = top_level(layout_tree(math, metrics, style, Some(&recorder)));
    (root, recorder.rows.into_inner())
}

/// Lay out the body of `math`, recording row anchors into `recorder` when one is given.
fn layout_tree(
    math: &Math,
    metrics: &dyn FontMetrics,
    style: &LayoutStyle,
    recorder: Option<&Recorder>,
) -> Laid {
    let (level, own_size) = start_of(math.style, style);
    let ctx = Ctx {
        metrics,
        style,
        level: style.level.max(level),
        own_size,
        limit_line: false,
        font_override: None,
        scale: 1.0,
        tracking: recorder.map(|recorder| Tracking {
            recorder,
            path: Path::root(),
        }),
    };
    layout_node(&math.body, &ctx, 0.0, 0.0)
}

/// Wrap a laid-out body in the top-level horizontal box.
fn top_level(laid: Laid) -> Box {
    match laid.node {
        node @ Box::HBox { .. } => node,
        node => Box::HBox {
            items: vec![node],
            width: laid.w,
            height: laid.h,
            depth: laid.d,
        },
    }
}

/// The level a size class moves its material to.
///
/// The level is the one whose `smaller()` step the writer takes for the slots inside the class:
/// full size, the symbol class and the user classes step to the subscript, the subscript and
/// the sub-symbol step to the sub-subscript.
fn level_of(style: MathStyle) -> u8 {
    match style {
        MathStyle::Full
        | MathStyle::Text
        | MathStyle::Symbol
        | MathStyle::User1
        | MathStyle::User2 => 0,
        MathStyle::Script | MathStyle::SubSymbol => 1,
        MathStyle::ScriptScript => 2,
        _ => 0,
    }
}

/// Nesting level and own size an equation starts at, from its size class.
///
/// Every class fixes the level its material sits at. The ones that name a size rather than a
/// position also set the points of the top-level material directly.
fn start_of(style: MathStyle, layout: &LayoutStyle) -> (u8, Option<f64>) {
    let size = match style {
        MathStyle::Full | MathStyle::Text | MathStyle::Script | MathStyle::ScriptScript => None,
        other => Some(layout.tier_size(other)),
    };
    (level_of(style), size)
}

/// Lay out one node with its origin at `(ox, oy)`.
fn layout_node(node: &Node, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    match node {
        Node::Row(row) => layout_row(row, ctx, ox, oy),
        Node::Char(character) => layout_char(*character, ctx, ox, oy),
        Node::Text(run) => layout_text(run, ctx, ox, oy),
        Node::Space(space) => {
            let width = ctx.em(space.em(ctx.size()));
            Laid::new(Box::Kern { width }, width, 0.0, 0.0)
        }
        Node::Frac(frac) => layout_frac(frac, ctx, ox, oy),
        Node::Sqrt(sqrt) => layout_sqrt(sqrt, ctx, ox, oy),
        Node::Scripts(scripts) => layout_scripts(scripts, ctx, ox, oy),
        Node::Limits(limits) => layout_limits(limits, ctx, ox, oy),
        Node::Fence(fence) => layout_fence(fence, ctx, ox, oy),
        Node::Matrix(matrix) => layout_matrix(matrix, ctx, ox, oy),
        Node::Accent(accent) => layout_accent(accent, ctx, ox, oy),
        Node::LabeledArrow(arrow) => layout_labeled_arrow(arrow, ctx, ox, oy),
        Node::Big(big) => layout_big(big, ctx, ox, oy),
        Node::Styled(styled) => layout_styled(styled, ctx, ox, oy),
        Node::Align => zero_box(),
        Node::Error(message) => layout_message(message, ctx, ox, oy),
        // A node variant this version does not know takes no room. The assertion records the
        // skip in debug builds, where a caller can still tell which node went missing.
        _ => {
            debug_assert!(
                false,
                "a node variant this version does not know is skipped"
            );
            zero_box()
        }
    }
}

// -------------------------------------------------------------------------------------------
// Rows and inter-atom spacing
// -------------------------------------------------------------------------------------------

/// Lay out a horizontal sequence, inserting the spacing the atom classes call for.
fn layout_row(row: &[Node], ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    layout_row_from(row, 0, ctx, ox, oy)
}

/// Lay out a slice of a row whose first item sits at `first` in the row it was cut from.
///
/// The index keeps slot paths pointing at the original item, which is what lets a line split at
/// its alignment points keep the caret geometry of its whole row.
fn layout_row_from(row: &[Node], first: usize, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let anchor = ctx.begin_row(ox, oy);
    let mut offsets: Vec<f64> = Vec::with_capacity(row.len() + 1);
    if row.is_empty() {
        let laid = placeholder(ctx, ox, oy);
        // An empty row has no items, so the contract `offsets.len() == row.len() + 1` leaves a
        // single insertion point: the row's left edge. Reporting a second one would name caret
        // index `1`, which is outside the `0..=row.len()` the caret accepts.
        offsets.push(0.0);
        ctx.finish_row(
            anchor,
            RowShape {
                offsets,
                width: laid.w,
                height: laid.h,
                depth: laid.d,
                ..Default::default()
            },
        );
        return laid;
    }
    let mut atom_index = Vec::new();
    let mut atom_class = Vec::new();
    let mut atom_edge = Vec::new();
    for (index, node) in row.iter().enumerate() {
        if let Some(class) = node_class(node) {
            atom_index.push(index);
            atom_class.push(class);
            atom_edge.push(edge_chars(node));
        }
    }
    demote_binary_operators(&mut atom_class);

    let mut items: Vec<Box> = Vec::with_capacity(row.len());
    let mut advances: Vec<f64> = Vec::with_capacity(row.len());
    let mut pen = ox;
    let mut height = 0.0_f64;
    let mut depth = 0.0_f64;
    let mut script_top = 0.0_f64;
    let mut next_atom = 0_usize;
    let mut last_atom_end = ox;
    for (index, child) in row.iter().enumerate() {
        let mut atom = false;
        if atom_index.get(next_atom) == Some(&index) {
            if next_atom > 0 {
                let mut kern = class_space(atom_class[next_atom - 1], atom_class[next_atom], ctx);
                if let (Some(previous), Some(current)) =
                    (atom_edge[next_atom - 1], atom_edge[next_atom])
                {
                    kern += ctx.em(cjk_latin_space(previous.1, current.0, &ctx.style.spacing));
                }
                if kern != 0.0 {
                    items.push(Box::Kern { width: kern });
                    pen += kern;
                }
            }
            next_atom += 1;
            atom = true;
            // A negative space eats the spacing ahead of a fence, not the left bearing the
            // opening delimiter keeps on the base glyph it replaces.
            if starts_with_opening_delimiter(child) {
                pen = pen.max(last_atom_end);
            }
        }
        offsets.push(pen - ox);
        let laid = layout_node(child, &ctx.slot(first + index), pen, oy);
        pen += laid.w;
        advances.push(laid.w);
        height = height.max(laid.h);
        depth = depth.max(laid.d);
        // A superscript on the row clears the material its items put above the baseline; an accent
        // inside one item still does not lift it.
        script_top = script_top.max(laid.script_top);
        items.push(laid.node);
        if atom {
            last_atom_end = pen;
        }
    }
    let width = pen - ox;
    offsets.push(width);
    ctx.finish_row(
        anchor,
        RowShape {
            offsets,
            advances,
            width,
            height,
            depth,
        },
    );
    let mut laid = Laid::new(
        Box::HBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    );
    laid.script_top = script_top;
    laid
}

/// Whether a node's ink starts at an opening delimiter, on the bearing the base glyph declares.
///
/// A negative space ahead of such a node eats the spacing but not that bearing, so the row keeps
/// the node's cell at the previous atom's edge. Wrappers draw their body at their own origin, so
/// the node starts where its first item that draws ink does.
fn starts_with_opening_delimiter(node: &Node) -> bool {
    match node {
        Node::Char(character) => character.class == Class::Open,
        Node::Fence(fence) => fence.open.open().is_some(),
        Node::Matrix(matrix) => matrix
            .delims
            .unwrap_or_else(|| default_delims(matrix.kind))
            .0
            .open()
            .is_some(),
        Node::Styled(styled) => starts_with_opening_delimiter(&styled.body),
        Node::Scripts(scripts) => starts_with_opening_delimiter(&scripts.base),
        Node::Row(row) => row
            .iter()
            .find(|item| !matches!(item, Node::Space(_) | Node::Align))
            .is_some_and(starts_with_opening_delimiter),
        _ => false,
    }
}

/// Atom class of a node, driving the spacing between neighbours.
///
/// `None` means the node is not an atom at all and takes part in no spacing decision: explicit
/// space, alignment points and empty slots. Templates that TeX treats as a single inner atom
/// (fractions, tables, fenced groups) report [`Class::Inner`], and large operators report
/// [`Class::Op`], so their spacing follows the same table as characters.
fn node_class(node: &Node) -> Option<Class> {
    match node {
        Node::Char(character) => Some(character.class),
        Node::Text(_) | Node::Error(_) => Some(Class::Ord),
        Node::Space(_) | Node::Align => None,
        Node::Frac(_) | Node::Matrix(_) | Node::Fence(_) => Some(Class::Inner),
        Node::Sqrt(_) => Some(Class::Ord),
        Node::Scripts(scripts) => Some(node_class(&scripts.base).unwrap_or(Class::Ord)),
        Node::Limits(limits) => Some(node_class(&limits.base).unwrap_or(Class::Ord)),
        Node::Accent(accent) => Some(node_class(&accent.base).unwrap_or(Class::Ord)),
        Node::LabeledArrow(_) => Some(Class::Rel),
        Node::Big(_) => Some(Class::Op),
        Node::Styled(styled) => Some(
            styled
                .class
                .or_else(|| node_class(&styled.body))
                .unwrap_or(Class::Ord),
        ),
        Node::Row(row) => (!row.is_empty()).then_some(Class::Ord),
        // A node variant this version does not know takes part in no spacing decision.
        _ => None,
    }
}

/// Rewrite binary operators that have nothing to combine into ordinary atoms.
///
/// A `Bin` at the start of a row, after another `Bin`, an `Op`, a `Rel`, an `Open` or a `Punct`,
/// or in front of a `Rel`, a `Close` or a `Punct`, is unary and gets ordinary-atom spacing.
fn demote_binary_operators(classes: &mut [Class]) {
    for index in 0..classes.len() {
        if classes[index] != Class::Bin {
            continue;
        }
        let left_is_bad = index == 0
            || matches!(
                classes[index - 1],
                Class::Bin | Class::Op | Class::Rel | Class::Open | Class::Punct
            );
        let right_is_bad = index + 1 == classes.len()
            || matches!(classes[index + 1], Class::Rel | Class::Close | Class::Punct);
        if left_is_bad || right_is_bad {
            classes[index] = Class::Ord;
        }
    }
}

/// Spacing between two neighbouring atoms, in points.
///
/// Punctuation takes no kern on its left except after a punctuation mark or an inner atom. The
/// impossible entries — those a `Bin` would need to reach without being demoted — are filled in
/// with the ordinary-atom value, since [`demote_binary_operators`] has already rewritten them
/// away. The table stores which kern of the spacing table each pair takes, so a style preset
/// retunes all of them at once.
///
/// The thin class is the normal spacing [`THIN_KERN`] and is scaled by
/// `non-operator-spacing`; the medium and thick classes are the normal [`MEDIUM_KERN`] and
/// [`THICK_KERN`], scaled by `operator-spacing`. Both factors are percentages of the normal value.
///
/// A typed delimiter keeps `horizontal-fence-gap` from the material inside its pair, unlike the
/// classic table, which sets that side solid. That gap is a distance, so it is a percentage of
/// the full typesize rather than of the material's own size. MathType's own preview leaves that
/// gap beside a
/// letter it encloses, while the faces' bearings alone leave almost none, and a preview meant to
/// look like the embedded object follows it. The space goes inside the pair only, so a letter
/// before the opening delimiter and the material after the closing one still meet the delimiter's
/// cell.
fn class_space(left: Class, right: Class, ctx: &Ctx) -> f64 {
    let spacing = &ctx.style.spacing;
    match CLASS_SPACING[class_index(left)][class_index(right)] {
        1 => ctx.em(THIN_KERN * spacing.non_operator_spacing / 100.0),
        2 => ctx.em(MEDIUM_KERN * spacing.operator_spacing / 100.0),
        3 => ctx.em(THICK_KERN * spacing.operator_spacing / 100.0),
        4 => ctx.percent(spacing.horizontal_fence_gap),
        _ => 0.0,
    }
}

fn class_index(class: Class) -> usize {
    match class {
        Class::Ord => 0,
        Class::Op => 1,
        Class::Bin => 2,
        Class::Rel => 3,
        Class::Open => 4,
        Class::Close => 5,
        Class::Punct => 6,
        Class::Inner => 7,
        // A class this version does not know takes the ordinary-atom row.
        _ => 0,
    }
}

/// Rows are the left atom, columns the right one, both in [`class_index`] order; `0` is no kern,
/// `1` thin, `2` medium, `3` thick, `4` the space a typed delimiter keeps from its contents.
#[rustfmt::skip]
const CLASS_SPACING: [[u8; 8]; 8] = [
    //          Ord    Op     Bin    Rel    Open   Close  Punct  Inner
    /* Ord   */ [0,     1,     2,     3,     0,     4,     0,     0],
    /* Op    */ [1,     1,     2,     3,     1,     4,     0,     1],
    /* Bin   */ [2,     2,     2,     3,     2,     4,     0,     2],
    /* Rel   */ [3,     3,     2,     0,     3,     4,     0,     3],
    /* Open  */ [4,     4,     4,     4,     0,     0,     0,     4],
    /* Close */ [0,     1,     2,     3,     0,     0,     0,     1],
    /* Punct */ [1,     1,     2,     3,     1,     4,     1,     1],
    /* Inner */ [1,     1,     2,     3,     1,     4,     1,     1],
];

/// The space a CJK character and a Latin letter, digit or ordinary math variable get between them.
///
/// Word's automatic Asian/Latin spacing puts 1/4 em between East Asian text and Latin text, and
/// MathType follows it. The gap goes in only when one side is CJK and the other is an ordinary
/// atom, meaning a Latin letter, a digit or an ordinary math variable. Every other atom is left
/// alone: an operator or relation already carries its own class spacing, and a CJK character next
/// to a delimiter or punctuation takes no extra gap because that end point is not an ordinary
/// atom. Chinese next to Chinese keeps the face's own side bearings. A whitespace character takes
/// no gap, and an explicit `Node::Space` between two atoms does not suppress it, just as it does
/// not suppress the class spacing.
fn cjk_latin_space(left: (char, Class), right: (char, Class), spacing: &Spacing) -> f64 {
    let (left_cjk, right_cjk) = (is_cjk(left.0), is_cjk(right.0));
    if left_cjk == right_cjk || left.0.is_whitespace() || right.0.is_whitespace() {
        return 0.0;
    }
    let other = if left_cjk { right.1 } else { left.1 };
    if other == Class::Ord {
        spacing.cjk_latin_kern / 100.0
    } else {
        0.0
    }
}

/// The first and last glyph a node draws, with the atom class each one carries.
///
/// Only a node's outer glyphs take part in the CJK/Latin gap: a text run's first and last
/// character, a character's own glyph, a script's base on the left and its subscript or
/// superscript on the right, a fence's delimiters. Templates whose outermost ink is not a single
/// character, such as fractions, radicals and tables, report `None` and take no part in the rule.
fn edge_chars(node: &Node) -> Option<((char, Class), (char, Class))> {
    match node {
        Node::Char(character) => {
            let glyph = (character.ch, character.class);
            Some((glyph, glyph))
        }
        Node::Text(run) => {
            let mut chars = run.text.chars();
            let first = chars.next()?;
            let last = chars.next_back().unwrap_or(first);
            // A text run is set on ordinary atoms, whatever the faces the characters land in.
            Some(((first, Class::Ord), (last, Class::Ord)))
        }
        Node::Scripts(scripts) => {
            let base = edge_chars(&scripts.base)?;
            let right = scripts
                .sup
                .as_ref()
                .and_then(edge_chars)
                .map(|edge| edge.1)
                .or_else(|| scripts.sub.as_ref().and_then(edge_chars).map(|edge| edge.1))
                .unwrap_or(base.1);
            Some((base.0, right))
        }
        Node::Styled(styled) => {
            let (left, right) = edge_chars(&styled.body)?;
            let class = styled.class;
            Some((
                (left.0, class.unwrap_or(left.1)),
                (right.0, class.unwrap_or(right.1)),
            ))
        }
        Node::Big(big) => {
            edge_chars(&big.base).map(|(left, right)| ((left.0, Class::Op), (right.0, Class::Op)))
        }
        Node::Fence(fence) => {
            let left = fence.open.open()?;
            let right = fence.close.close()?;
            Some(((left, Class::Open), (right, Class::Close)))
        }
        Node::Row(row) => {
            let first = row
                .iter()
                .find_map(|child| edge_chars(child).map(|edge| edge.0))?;
            let last = row
                .iter()
                .rev()
                .find_map(|child| edge_chars(child).map(|edge| edge.1))?;
            Some((first, last))
        }
        _ => None,
    }
}

// -------------------------------------------------------------------------------------------
// Leaves
// -------------------------------------------------------------------------------------------

/// Lay one glyph of the tree, stretched vertically until its ink is at least `min_extent` points
/// tall.
///
/// The codepoint moves to the mathematical alphanumeric variant of the face, so the glyph the
/// metrics measure is the glyph the box draws. The stretch is about the glyph's baseline, so the
/// strokes keep their weight and only the ink reaches further above and below the line. A glyph
/// already that tall is drawn as it is.
fn glyph_leaf_at_least(ch: char, font: Font, ctx: &Ctx, ox: f64, oy: f64, min_extent: f64) -> Laid {
    let size = ctx.size();
    let ch = math_variant(ch, font);
    // The character width adjustment widens every character by a share of the full typesize.
    let advance =
        ctx.metrics.advance(ch, font) * size + ctx.percent(ctx.style.spacing.character_width);
    let height = ctx.metrics.height(ch, font) * size;
    let depth = ctx.metrics.depth(ch, font) * size;
    let extent = height + depth;
    let yscale = if extent > 0.0 && extent < min_extent {
        min_extent / extent
    } else {
        1.0
    };
    let glyph = Box::Glyph {
        ch,
        font,
        x: ox,
        y: oy,
        size,
        yscale,
        xscale: 1.0,
        variant: 0,
    };
    let mut laid = leaf(glyph, advance, height * yscale, depth * yscale);
    laid.italic_correction = ctx.metrics.italic_correction(ch, font) * size;
    laid
}

fn layout_char(character: Char, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let font = ctx
        .font_override
        .unwrap_or_else(|| match character.style_ref {
            // A user style names a slot rather than a face, so the preset decides how it draws.
            Some(style) => ctx.style.fonts.resolve_ref(style),
            None => ctx
                .style
                .fonts
                .resolve(character.ch, character.class, character.font),
        });
    // A parallel sign is drawn by MathType's expansion face as a prepared glyph taller than the
    // plain character, so the character keeps that floor even on its own.
    let min_extent = if is_double_bar_ch(character.ch) {
        ctx.em(DOUBLE_BAR_MIN_EXTENT)
    } else {
        0.0
    };
    let mut laid = glyph_leaf_at_least(character.ch, font, ctx, ox, oy, min_extent);
    // MathType's prime height puts the bottom of a prime's ink a fixed distance above the
    // baseline, so a prime typed as a character rises like a script.
    if is_prime_ch(character.ch) {
        let raise = ctx.percent(ctx.style.spacing.prime_height) + laid.d;
        translate(&mut laid.node, 0.0, -raise);
        laid.h += raise;
        laid.d = (laid.d - raise).max(0.0);
        laid.script_top = laid.h;
        // A single glyph comes wrapped in its own horizontal box, which top_level passes through
        // unchanged; keep its recorded extents in step with the raised ink.
        if let Box::HBox { height, depth, .. } = &mut laid.node {
            *height = laid.h;
            *depth = laid.d;
        }
    }
    laid
}

/// Whether `ch` is a prime character MathType raises by the prime height.
fn is_prime_ch(ch: char) -> bool {
    matches!(ch as u32, 0x2032..=0x2037)
}

fn layout_text(run: &TextRun, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let font = ctx
        .font_override
        .unwrap_or_else(|| ctx.style.fonts.text_font(run.font));
    text_leaf(run.text.chars(), font, ctx, ox, oy)
}

/// Unrepresentable construct: its message is set as upright text so a preview still shows it.
fn layout_message(message: &str, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let font = ctx.font_override.unwrap_or(Font::Upright);
    text_leaf(message.chars(), font, ctx, ox, oy)
}

/// Lay a run of characters that all share one face, tracking the pen and the extremes.
fn text_leaf(chars: impl Iterator<Item = char>, font: Font, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let mut items = Vec::new();
    let mut pen = ox;
    let mut height = 0.0_f64;
    let mut depth = 0.0_f64;
    let mut previous: Option<char> = None;
    for ch in chars {
        if let Some(previous_ch) = previous {
            let kern = ctx.em(cjk_latin_space(
                (previous_ch, Class::Ord),
                (ch, Class::Ord),
                &ctx.style.spacing,
            ));
            if kern != 0.0 {
                items.push(Box::Kern { width: kern });
                pen += kern;
            }
        }
        let laid = glyph_leaf_at_least(ch, font, ctx, pen, oy, 0.0);
        pen += laid.w;
        height = height.max(laid.h);
        depth = depth.max(laid.d);
        items.push(laid.node);
        previous = Some(ch);
    }
    let width = pen - ox;
    Laid::new(
        Box::HBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    )
}

/// The dashed box drawn where an argument slot was left empty.
fn placeholder(ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let width = ctx.em(EMPTY_SLOT_WIDTH);
    let height = ctx.em(EMPTY_SLOT_HEIGHT);
    let depth = ctx.em(EMPTY_SLOT_DEPTH);
    let rule = Box::Rule {
        x: ox,
        y: oy,
        width,
        height,
        depth,
        dashed: true,
    };
    leaf(rule, width, height, depth)
}

fn zero_box() -> Laid {
    Laid::new(
        Box::HBox {
            items: Vec::new(),
            width: 0.0,
            height: 0.0,
            depth: 0.0,
        },
        0.0,
        0.0,
        0.0,
    )
}

/// Wrap a leaf in the box that carries its extents.
fn leaf(inner: Box, w: f64, h: f64, d: f64) -> Laid {
    Laid::new(
        Box::HBox {
            items: vec![inner],
            width: w,
            height: h,
            depth: d,
        },
        w,
        h,
        d,
    )
}

/// Move every leaf of `node` by `(dx, dy)`.
fn translate(node: &mut Box, dx: f64, dy: f64) {
    match node {
        Box::HBox { items, .. } | Box::VBox { items, .. } => {
            for item in items {
                translate(item, dx, dy);
            }
        }
        Box::Glyph { x, y, .. } | Box::Rule { x, y, .. } | Box::FenceGlyph { x, y, .. } => {
            *x += dx;
            *y += dy;
        }
        Box::Stroke { points, .. } => {
            for point in points {
                point[0] += dx;
                point[1] += dy;
            }
        }
        Box::Kern { .. } => {}
    }
}

/// Move a subtree that was laid out at the origin to `(x, y)`, anchors included.
fn place(node: &mut Box, ctx: &Ctx, x: f64, y: f64) {
    translate(node, x, y);
    ctx.shift_rows(x, y);
}

// -------------------------------------------------------------------------------------------
// Fitting glyphs that have to grow
// -------------------------------------------------------------------------------------------

/// A glyph stretched to a required vertical extent.
struct Fitted {
    /// Advance width at the chosen shape.
    advance: f64,
    /// Glyph extent above its own baseline, after stretching.
    h: f64,
    /// Glyph extent below its own baseline, after stretching.
    d: f64,
    /// Font size in points, which stays at the surrounding size so strokes keep their weight.
    size: f64,
    /// Vertical stretch applied on top of the chosen shape.
    yscale: f64,
    /// Chosen vertical size variant, 0 for the base shape.
    variant: u16,
}

/// Fit `ch` to a vertical extent of `need` points.
///
/// The glyph keeps the surrounding font size: growing it by scaling the font would fatten every
/// stroke. A vertical size variant of the face is used when one is tall enough, and the tallest
/// variant of a face that offers no taller one is stretched vertically. A face without size
/// variants grows the base shape the same way.
fn fit_glyph(ctx: &Ctx, ch: char, font: Font, need: f64) -> Fitted {
    let size = ctx.size();
    let mut variant = 0_u16;
    let mut advance = ctx.metrics.advance(ch, font) * size;
    let mut h = ctx.metrics.height(ch, font) * size;
    let mut d = ctx.metrics.depth(ch, font) * size;
    if h + d < need {
        for level in 1..=ctx.metrics.variant_count(ch, font) {
            let Some(entry) = ctx.metrics.variant(ch, font, level) else {
                continue;
            };
            variant = level;
            advance = entry.advance * size;
            h = entry.height * size;
            d = entry.depth * size;
            if h + d >= need {
                break;
            }
        }
    }
    let extent = h + d;
    let yscale = if extent <= 0.0 || extent >= need {
        1.0
    } else {
        need / extent
    };
    Fitted {
        advance,
        h: h * yscale,
        d: d * yscale,
        size,
        yscale,
        variant,
    }
}

/// Baseline offset that puts the fitted glyph's top `top` points above the current baseline.
fn align_top(fitted: &Fitted, top: f64) -> f64 {
    fitted.h - top
}

/// Baseline offset that puts the fitted glyph's vertical centre `centre` points below the current
/// baseline, which is how delimiters follow the material they enclose.
fn align_centre(fitted: &Fitted, centre: f64) -> f64 {
    centre + (fitted.h - fitted.d) / 2.0
}

/// Smallest factor of `table` that makes `natural * factor` cover `target`, saturating at the last
/// entry, and 1.0 for degenerate input.
fn fit_scale(table: &[f64], natural: f64, target: f64) -> f64 {
    if natural <= 0.0 || target <= natural {
        return table.first().copied().unwrap_or(1.0);
    }
    for &factor in table {
        if natural * factor >= target {
            return factor;
        }
    }
    table.last().copied().unwrap_or(1.0)
}

/// Extents of a fitted glyph whose baseline sits `y` points below the current baseline.
fn fitted_extents(fitted: &Fitted, y: f64) -> (f64, f64) {
    (fitted.h - y, fitted.d + y)
}

/// Build the single-item box holding a fitted glyph whose baseline sits at `y`.
fn fitted_leaf(ch: char, font: Font, fitted: &Fitted, x: f64, y: f64, xscale: f64) -> Box {
    let glyph = Box::Glyph {
        ch,
        font,
        x,
        y,
        size: fitted.size,
        yscale: fitted.yscale,
        xscale,
        variant: fitted.variant,
    };
    leaf(glyph, fitted.advance * xscale, fitted.h, fitted.d).node
}

/// A delimiter drawn as one shape: its advance, the leaves to draw and its extents.
///
/// The leaves are positioned already, so a caller that lands the delimiter somewhere in the row
/// only has to translate them. `advance`, `height` and `depth` are in points.
struct Delimiter {
    advance: f64,
    items: Vec<Box>,
    height: f64,
    depth: f64,
    /// Where the overbar is to start, as an absolute x, for a sign whose diagonal ends in a
    /// flat top the bar is to continue.
    ///
    /// The Symbol face's radical reports the left end of that flat top, read from the glyph's
    /// outline, so the bar's left end is the flat top's left end and the corner is square. A
    /// single fallback glyph reports `None`: its diagonal may end anywhere inside its advance,
    /// so the overbar covers the whole sign.
    overbar_start: Option<f64>,
}

/// Where a delimiter's cell sits, what it has to cover, and which side of the fence it draws.
#[derive(Clone, Copy)]
struct DelimiterFit {
    /// How many points of material the delimiter must span.
    need: f64,
    /// How far below the delimiter's baseline the centre of that material sits.
    centre: f64,
    /// Baseline point of the cell's left edge.
    x: f64,
    /// Baseline the cell's left edge sits on.
    y: f64,
    /// Whether the delimiter is the opening side of the fence.
    opening: bool,
}

/// The delimiter `ch`, drawn tall enough to cover `fit.need` points.
///
/// A delimiter that outgrows its base glyph is assembled from the tall pieces of the face that
/// carries them: the Symbol face's extended glyphs for parentheses, brackets and braces, and the
/// Fences face's pieces for the bar, the floor and the ceiling corners. An angle
/// bracket has no pieces in either face, so it is drawn with two strokes meeting at mid-height,
/// which is how MathType draws it too; a fence with an unbalanced side arrives as
/// `Delim::Custom(ch)`, so the codepoint decides as well as the variant. Every other delimiter
/// without pieces falls back to a stretched base glyph, which is the path a preview without the
/// face takes.
///
/// A double bar is the exception among the glyph-only delimiters: MathType draws its decorations
/// as prepared expansion glyphs, so the bar keeps a floor taller than the plain character even
/// when the material it encloses is short.
///
/// An opening delimiter assembled from pieces starts its ink on the left bearing the base glyph
/// declares, and keeps it when a negative space pulls the cell left; a closing delimiter keeps
/// the placement its pieces declare. The cell keeps the assembly's advance either way.
fn delimiter(ctx: &Ctx, delim: Delim, ch: char, font: Font, fit: DelimiterFit) -> Delimiter {
    let size = ctx.size();
    let need = if is_double_bar_ch(ch) {
        fit.need.max(ctx.em(DOUBLE_BAR_MIN_EXTENT))
    } else {
        fit.need
    };
    if need > base_extent(ctx, ch, font) {
        let face = crate::fences::face_of(ch);
        if let Some(assembly) = crate::fences::assemble(ctx.metrics, face, ch, need / size) {
            let height = assembly.height * size;
            let shift = if fit.opening {
                ctx.metrics
                    .ink_left(ch, font)
                    .map_or(0.0, |bearing| (bearing - assembly.ink_left).max(0.0) * size)
            } else {
                0.0
            };
            return assembled(
                ctx,
                face,
                &assembly,
                fit.x + shift,
                fit.centre - height / 2.0,
                fit.y,
            );
        }
        if matches!(delim, Delim::Angle | Delim::Custom('\u{27E8}' | '\u{27E9}')) {
            if let Some(stroked) = angle_stroke(ctx, ch, font, need, fit.centre, fit.x, fit.y) {
                return stroked;
            }
        }
    }
    let fitted = fit_glyph(ctx, ch, font, need);
    let offset = align_centre(&fitted, fit.centre);
    let (height, depth) = fitted_extents(&fitted, offset);
    Delimiter {
        advance: fitted.advance,
        items: vec![fitted_leaf(ch, font, &fitted, fit.x, fit.y + offset, 1.0)],
        height,
        depth,
        overbar_start: None,
    }
}

/// Draw an assembly with its ink top `ink_top` points below the baseline it hangs from.
///
/// The pieces keep the size of the material around them and are stacked at the offsets their own
/// measurements gave, so the picture is the face's design rather than a scaled glyph. Each piece
/// is moved by the horizontal offset its face declares, which is how the standard Symbol face's
/// right-hand pieces land on the hook's stem instead of at the left of their cell.
fn assembled(
    ctx: &Ctx,
    face: PieceFace,
    assembly: &crate::fences::Assembly,
    x: f64,
    ink_top: f64,
    y: f64,
) -> Delimiter {
    let size = ctx.size();
    let height = assembly.height * size;
    let items = assembly
        .pieces
        .iter()
        .map(|piece| Box::FenceGlyph {
            face,
            ch: piece.ch,
            x: x + piece.inset * size,
            y: y + ink_top + piece.offset * size,
            size,
        })
        .collect();
    Delimiter {
        advance: assembly.advance * size,
        items,
        height: -ink_top,
        depth: ink_top + height,
        overbar_start: None,
    }
}

/// Whether `ch` draws a double bar, the one delimiter MathType expands as a whole glyph.
fn is_double_bar_ch(ch: char) -> bool {
    matches!(ch, '\u{2016}' | '\u{2225}')
}

/// The height in points of `ch` at its base shape, without variants or stretching.
fn base_extent(ctx: &Ctx, ch: char, font: Font) -> f64 {
    (ctx.metrics.height(ch, font) + ctx.metrics.depth(ch, font)) * ctx.size()
}

/// A tall angle bracket, drawn as two strokes meeting at the middle of its height.
///
/// MathType registers the angle brackets as stroked delimiters rather than segmented ones, and
/// makes them `1 / ANGLE_WIDTH_DIVISOR` as wide as the height they span. The two arms run from the
/// outer edge to the vertex, which sits on the side opposite the opening.
fn angle_stroke(
    ctx: &Ctx,
    ch: char,
    font: Font,
    need: f64,
    centre: f64,
    x: f64,
    y: f64,
) -> Option<Delimiter> {
    let open = ch == '\u{27E8}';
    if !open && ch != '\u{27E9}' {
        return None;
    }
    let size = ctx.size();
    let thickness = ctx.em(ANGLE_STROKE_THICKNESS);
    let width = thickness + (ctx.metrics.advance(ch, font) * size + need) / ANGLE_WIDTH_DIVISOR;
    let top = centre - need / 2.0;
    let (vertex, outer) = if open { (x, x + width) } else { (x + width, x) };
    Some(Delimiter {
        advance: width,
        items: vec![Box::Stroke {
            points: vec![
                [outer, y + top],
                [vertex, y + centre],
                [outer, y + top + need],
            ],
            thickness,
        }],
        height: -top,
        depth: top + need,
        overbar_start: None,
    })
}

/// The radical sign, tall enough to reach the overbar `top` points above the radical's baseline.
///
/// MathType draws every radical from the Symbol face, whatever the surrounding text font, so a
/// sign takes the Symbol face's whole radical glyph whenever that face is at hand, and the glyph
/// is stretched vertically to cover the radicand when it outgrows it. Its ink top meets the
/// overbar's top edge, and its long diagonal ends in a flat top whose left end the face's
/// outline names, so [`layout_sqrt`] starts the overbar there and the corner is square. Without
/// the Symbol face the upright face's base glyph takes a size variant or is stretched instead,
/// and the overbar covers its whole width.
fn radical_sign(
    ctx: &Ctx,
    font: Font,
    need: f64,
    top: f64,
    x: f64,
    y: f64,
    width: f64,
) -> Delimiter {
    let size = ctx.size();
    if let Some(piece) = ctx.metrics.fence_piece(PieceFace::Symbol, SYMBOL_RADICAL) {
        let extent = (piece.height + piece.depth) * size;
        if extent > 0.0 {
            let yscale = if extent < need { need / extent } else { 1.0 };
            let height = piece.height * size * yscale;
            let depth = piece.depth * size * yscale;
            return Delimiter {
                advance: piece.advance * size * width,
                items: vec![Box::Glyph {
                    ch: SYMBOL_RADICAL,
                    font: Font::Symbol,
                    x,
                    y: y + height - top,
                    size,
                    yscale,
                    xscale: width,
                    variant: 0,
                }],
                height: top,
                depth: height + depth - top,
                overbar_start: piece.top_left.map(|left| x + left * size * width),
            };
        }
    }
    let fitted = fit_glyph(ctx, '\u{221A}', font, need);
    let offset = align_top(&fitted, top);
    let (height, depth) = fitted_extents(&fitted, offset);
    Delimiter {
        advance: fitted.advance * width,
        items: vec![fitted_leaf('\u{221A}', font, &fitted, x, y + offset, width)],
        height,
        depth,
        overbar_start: None,
    }
}

// -------------------------------------------------------------------------------------------
// Fractions
// -------------------------------------------------------------------------------------------

fn layout_frac(frac: &Frac, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    match frac.kind {
        FracKind::Bar | FracKind::NoBar => layout_stacked_frac(frac, ctx, ox, oy),
        FracKind::Slash => layout_slash_frac(frac, ctx, ox, oy, true),
        FracKind::Linear => layout_slash_frac(frac, ctx, ox, oy, false),
    }
}

/// A stacked fraction, with or without a rule.
///
/// The numerator and the denominator are laid out one level deeper and centred on each other. The
/// rule is put on the math axis. A bar fraction puts the numerator's ink bottom `numerator-height`
/// above the bar and the denominator's ink bottom `denominator-depth` below it, both percentages
/// of the full typesize, and the bar overhangs the wider of the two by `fraction-bar-overhang`. A
/// barless fraction keeps one `fraction-gap` between the axis and each side.
fn layout_stacked_frac(frac: &Frac, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    // A full-size fraction keeps the surrounding size, the convention MathType's fractions and
    // TeX's display style share. A reduced-size fraction sets its slots one preset below, the way
    // MathType's piece fraction does.
    let level = ctx.level + u8::from(frac.small);
    let numerator_ctx = ctx.slot(0).at_level(level);
    let denominator_ctx = ctx.slot(1).at_level(level);
    let numerator = layout_node(&frac.num, &numerator_ctx, 0.0, 0.0);
    let denominator = layout_node(&frac.den, &denominator_ctx, 0.0, 0.0);

    let spacing = &ctx.style.spacing;
    let thickness = match frac.kind {
        FracKind::Bar => ctx.percent(if frac.small {
            spacing.sub_fraction_bar_thickness
        } else {
            spacing.fraction_bar_thickness
        }),
        _ => 0.0,
    };
    let axis = ctx.metrics.axis_height() * ctx.size();
    let rule_y = oy - axis;
    let content = numerator.w.max(denominator.w);
    let overhang = if thickness > 0.0 {
        ctx.percent(spacing.fraction_bar_overhang)
    } else {
        0.0
    };
    let width = content + 2.0 * overhang;
    let (numerator_baseline, denominator_baseline) = if thickness > 0.0 {
        (
            rule_y - thickness / 2.0 - ctx.percent(spacing.numerator_height) - numerator.d,
            rule_y + thickness / 2.0 + ctx.percent(spacing.denominator_depth) - denominator.d,
        )
    } else {
        let gap = ctx.percent(spacing.fraction_gap);
        (rule_y - gap - numerator.d, rule_y + gap + denominator.h)
    };

    let mut items = Vec::new();
    let mut numerator_node = numerator.node;
    let numerator_x = ox + overhang + (content - numerator.w) / 2.0;
    place(
        &mut numerator_node,
        &numerator_ctx,
        numerator_x,
        numerator_baseline,
    );
    items.push(numerator_node);
    if thickness > 0.0 {
        let rule = Box::Rule {
            x: ox,
            y: rule_y,
            width,
            height: thickness / 2.0,
            depth: thickness / 2.0,
            dashed: false,
        };
        items.push(leaf(rule, width, thickness / 2.0, thickness / 2.0).node);
    }
    let mut denominator_node = denominator.node;
    let denominator_x = ox + overhang + (content - denominator.w) / 2.0;
    place(
        &mut denominator_node,
        &denominator_ctx,
        denominator_x,
        denominator_baseline,
    );
    items.push(denominator_node);

    let height = oy - (numerator_baseline - numerator.h);
    let depth = denominator_baseline + denominator.d - oy;
    Laid::new(
        Box::VBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    )
}

/// A fraction written with a slash: `raised / lowered` when `stacked`, else `a/b` on one line.
fn layout_slash_frac(frac: &Frac, ctx: &Ctx, ox: f64, oy: f64, stacked: bool) -> Laid {
    let level = if stacked {
        ctx.level + 1 + u8::from(frac.small)
    } else {
        ctx.level + u8::from(frac.small)
    };
    let numerator_ctx = ctx.slot(0).at_level(level);
    let denominator_ctx = ctx.slot(1).at_level(level);
    let numerator = layout_node(&frac.num, &numerator_ctx, 0.0, 0.0);
    let denominator = layout_node(&frac.den, &denominator_ctx, 0.0, 0.0);
    let slash = layout_char(Char::new('/', Class::Ord, Font::Upright), ctx, 0.0, 0.0);
    let spacing = &ctx.style.spacing;
    let kern = ctx.percent(spacing.fraction_gap);
    let shift = if stacked {
        ctx.em(spacing.frac_slash_shift / 100.0)
    } else {
        0.0
    };

    let slash_x = ox + numerator.w + kern;
    let denominator_x = slash_x + slash.w + kern;
    let mut slash_node = slash.node;
    // The slash is a bare glyph with nothing under it: `place` would run the fraction's own
    // `shift_rows`, moving the numerator and denominator anchors a second time.
    translate(&mut slash_node, slash_x, oy);
    let mut numerator_node = numerator.node;
    place(&mut numerator_node, &numerator_ctx, ox, oy - shift);
    let mut denominator_node = denominator.node;
    place(
        &mut denominator_node,
        &denominator_ctx,
        denominator_x,
        oy + shift,
    );

    let width = numerator.w + kern + slash.w + kern + denominator.w;
    let height = (shift + numerator.h)
        .max(slash.h)
        .max(denominator.h - shift);
    let depth = (shift + denominator.d)
        .max(slash.d)
        .max(numerator.d - shift);
    let items = vec![numerator_node, slash_node, denominator_node];
    Laid::new(
        Box::HBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    )
}

// -------------------------------------------------------------------------------------------
// Radicals
// -------------------------------------------------------------------------------------------

/// A radical: a stretched sign, an overbar and an optional raised index.
fn layout_sqrt(sqrt: &Sqrt, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let radicand_slot = usize::from(sqrt.index.is_some());
    let radicand_ctx = ctx.slot(radicand_slot);
    let radicand = layout_node(&sqrt.radicand, &radicand_ctx, 0.0, 0.0);

    let font = ctx.font_override.unwrap_or(Font::Upright);
    let spacing = &ctx.style.spacing;
    let gap = ctx.percent(spacing.radical_gap_vertical);
    let thickness = ctx.percent(spacing.radical_stroke_thickness);
    let kern = ctx.percent(spacing.radical_gap_horizontal);
    let top = radicand.h + gap + thickness;

    let index_ctx = ctx.slot(0).at_level(ctx.level + 1);
    let index = sqrt
        .index
        .as_ref()
        .map(|node| layout_node(node, &index_ctx, 0.0, 0.0));
    let index_width = index.as_ref().map_or(0.0, |laid| laid.w);
    // How far the index reaches above the baseline, and where its own baseline goes.
    let index_span = index
        .as_ref()
        .map(|laid| top + ctx.em(spacing.radical_index_gap / 100.0) + laid.d + laid.h);

    let width_factor = (spacing.radical_width / 100.0).max(0.0);
    let sign_x = ox + index_width;
    let sign = radical_sign(ctx, font, top + radicand.d, top, sign_x, oy, width_factor);
    let radicand_x = sign_x + sign.advance + kern;
    let mut items = Vec::new();
    if let Some(index) = index {
        let baseline = oy - top - ctx.em(spacing.radical_index_gap / 100.0) - index.d;
        let mut node = index.node;
        place(&mut node, &index_ctx, ox, baseline);
        items.push(node);
    }
    items.extend(sign.items);
    // The Symbol radical's diagonal ends in a flat top; the bar begins at that flat top's left
    // end, so the corner is square and the bar carries straight on over the radicand. A single
    // fallback glyph needs the bar over its whole width as well: its diagonal may end anywhere
    // inside its advance.
    let bar_end = sign_x + sign.advance + kern + radicand.w;
    let (bar_x, bar_width) = match sign.overbar_start {
        Some(start) => (start, bar_end - start),
        None => (sign_x, bar_end - sign_x),
    };
    let overbar = Box::Rule {
        x: bar_x,
        y: oy - (top - thickness / 2.0),
        width: bar_width,
        height: thickness / 2.0,
        depth: thickness / 2.0,
        dashed: false,
    };
    items.push(leaf(overbar, bar_width, thickness / 2.0, thickness / 2.0).node);
    let mut radicand_node = radicand.node;
    place(&mut radicand_node, &radicand_ctx, radicand_x, oy);
    items.push(radicand_node);

    let width = radicand_x + radicand.w - ox;
    let height = index_span.map_or(sign.height, |span| sign.height.max(span));
    let depth = radicand.d.max(sign.depth);
    Laid::new(
        Box::HBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    )
}

// -------------------------------------------------------------------------------------------
// Scripts, limits and large operators
// -------------------------------------------------------------------------------------------

fn layout_scripts(scripts: &Scripts, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let base = layout_node(&scripts.base, &ctx.slot(0), 0.0, 0.0);
    let level = ctx.level + 1;
    let sub = scripts
        .sub
        .as_ref()
        .map(|node| layout_node(node, &ctx.slot(1).at_level(level), 0.0, 0.0));
    let sup = scripts
        .sup
        .as_ref()
        .map(|node| layout_node(node, &ctx.slot(2).at_level(level), 0.0, 0.0));
    let anchor = if base.script_top > ctx.em(TALL_BASE_HEIGHT) {
        Anchor::TallBase
    } else {
        Anchor::Scripts
    };
    attach_scripts(
        ScriptSet { base, sub, sup },
        anchor,
        scripts.precedes,
        ctx,
        ox,
        oy,
    )
}

fn layout_limits(limits: &Limits, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let base = layout_node(&limits.base, &ctx.slot(0), 0.0, 0.0);
    let level = ctx.level + 1;
    let under = limits
        .under
        .as_ref()
        .map(|node| layout_node(node, &ctx.slot(1).at_level(level).limit_line(), 0.0, 0.0));
    let over = limits
        .over
        .as_ref()
        .map(|node| layout_node(node, &ctx.slot(2).at_level(level).limit_line(), 0.0, 0.0));
    // Unlike a large operator, material that merely carries limits keeps its own size and stays on
    // the baseline.
    stack_limits(
        StackLimits {
            base,
            over,
            under,
            align: limits.align,
            base_shift: 0.0,
        },
        ctx,
        ox,
        oy,
    )
}

fn layout_big(big: &BigOp, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let base_ctx = ctx.slot(0).scaled(ctx.style.symbol_scale);
    let base = layout_node(&big.base, &base_ctx, 0.0, 0.0);
    let script_ctx = |slot: usize| {
        let ctx = ctx.slot(slot).at_level(ctx.level + 1);
        if big.limits { ctx.limit_line() } else { ctx }
    };
    let sub = big
        .sub
        .as_ref()
        .map(|node| layout_node(node, &script_ctx(1), 0.0, 0.0));
    let sup = big
        .sup
        .as_ref()
        .map(|node| layout_node(node, &script_ctx(2), 0.0, 0.0));
    if big.limits {
        // Stacked limits are centred on the operator, and the operator's own centre is put on the
        // math axis, so the axis passes through it.
        let axis = ctx.metrics.axis_height() * ctx.size();
        let shift = (base.h - base.d) / 2.0 - axis;
        stack_limits(
            StackLimits {
                base,
                over: sup,
                under: sub,
                align: Side::Center,
                base_shift: shift,
            },
            ctx,
            ox,
            oy,
        )
    } else {
        // The operator is a single glyph drawn larger, not a template, so its scripts stay beside
        // it. MathType's integral template sets an integral's limits against the ends of the
        // sign; any other operator keeps its scripts at the script positions.
        let anchor = match operator_glyph(&big.base) {
            Some(ch) if is_integral_sign(ch) => Anchor::Edges,
            _ => Anchor::Scripts,
        };
        attach_scripts(ScriptSet { base, sub, sup }, anchor, false, ctx, ox, oy)
    }
}

/// Lay out an arrow carrying text above, below or on both sides.
///
/// The arrow is stretched to the widest label, as MathType's labeled arrow templates do, and its
/// ink is centred on the math axis. The labels are set one level deeper, the way limits are.
fn layout_labeled_arrow(arrow: &LabeledArrow, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let level = ctx.level + 1;
    let over = arrow
        .over
        .as_ref()
        .map(|node| layout_node(node, &ctx.slot(0).at_level(level), 0.0, 0.0));
    let under_slot = usize::from(arrow.over.is_some());
    let under = arrow
        .under
        .as_ref()
        .map(|node| layout_node(node, &ctx.slot(under_slot).at_level(level), 0.0, 0.0));
    let spacing = &ctx.style.spacing;
    let gap = ctx.percent(spacing.embellishment_gap);
    let labels = over
        .as_ref()
        .map_or(0.0, |laid| laid.w)
        .max(under.as_ref().map_or(0.0, |laid| laid.w));
    let width = labels.max(ctx.em(ARROW_MIN_WIDTH));
    let shape = arrow_shape(arrow.arrow, ctx, width);
    let axis = ctx.metrics.axis_height() * ctx.size();
    // The tree's vertical axis points down: a glyph's ink runs from `-height` to `+depth` around
    // its baseline. Put the arrow's centre on the math axis.
    let shift = -axis + (shape.h - shape.d) / 2.0;
    let top = shift - shape.h;
    let bottom = shift + shape.d;

    let mut items = Vec::new();
    let mut height = -top;
    let mut depth = bottom;
    let mut shape_node = shape.node;
    translate(&mut shape_node, ox, oy + shift);
    items.push(shape_node);
    if let Some(over) = over {
        // The label's ink bottom sits one gap above the arrow's ink top.
        let baseline = top - gap - over.d;
        let mut node = over.node;
        place(
            &mut node,
            &ctx.slot(0),
            ox + (width - over.w) / 2.0,
            oy + baseline,
        );
        height = height.max(over.h - baseline);
        items.push(node);
    }
    if let Some(under) = under {
        // The label's ink top sits one gap below the arrow's ink bottom.
        let baseline = bottom + gap + under.h;
        let mut node = under.node;
        place(
            &mut node,
            &ctx.slot(under_slot),
            ox + (width - under.w) / 2.0,
            oy + baseline,
        );
        depth = depth.max(baseline + under.d);
        items.push(node);
    }
    Laid::new(
        Box::VBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    )
}

/// Draw the arrow of a labeled arrow template at `width`, with its baseline at zero.
///
/// The shapes that stand for two arrows are drawn as two glyphs of different sizes, which is how
/// MathType draws the large-over-small and small-over-large pairs. The faces have one character
/// for the other shapes.
fn arrow_shape(kind: ArrowKind, ctx: &Ctx, width: f64) -> Laid {
    let size = ctx.size();
    let font = ctx.font_override.unwrap_or(Font::Upright);
    let glyph = |ch: char, scale: f64, baseline: f64| {
        let natural = ctx.metrics.advance(ch, font) * size * scale;
        let xscale = if natural > 0.0 { width / natural } else { 1.0 };
        let h = ctx.metrics.height(ch, font) * size * scale;
        let d = ctx.metrics.depth(ch, font) * size * scale;
        let node = Box::Glyph {
            ch,
            font,
            x: 0.0,
            y: baseline,
            size: size * scale,
            yscale: 1.0,
            xscale,
            variant: 0,
        };
        (node, h, d, baseline)
    };
    // The tree's vertical axis points down, so the arrow at baseline zero is the upper one.
    let pair = |top: char, bottom: char, top_scale: f64, bottom_scale: f64| {
        let (top_node, top_h, top_d, _) = glyph(top, top_scale, 0.0);
        let bottom_h = ctx.metrics.height(bottom, font) * size * bottom_scale;
        let baseline = top_d + ctx.em(ARROW_PAIR_GAP) + bottom_h;
        let (bottom_node, _, bottom_d, _) = glyph(bottom, bottom_scale, baseline);
        let height = top_h;
        let depth = baseline + bottom_d;
        let items = vec![top_node, bottom_node];
        Laid::new(
            Box::VBox {
                items,
                width,
                height,
                depth,
            },
            width,
            height,
            depth,
        )
    };
    match kind {
        ArrowKind::LargeOverSmall => pair('\u{2192}', '\u{2190}', 1.0, ARROW_SMALL_SCALE),
        ArrowKind::SmallOverLarge => pair('\u{2192}', '\u{2190}', ARROW_SMALL_SCALE, 1.0),
        ArrowKind::LargeOverSmallHarpoons => pair('\u{21C0}', '\u{21BC}', 1.0, ARROW_SMALL_SCALE),
        ArrowKind::SmallOverLargeHarpoons => pair('\u{21C0}', '\u{21BC}', ARROW_SMALL_SCALE, 1.0),
        _ => {
            let ch = kind.glyph().unwrap_or('\u{2192}');
            let (node, h, d, _) = glyph(ch, 1.0, 0.0);
            Laid::new(node, width, h, d)
        }
    }
}

/// The operator glyph of a large operator's base: the character itself, or the one character of
/// the row the editor's templates wrap it in.
fn operator_glyph(base: &Node) -> Option<char> {
    match base {
        Node::Char(ch) => Some(ch.ch),
        Node::Row(row) => match row.as_slice() {
            [Node::Char(ch)] => Some(ch.ch),
            _ => None,
        },
        _ => None,
    }
}

/// Where a superscript and a subscript sit against their base.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Anchor {
    /// The superscript is raised by a fixed distance from the baseline and the subscript is
    /// lowered below the base depth.
    Scripts,
    /// As [`Anchor::Scripts`], but a superscript on a base that has grown into a template is
    /// raised further to clear the base's top.
    TallBase,
    /// The superscript's top is level with the base's top and the subscript's bottom with the
    /// base's bottom, the way MathType's integral template sets an integral's limits against the
    /// ends of the sign.
    Edges,
}

/// Attach a subscript and a superscript beside their base.
///
/// The superscript's ink bottom is `superscript-height` above the baseline and the subscript's
/// ink bottom `subscript-depth` below it, both percentages of the full typesize. A base deeper
/// than the subscript depth pushes the subscript down with it. With [`Anchor::TallBase`], a
/// superscript on a base that has grown into a template is raised further to clear the base's top
/// by `minimum-gap`. When both exist the superscript is raised further if it would otherwise
/// collide with the subscript, keeping `subsup-gap` between them. With [`Anchor::Edges`] both
/// limits are placed by the base's own edges instead. Scripts are laid out one level deeper and
/// start `script-kern` after the base; a superscript starts one more italic correction further,
/// so it clears ink that overhangs the base's advance.
struct ScriptSet {
    base: Laid,
    sub: Option<Laid>,
    sup: Option<Laid>,
}

fn attach_scripts(
    scripts: ScriptSet,
    anchor: Anchor,
    precedes: bool,
    ctx: &Ctx,
    ox: f64,
    oy: f64,
) -> Laid {
    let ScriptSet { base, sub, sup } = scripts;
    let spacing = &ctx.style.spacing;
    let kern = ctx.em(spacing.script_kern / 100.0);
    // The superscript's ink bottom sits `superscript-height` above the baseline and the
    // subscript's ink bottom `subscript-depth` below it, both percentages of the full typesize.
    // A base deeper than the subscript pushes the subscript down with it.
    let (mut raise, drop) = if anchor == Anchor::Edges {
        (
            sup.as_ref().map_or(0.0, |sup| base.h - sup.h),
            sub.as_ref().map_or(0.0, |sub| base.d - sub.d),
        )
    } else {
        (
            sup.as_ref()
                .map_or(0.0, |sup| ctx.percent(spacing.superscript_height) + sup.d),
            sub.as_ref().map_or(0.0, |sub| {
                base.d.max(ctx.percent(spacing.subscript_depth)) - sub.d
            }),
        )
    };
    if anchor == Anchor::TallBase {
        if let Some(sup) = &sup {
            raise = raise.max(base.script_top + sup.d + ctx.percent(spacing.minimum_gap));
        }
    }
    if let (Some(sub), Some(sup)) = (&sub, &sup) {
        if anchor != Anchor::Edges {
            let needed = sup.d + sub.h + ctx.percent(spacing.subsup_gap) - drop;
            if raise < needed {
                raise = needed;
            }
        }
    }

    let widest = sub
        .as_ref()
        .map_or(0.0, |laid| laid.w)
        .max(sup.as_ref().map_or(0.0, |laid| laid.w));
    // A superscript keeps clear of ink that overhangs the base's advance. A correction never
    // pulls it back over the base, so a face that states none, or a negative one, moves nothing.
    let sup_shift = if !precedes && sup.is_some() {
        base.italic_correction.max(0.0)
    } else {
        0.0
    };
    // A pre-script puts the scripts to the left of the base, so the base starts after them.
    let (script_x, base_x, width) = if precedes {
        (ox, ox + widest + kern, widest + kern + base.w)
    } else {
        (ox + base.w + kern, ox, base.w + kern + sup_shift + widest)
    };
    let mut height = base.h;
    let mut depth = base.d;
    let mut items = Vec::new();
    if precedes {
        if let Some(sub) = sub {
            let mut node = sub.node;
            place(&mut node, &ctx.slot(1), script_x, oy + drop);
            height = height.max(sub.h - drop);
            depth = depth.max(drop + sub.d);
            items.push(node);
        }
        if let Some(sup) = sup {
            let mut node = sup.node;
            place(&mut node, &ctx.slot(2), script_x, oy - raise);
            height = height.max(raise + sup.h);
            depth = depth.max(sup.d - raise);
            items.push(node);
        }
        let mut base_node = base.node;
        place(&mut base_node, &ctx.slot(0), base_x, oy);
        items.push(base_node);
    } else {
        let mut base_node = base.node;
        place(&mut base_node, &ctx.slot(0), base_x, oy);
        items.push(base_node);
        if let Some(sub) = sub {
            let mut node = sub.node;
            place(&mut node, &ctx.slot(1), script_x, oy + drop);
            height = height.max(sub.h - drop);
            depth = depth.max(drop + sub.d);
            items.push(node);
        }
        if let Some(sup) = sup {
            let mut node = sup.node;
            place(&mut node, &ctx.slot(2), script_x + sup_shift, oy - raise);
            height = height.max(raise + sup.h);
            depth = depth.max(sup.d - raise);
            items.push(node);
        }
    }
    Laid::new(
        Box::HBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    )
}

/// The material one stack lays out: a base with an optional over-script and under-script, the
/// alignment they share and how far the base's baseline shifts from the current one.
struct StackLimits {
    base: Laid,
    over: Option<Laid>,
    under: Option<Laid>,
    align: Side,
    base_shift: f64,
}

/// Stack limits above and below a base, aligned as `align` asks for.
///
/// The narrower of the base, the over-script and the under-script is aligned inside the widest of
/// them, so the base, the limits and their common centre line up. `base_shift` moves the base's
/// baseline away from the current one, which is how a large operator puts its own centre on the
/// math axis; the limits follow the base's edges, so all three keep that one centre.
fn stack_limits(limits: StackLimits, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let StackLimits {
        base,
        over,
        under,
        align,
        base_shift,
    } = limits;
    let spacing = &ctx.style.spacing;
    let width = base
        .w
        .max(over.as_ref().map_or(0.0, |laid| laid.w))
        .max(under.as_ref().map_or(0.0, |laid| laid.w));
    let aligned = |part: f64| match align {
        Side::Center | Side::AtRelation | Side::AtDecimal => (width - part) / 2.0,
        Side::Left => 0.0,
        Side::Right => width - part,
        _ => (width - part) / 2.0,
    };
    let base_top = base_shift - base.h;

    let mut items = Vec::new();
    let mut height = -base_top;
    let mut depth = base_shift + base.d;
    if let Some(over) = over {
        let mut node = over.node;
        let baseline = base_top - ctx.percent(spacing.limit_height) - over.d;
        place(&mut node, &ctx.slot(2), ox + aligned(over.w), oy + baseline);
        height = height.max(-baseline + over.h);
        items.push(node);
    }
    let mut base_node = base.node;
    place(
        &mut base_node,
        &ctx.slot(0),
        ox + aligned(base.w),
        oy + base_shift,
    );
    items.push(base_node);
    if let Some(under) = under {
        let mut node = under.node;
        let baseline = base_shift + ctx.percent(spacing.limit_depth) - under.d;
        place(
            &mut node,
            &ctx.slot(1),
            ox + aligned(under.w),
            oy + baseline,
        );
        depth = depth.max(baseline + under.d);
        items.push(node);
    }
    Laid::new(
        Box::VBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    )
}

// -------------------------------------------------------------------------------------------
// Fences
// -------------------------------------------------------------------------------------------

/// Delimiters stretched to the body and kerned back towards it.
///
/// The three alignments follow manual 8.4.11. With [`FenceAlign::Axis`] the contents stay on the
/// baseline so their math axis meets the line's, and the fence is centred on that axis and grows
/// symmetrically until it covers them. [`FenceAlign::Contents`] keeps the contents on the
/// baseline but centres the fence on them. [`FenceAlign::Centered`] centres the contents on the
/// line's math axis and keeps the fence centred on the contents.
fn layout_fence(fence: &Fence, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let body = layout_node(&fence.body, &ctx.slot(0), 0.0, 0.0);
    let font = ctx.font_override.unwrap_or(Font::Upright);
    let spacing = &ctx.style.spacing;
    let kern = ctx.em(spacing.fence_kern / 100.0);
    let overhang = ctx.percent(spacing.fence_overhang);
    let axis = ctx.metrics.axis_height() * ctx.size();
    let (body_y, centre, need) = match fence.align {
        FenceAlign::Axis => {
            let above = (body.h - axis).max(0.0);
            let below = (body.d + axis).max(0.0);
            (0.0, -axis, 2.0 * above.max(below) + 2.0 * overhang)
        }
        FenceAlign::Contents => (
            0.0,
            (body.d - body.h) / 2.0,
            body.h + body.d + 2.0 * overhang,
        ),
        FenceAlign::Centered => {
            let body_y = (body.h - body.d) / 2.0 - axis;
            (body_y, -axis, body.h + body.d + 2.0 * overhang)
        }
        // An alignment this version does not know keeps the axis-relative placement.
        _ => {
            let above = (body.h - axis).max(0.0);
            let below = (body.d + axis).max(0.0);
            (0.0, -axis, 2.0 * above.max(below) + 2.0 * overhang)
        }
    };
    let open = fence.open.open().map(|ch| {
        delimiter(
            ctx,
            fence.open,
            ch,
            font,
            DelimiterFit {
                need,
                centre,
                x: 0.0,
                y: oy,
                opening: true,
            },
        )
    });
    let close = fence.close.close().map(|ch| {
        delimiter(
            ctx,
            fence.close,
            ch,
            font,
            DelimiterFit {
                need,
                centre,
                x: 0.0,
                y: oy,
                opening: false,
            },
        )
    });
    // A delimiter contributes its advance less the kern that pulls the body towards it; a missing
    // one contributes nothing at all.
    let open_part = open.as_ref().map_or(0.0, |drawn| drawn.advance - kern);
    let close_part = close.as_ref().map_or(0.0, |drawn| drawn.advance - kern);
    let close_advance = close.as_ref().map_or(0.0, |drawn| drawn.advance);

    let body_x = ox + open_part;
    let close_x = body_x + body.w + close_part - close_advance;
    let width = open_part + body.w + close_part;

    let mut items = Vec::new();
    let mut height = body.h - body_y;
    let mut depth = body.d + body_y;
    if let Some(open) = open {
        for mut item in open.items {
            translate(&mut item, ox, 0.0);
            items.push(item);
        }
        height = height.max(open.height);
        depth = depth.max(open.depth);
    }
    let mut body_node = body.node;
    place(&mut body_node, &ctx.slot(0), body_x, oy + body_y);
    items.push(body_node);
    if let Some(close) = close {
        for mut item in close.items {
            translate(&mut item, close_x, 0.0);
            items.push(item);
        }
        height = height.max(close.height);
        depth = depth.max(close.depth);
    }
    Laid::new(
        Box::HBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    )
}

// -------------------------------------------------------------------------------------------
// Matrices
// -------------------------------------------------------------------------------------------

/// A table: per-column widths, per-row baselines, alignment from the matrix.
///
/// Columns are separated by at least the `matrix-col-spacing` value of [`Spacing`]. Where the
/// table sits on its line comes from [`Matrix::stack_align`]: the first, middle or last baseline
/// on the line's baseline, the whole table centred, or its centre on the math axis. The
/// delimiters are fitted around the placed table. Rows follow MathType's matrix row spacing:
/// baselines keep at least the `matrix-row-spacing` value apart, and a row tall enough to close
/// that gap pushes its neighbours
/// until the ink of the two keeps [`LINE_STACK_GAP`] between them. A line stack
/// ([`MatrixKind::Aligned`], [`MatrixKind::Pile`]) uses the line spacing instead. Either default
/// comes from [`Spacing`], and a row's own [`Matrix::line_spacings`] entry replaces it for the
/// step from that row to the next.
///
/// A line stack ([`MatrixKind::Aligned`], [`MatrixKind::Pile`]) splits a row into alignment
/// columns at each [`Node::Align`] it carries, or at its first relation or decimal point when
/// [`Matrix::align`] asks for that, and spaces its lines by the same rule. A table aligned that
/// way splits every cell in two, and each column lines up the halves across its rows.
fn layout_matrix(matrix: &Matrix, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let size = ctx.size();
    let rows = matrix.row_count();
    if rows == 0 {
        return zero_box();
    }
    // A line stack holds one cell per line. A stack that gained a second column is laid out as
    // the table it has become, which is also the form its stream reads back as.
    let line_stack =
        matches!(matrix.kind, MatrixKind::Aligned | MatrixKind::Pile) && matrix.col_count() <= 1;
    let mut row_h = vec![0.0_f64; rows];
    let mut row_d = vec![0.0_f64; rows];
    let mut cells: Vec<Vec<Cell>> = Vec::new();
    // Each cell's own extents, which decide where top- and bottom-aligned rows put it.
    let mut cell_h: Vec<Vec<f64>> = Vec::new();
    let mut cell_d: Vec<Vec<f64>> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    let mut left_w = vec![0.0_f64; matrix.col_count()];
    let mut right_w = vec![0.0_f64; matrix.col_count()];
    let (cols, col_w) = if line_stack {
        let mut first_cell = 0;
        for (r, row) in matrix.rows.iter().enumerate() {
            let line = measure_line(row, first_cell, ctx, matrix.align);
            first_cell += row.len();
            row_h[r] = line.h;
            row_d[r] = line.d;
            lines.push(line);
        }
        let cols = lines
            .iter()
            .map(|line| line.segments.len())
            .max()
            .unwrap_or(0);
        let mut col_w = vec![0.0_f64; cols];
        for line in &lines {
            for (c, segment) in line.segments.iter().enumerate() {
                col_w[c] = col_w[c].max(segment.laid.w);
            }
        }
        (cols, col_w)
    } else {
        let cols = matrix.col_count();
        let mut col_w = vec![0.0_f64; cols];
        let split = matches!(matrix.align, Side::AtRelation | Side::AtDecimal);
        if cols > 0 {
            cells = Vec::with_capacity(rows);
            cell_h = vec![vec![0.0_f64; cols]; rows];
            cell_d = vec![vec![0.0_f64; cols]; rows];
            let mut flat = 0_usize;
            for (r, cells_row) in matrix.rows.iter().enumerate() {
                let mut laid_row = Vec::with_capacity(cols);
                for c in 0..cols {
                    // Cells are addressed row-major across the whole table, the way `Node::slot`
                    // numbers them.
                    let Some(cell) = cells_row.get(c) else {
                        laid_row.push(Cell::Whole(zero_box()));
                        continue;
                    };
                    let at = ctx.slot(flat + c);
                    let cut = if split {
                        match cell {
                            Node::Row(items) => line_cuts(items, matrix.align),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    let entry = match (cell, cut) {
                        (Node::Row(items), Some((cuts, _))) => {
                            let cut = cuts[0];
                            // An empty half is an empty column, not an empty argument slot, so it
                            // draws no placeholder.
                            let (left, left_anchors) = if cut == 0 {
                                (zero_box(), Vec::new())
                            } else {
                                recorded(&at, |at| layout_row_from(&items[..cut], 0, at, 0.0, 0.0))
                            };
                            let (right, right_anchors) = if cut == items.len() {
                                (zero_box(), Vec::new())
                            } else {
                                recorded(&at, |at| {
                                    layout_row_from(&items[cut..], cut, at, 0.0, 0.0)
                                })
                            };
                            left_w[c] = left_w[c].max(left.w);
                            right_w[c] = right_w[c].max(right.w);
                            row_h[r] = row_h[r].max(left.h).max(right.h);
                            row_d[r] = row_d[r].max(left.d).max(right.d);
                            Cell::Split {
                                left,
                                right,
                                left_anchors,
                                right_anchors,
                                cut,
                                row_len: items.len(),
                            }
                        }
                        (cell, _) => {
                            let laid = layout_node(cell, &at, 0.0, 0.0);
                            col_w[c] = col_w[c].max(laid.w);
                            row_h[r] = row_h[r].max(laid.h);
                            row_d[r] = row_d[r].max(laid.d);
                            Cell::Whole(laid)
                        }
                    };
                    let (h, d) = match &entry {
                        Cell::Whole(laid) => (laid.h, laid.d),
                        Cell::Split { left, right, .. } => {
                            (left.h.max(right.h), left.d.max(right.d))
                        }
                    };
                    cell_h[r][c] = h;
                    cell_d[r][c] = d;
                    laid_row.push(entry);
                }
                flat += cells_row.len();
                cells.push(laid_row);
            }
            // A baseline-aligned row keeps the tallest height and the deepest depth, which the
            // cell layout already accumulated. Top and bottom alignment move every cell to one
            // edge, so the row's extents come from the union of the moved cells instead.
            for r in 0..rows {
                match matrix.cell_align {
                    VerticalAlign::Top => {
                        let height = row_h[r];
                        row_d[r] = cell_h[r]
                            .iter()
                            .zip(&cell_d[r])
                            .map(|(h, d)| h + d)
                            .fold(0.0_f64, f64::max)
                            - height;
                    }
                    VerticalAlign::Bottom => {
                        let depth = row_d[r];
                        row_h[r] = cell_h[r]
                            .iter()
                            .zip(&cell_d[r])
                            .map(|(h, d)| h + d)
                            .fold(0.0_f64, f64::max)
                            - depth;
                    }
                    _ => {}
                }
            }
            if split {
                for c in 0..cols {
                    col_w[c] = col_w[c].max(left_w[c] + right_w[c]);
                }
            }
        }
        (cols, col_w)
    };
    if cols == 0 {
        return zero_box();
    }

    let spacing = &ctx.style.spacing;
    // The decimal point belongs between the integer and the fraction of one number, so the two
    // halves of a decimal-aligned line keep no column separation between them.
    let separation = if line_stack && matches!(matrix.align, Side::AtDecimal) {
        0.0
    } else {
        ctx.percent(spacing.matrix_col_spacing)
    };
    let mut col_x = vec![0.0_f64; cols];
    let mut x = 0.0;
    for c in 0..cols {
        col_x[c] = x;
        x += col_w[c] + separation;
    }
    let table_width = x - separation;

    let aligned_lines = lines
        .iter()
        .any(|line| line.segments.iter().any(|segment| segment.split));
    let mut row_y = vec![0.0_f64; rows];
    let default_step = if ctx.limit_line {
        ctx.percent(spacing.limit_line_spacing)
    } else if line_stack {
        ctx.percent(spacing.line_spacing)
    } else {
        ctx.percent(spacing.matrix_row_spacing)
    };
    let gap = ctx.em(LINE_STACK_GAP);
    for r in 1..rows {
        // A row's own line spacing replaces the style's default for the step below it. A row
        // taller than that step pushes the next baseline down, so the ink of the two rows keeps
        // `gap` between them.
        let step = matrix
            .line_spacings
            .get(r - 1)
            .copied()
            .flatten()
            .unwrap_or(default_step);
        let advance = (row_d[r - 1] + row_h[r] + gap).max(step);
        row_y[r] = row_y[r - 1] + advance;
    }
    // With this advance a tall row pushes the next baseline down instead of reaching past the
    // table: the first row's baseline keeps the largest height and the last row's the largest
    // depth, so the table's extents need only those two rows.
    let (stack_h, stack_d) = (row_h[0], row_y[rows - 1] + row_d[rows - 1]);
    let axis = ctx.metrics.axis_height() * size;
    // Where the table lands on its line. The middle baseline of an even number of rows is the
    // midpoint between the two middle ones, since MathType has no single middle line to take.
    let middle = rows / 2;
    let middle_baseline = if rows % 2 == 1 {
        row_y[middle]
    } else {
        (row_y[middle - 1] + row_y[middle]) / 2.0
    };
    let ink_centre = (stack_d - stack_h) / 2.0;
    let shift = match matrix.stack_align {
        VerticalAlign::Top => 0.0,
        VerticalAlign::Center => -middle_baseline,
        VerticalAlign::Bottom => -row_y[rows - 1],
        VerticalAlign::Centered => -ink_centre,
        VerticalAlign::Axis => -axis - ink_centre,
        // An alignment this version does not know centres the table on its middle baseline.
        _ => -middle_baseline,
    };
    let table_h = stack_h - shift;
    let table_d = stack_d + shift;

    let font = ctx.font_override.unwrap_or(Font::Upright);
    let kern = ctx.em(spacing.fence_kern / 100.0);
    let (open_delim, close_delim) = matrix.delims.unwrap_or_else(|| default_delims(matrix.kind));
    let need = table_h + table_d + 2.0 * ctx.percent(spacing.fence_overhang);
    let centre = (table_d - table_h) / 2.0;
    // A table's delimiters take the same path as a fence's: assembled from the tall pieces of
    // their face, drawn with strokes for an angle bracket, stretched only when neither is possible.
    let open = open_delim.open().map(|ch| {
        delimiter(
            ctx,
            open_delim,
            ch,
            font,
            DelimiterFit {
                need,
                centre,
                x: ox,
                y: oy,
                opening: true,
            },
        )
    });
    let open_part = open.as_ref().map_or(0.0, |drawn| drawn.advance - kern);
    let body_x = ox + open_part;
    let close = close_delim.close().map(|ch| {
        delimiter(
            ctx,
            close_delim,
            ch,
            font,
            DelimiterFit {
                need,
                centre,
                x: body_x + table_width - kern,
                y: oy,
                opening: false,
            },
        )
    });
    let close_part = close.as_ref().map_or(0.0, |drawn| drawn.advance - kern);
    let width = open_part + table_width + close_part;

    let top = oy + shift;
    let mut row_boxes = Vec::with_capacity(rows);
    if line_stack {
        let columns = Columns {
            x: &col_x,
            width: &col_w,
            body_x,
        };
        for (r, line) in lines.iter_mut().enumerate() {
            let items = place_line(line, matrix, ctx, &columns, top + row_y[r], aligned_lines);
            row_boxes.push(Box::HBox {
                items,
                width: table_width,
                height: row_h[r],
                depth: row_d[r],
            });
        }
    } else {
        let mut flat = 0_usize;
        for r in 0..rows {
            let filled = matrix.rows[r].len();
            for c in 0..cols {
                let x = body_x + col_x[c];
                let offset = match matrix.cell_align {
                    VerticalAlign::Top => cell_h[r][c] - row_h[r],
                    VerticalAlign::Bottom => row_d[r] - cell_d[r][c],
                    _ => 0.0,
                };
                let y = top + row_y[r] + offset;
                match &mut cells[r][c] {
                    Cell::Whole(laid) => {
                        let offset = match column_side(matrix, c) {
                            Side::Center | Side::AtRelation | Side::AtDecimal => {
                                (col_w[c] - laid.w) / 2.0
                            }
                            Side::Left => 0.0,
                            Side::Right => col_w[c] - laid.w,
                            _ => (col_w[c] - laid.w) / 2.0,
                        };
                        if c < filled {
                            place(&mut laid.node, &ctx.slot(flat + c), x + offset, y);
                        } else {
                            translate(&mut laid.node, x + offset, y);
                        }
                    }
                    Cell::Split {
                        left,
                        right,
                        left_anchors,
                        right_anchors,
                        cut,
                        row_len,
                    } => {
                        // The left half ends where the right half starts, which is the column's
                        // alignment point.
                        let left_x = x + left_w[c] - left.w;
                        let right_x = x + left_w[c];
                        translate(&mut left.node, left_x, y);
                        translate(&mut right.node, right_x, y);
                        // The caret addresses one row per cell, so the two halves report their
                        // insertion points as the row they were cut from.
                        let merged = {
                            let mut parts: Vec<(usize, usize, f64, &RowAnchor)> = Vec::new();
                            if let Some(anchor) = left_anchors.first() {
                                parts.push((0, *cut, left_x, anchor));
                            }
                            if let Some(anchor) = right_anchors.first() {
                                parts.push((*cut, *row_len - *cut, right_x, anchor));
                            }
                            parts.first().map(|(_, _, _, anchor)| {
                                merged_line_anchor(&parts, *row_len, anchor.path.clone(), (x, y))
                            })
                        };
                        if let Some(tracking) = ctx.tracking.as_ref() {
                            let mut rows = tracking.recorder.rows.borrow_mut();
                            if let Some(merged) = merged {
                                rows.push(merged);
                            }
                            for anchor in left_anchors.iter_mut().skip(1) {
                                anchor.origin.0 += left_x;
                                anchor.origin.1 += y;
                            }
                            for anchor in right_anchors.iter_mut().skip(1) {
                                anchor.origin.0 += right_x;
                                anchor.origin.1 += y;
                            }
                            rows.extend(left_anchors.iter().skip(1).cloned());
                            rows.extend(right_anchors.iter().skip(1).cloned());
                        }
                    }
                }
            }
            flat += filled;
        }

        for r in 0..rows {
            let row = std::mem::take(&mut cells[r]);
            let items = row
                .into_iter()
                .flat_map(|cell| match cell {
                    Cell::Whole(laid) => vec![laid.node],
                    Cell::Split { left, right, .. } => vec![left.node, right.node],
                })
                .collect();
            row_boxes.push(Box::HBox {
                items,
                width: table_width,
                height: row_h[r],
                depth: row_d[r],
            });
        }
    }

    let mut items: Vec<Box> = Vec::new();
    let mut height = table_h;
    let mut depth = table_d;
    if let Some(open) = &open {
        items.extend(open.items.iter().cloned());
        height = height.max(open.height);
        depth = depth.max(open.depth);
    }
    items.push(Box::VBox {
        items: row_boxes,
        width: table_width,
        height: table_h,
        depth: table_d,
    });
    let thickness = ctx.percent(spacing.matrix_line_thickness);
    let dash = ctx.em(MATRIX_LINE_DASH);
    let gap = ctx.em(MATRIX_LINE_GAP);
    let top_edge = oy - table_h;
    let bottom_edge = oy + table_d;
    // A table whose rows carry no ink has no area to put a line on; drawing one would put the
    // bottom edge above the top edge.
    if bottom_edge > top_edge {
        for boundary in 0..=rows {
            let style = matrix.row_lines.get(boundary).copied().unwrap_or_default();
            let y = if boundary == 0 {
                top_edge
            } else if boundary == rows {
                bottom_edge - thickness
            } else {
                let middle = (row_y[boundary - 1] + row_d[boundary - 1] + row_y[boundary]
                    - row_h[boundary])
                    / 2.0;
                oy + shift + middle - thickness / 2.0
            };
            PartitionLine {
                start: body_x,
                position: y,
                span: table_width,
                thickness,
                horizontal: true,
                dash,
                gap,
            }
            .draw(&mut items, style);
        }
        // A line stack is one table column. Its alignment points split the line into visual
        // segments, which are not the table's columns, so its column boundaries are the edges
        // of the table rather than the segment gaps.
        let columns = if line_stack { matrix.col_count() } else { cols };
        for boundary in 0..=columns {
            let style = matrix.col_lines.get(boundary).copied().unwrap_or_default();
            let x = if boundary == 0 {
                body_x
            } else if boundary == columns {
                body_x + table_width - thickness
            } else {
                let middle = (col_x[boundary - 1] + col_w[boundary - 1] + col_x[boundary]) / 2.0;
                body_x + middle - thickness / 2.0
            };
            PartitionLine {
                start: x,
                position: top_edge,
                span: bottom_edge - top_edge,
                thickness,
                horizontal: false,
                dash,
                gap,
            }
            .draw(&mut items, style);
        }
    }
    if let Some(close) = &close {
        items.extend(close.items.iter().cloned());
        height = height.max(close.height);
        depth = depth.max(close.depth);
    }
    Laid::new(
        Box::HBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    )
}

/// Geometry of one partition line: a horizontal or vertical stroke inside the table.
///
/// `start` is the line's start along its length and `span` that length. The line lies inside
/// the table: `position` is the top of a horizontal stroke and the left of a vertical one, so
/// an outer edge does not stick out past the table's extent.
struct PartitionLine {
    start: f64,
    position: f64,
    span: f64,
    thickness: f64,
    horizontal: bool,
    dash: f64,
    gap: f64,
}

impl PartitionLine {
    /// Draw the line in `style` as a solid rule or a run of dashes or dots.
    fn draw(&self, items: &mut Vec<Box>, style: LineStyle) {
        let mut emit = |offset: f64, length: f64| {
            let rule = if self.horizontal {
                Box::Rule {
                    x: self.start + offset,
                    y: self.position + self.thickness / 2.0,
                    width: length,
                    height: self.thickness / 2.0,
                    depth: self.thickness / 2.0,
                    dashed: false,
                }
            } else {
                Box::Rule {
                    x: self.start,
                    y: self.position + offset + length / 2.0,
                    width: self.thickness,
                    height: length / 2.0,
                    depth: length / 2.0,
                    dashed: false,
                }
            };
            items.push(rule);
        };
        match style {
            LineStyle::None => {}
            LineStyle::Solid => emit(0.0, self.span),
            LineStyle::Dashed => {
                if self.dash <= 0.0 || self.gap < 0.0 {
                    emit(0.0, self.span);
                    return;
                }
                let mut offset = 0.0;
                while offset < self.span {
                    emit(offset, self.dash.min(self.span - offset));
                    offset += self.dash + self.gap;
                }
            }
            LineStyle::Dotted => {
                if self.thickness <= 0.0 || self.gap < 0.0 {
                    emit(0.0, self.span);
                    return;
                }
                let mut offset = 0.0;
                while offset < self.span {
                    emit(offset, self.thickness.min(self.span - offset));
                    offset += self.thickness + self.gap;
                }
            }
            // A line style this version does not know draws nothing. The assertion records the
            // skip in debug builds, where a caller can still tell which style went missing.
            _ => debug_assert!(false, "a line style this version does not know is skipped"),
        }
    }
}

/// One cell of a table, split in two when the table aligns at its relations or decimal points.
enum Cell {
    Whole(Laid),
    /// The material up to the alignment point and the material from it on, kept apart so the two
    /// halves line up across the rows of the column.
    Split {
        left: Laid,
        right: Laid,
        left_anchors: Vec<RowAnchor>,
        right_anchors: Vec<RowAnchor>,
        /// Index of the first item of the right half.
        cut: usize,
        /// Number of items in the cell, which decides its insertion points.
        row_len: usize,
    },
}

/// Where the columns of a table sit, in points from the table's left edge.
struct Columns<'a> {
    /// Left edge of each column.
    x: &'a [f64],
    /// Width of each column.
    width: &'a [f64],
    /// Left edge of the table's body, inside its delimiters.
    body_x: f64,
}

/// One line of a line stack, measured at the origin with its alignment columns split apart.
struct Line {
    /// One entry per visual column, in order.
    segments: Vec<LineSegment>,
    /// Extent above and below the line's baseline.
    h: f64,
    d: f64,
    /// The item count of each cell that holds a row, for the caret row of the split line.
    row_lens: Vec<usize>,
}

/// One visual column of a line: a slice of a row cut at an alignment point, or any other cell.
struct LineSegment {
    /// The cell the material belongs to.
    cell: usize,
    /// Index of the segment's first item within its cell's row.
    start: usize,
    /// Number of items the segment covers.
    len: usize,
    /// Whether the segment is one part of a row cut at alignment points.
    split: bool,
    laid: Laid,
    anchors: Vec<RowAnchor>,
}

impl Line {
    /// Append one segment, laying it when it holds material.
    ///
    /// An empty piece between two alignment points takes no room and draws no placeholder: it
    /// is an empty column, not an empty argument slot.
    fn push_segment(&mut self, cell: usize, start: usize, items: &[Node], ctx: &Ctx, split: bool) {
        let segment = if items.is_empty() {
            LineSegment {
                cell,
                start,
                len: 0,
                split,
                laid: zero_box(),
                anchors: Vec::new(),
            }
        } else {
            let (laid, anchors) = recorded(ctx, |ctx| layout_row_from(items, start, ctx, 0.0, 0.0));
            self.h = self.h.max(laid.h);
            self.d = self.d.max(laid.d);
            LineSegment {
                cell,
                start,
                len: items.len(),
                split,
                laid,
                anchors,
            }
        };
        self.segments.push(segment);
    }
}

/// Measure one line at the origin, cutting each row cell at its alignment points, or at its first
/// relation or decimal point when the table aligns that way.
fn measure_line(row: &[Node], first_cell: usize, ctx: &Ctx, align: Side) -> Line {
    let mut line = Line {
        segments: Vec::new(),
        h: 0.0,
        d: 0.0,
        row_lens: Vec::new(),
    };
    for (cell, node) in row.iter().enumerate() {
        let at = ctx.slot(first_cell + cell);
        let cuts = match node {
            Node::Row(items) => line_cuts(items, align),
            _ => None,
        };
        match (node, cuts) {
            (Node::Row(items), Some((cuts, drops_marker))) => {
                line.row_lens.push(items.len());
                let mut start = 0;
                for cut in cuts {
                    line.push_segment(cell, start, &items[start..cut], &at, true);
                    start = if drops_marker { cut + 1 } else { cut };
                }
                line.push_segment(cell, start, &items[start..], &at, true);
            }
            (other, _) => {
                line.row_lens.push(0);
                let (laid, anchors) = recorded(&at, |at| layout_node(other, at, 0.0, 0.0));
                line.h = line.h.max(laid.h);
                line.d = line.d.max(laid.d);
                line.segments.push(LineSegment {
                    cell,
                    start: 0,
                    len: 0,
                    split: false,
                    laid,
                    anchors,
                });
            }
        }
    }
    line
}

/// Where a row is cut into visual columns for `align`, when it is cut at all.
///
/// The cut indices and whether the node at a cut is dropped: an alignment point is a marker, while
/// a relation or a decimal point is material that starts the column after it.
fn line_cuts(items: &[Node], align: Side) -> Option<(Vec<usize>, bool)> {
    match align {
        Side::AtRelation => relation_index(items).map(|index| (vec![index], false)),
        Side::AtDecimal => decimal_index(items).map(|index| (vec![index], false)),
        _ => {
            let points: Vec<usize> = items
                .iter()
                .enumerate()
                .filter(|(_, item)| matches!(item, Node::Align))
                .map(|(index, _)| index)
                .collect();
            (!points.is_empty()).then_some((points, true))
        }
    }
}

/// Index of the first relational operator in a row.
fn relation_index(items: &[Node]) -> Option<usize> {
    items
        .iter()
        .position(|item| node_class(item) == Some(Class::Rel))
}

/// Index of the first decimal point in a row.
fn decimal_index(items: &[Node]) -> Option<usize> {
    items
        .iter()
        .position(|item| matches!(item, Node::Char(character) if character.ch == '.'))
}

/// Lay a subtree with a recorder of its own, so its anchors can be moved with the piece.
fn recorded(ctx: &Ctx, lay: impl FnOnce(&Ctx) -> Laid) -> (Laid, Vec<RowAnchor>) {
    let Some(tracking) = ctx.tracking.as_ref() else {
        return (lay(ctx), Vec::new());
    };
    let recorder = Recorder::default();
    let tracked = Ctx {
        metrics: ctx.metrics,
        style: ctx.style,
        level: ctx.level,
        own_size: ctx.own_size,
        limit_line: ctx.limit_line,
        font_override: ctx.font_override,
        scale: ctx.scale,
        tracking: Some(Tracking {
            recorder: &recorder,
            path: tracking.path.clone(),
        }),
    };
    let laid = lay(&tracked);
    (laid, recorder.rows.into_inner())
}

/// Place one measured line into its columns and return its boxes.
///
/// The visual columns alternate right and left around their alignment points, the way TeX's
/// aligned material does, and a line that carries no alignment point keeps the alignment of the
/// table kind.
fn place_line(
    line: &mut Line,
    matrix: &Matrix,
    ctx: &Ctx,
    columns: &Columns,
    y: f64,
    aligned: bool,
) -> Vec<Box> {
    let mut xs = Vec::with_capacity(line.segments.len());
    for (c, segment) in line.segments.iter().enumerate() {
        let side = if aligned {
            line_side(matrix, c)
        } else {
            column_side(matrix, c)
        };
        let offset = match side {
            Side::Center | Side::AtRelation | Side::AtDecimal => {
                (columns.width[c] - segment.laid.w) / 2.0
            }
            Side::Left => 0.0,
            Side::Right => columns.width[c] - segment.laid.w,
            _ => (columns.width[c] - segment.laid.w) / 2.0,
        };
        xs.push(columns.body_x + columns.x[c] + offset);
    }
    let row_x = xs.first().copied().unwrap_or(columns.body_x);
    for (index, segment) in line.segments.iter_mut().enumerate() {
        for anchor in &mut segment.anchors {
            anchor.origin.0 += xs[index];
            anchor.origin.1 += y;
        }
    }
    if let Some(tracking) = ctx.tracking.as_ref() {
        let mut rows = tracking.recorder.rows.borrow_mut();
        let mut index = 0;
        while index < line.segments.len() {
            let cell = line.segments[index].cell;
            let mut end = index + 1;
            while end < line.segments.len() && line.segments[end].cell == cell {
                end += 1;
            }
            let parts = &line.segments[index..end];
            if parts.iter().any(|part| part.split) {
                let path = parts
                    .iter()
                    .find_map(|part| part.anchors.first().map(|anchor| anchor.path.clone()));
                if let Some(path) = path {
                    let row_len = line.row_lens.get(cell).copied().unwrap_or(0);
                    let pieces: Vec<(usize, usize, f64, &RowAnchor)> = parts
                        .iter()
                        .zip(&xs[index..end])
                        .filter_map(|(part, x)| {
                            part.anchors
                                .first()
                                .map(|anchor| (part.start, part.len, *x, anchor))
                        })
                        .collect();
                    rows.push(merged_line_anchor(&pieces, row_len, path, (row_x, y)));
                }
                for part in parts {
                    rows.extend(part.anchors.iter().skip(1).cloned());
                }
            } else {
                for part in parts {
                    rows.extend(part.anchors.iter().cloned());
                }
            }
            index = end;
        }
    }
    let mut items = Vec::with_capacity(line.segments.len());
    for (index, segment) in line.segments.iter_mut().enumerate() {
        let laid = std::mem::replace(&mut segment.laid, zero_box());
        let mut node = laid.node;
        translate(&mut node, xs[index], y);
        items.push(node);
    }
    items
}

/// The single caret row of a line that was cut into alignment columns.
///
/// The insertion offsets follow the line's items in order, so the column gaps show up as jumps
/// in the offsets rather than as extra rows.
fn merged_line_anchor(
    parts: &[(usize, usize, f64, &RowAnchor)],
    row_len: usize,
    path: Path,
    origin: (f64, f64),
) -> RowAnchor {
    let mut offsets = vec![f64::NAN; row_len + 1];
    let mut advances = vec![0.0; row_len];
    let mut height = 0.0_f64;
    let mut depth = 0.0_f64;
    for (start, len, x, anchor) in parts {
        for (index, carried) in anchor.offsets.iter().enumerate().take(*len) {
            if let Some(offset) = offsets.get_mut(start + index) {
                *offset = x + carried - origin.0;
            }
        }
        if let Some(offset) = offsets.get_mut(*start + *len) {
            *offset = x + anchor.offsets[*len] - origin.0;
        }
        // A column's items keep their own advances: the gap between two columns belongs to
        // neither of them.
        for (index, advance) in anchor.advances.iter().enumerate().take(*len) {
            if let Some(slot) = advances.get_mut(start + index) {
                *slot = *advance;
            }
        }
        height = height.max(anchor.height);
        depth = depth.max(anchor.depth);
    }
    let mut last = 0.0;
    for offset in &mut offsets {
        if offset.is_nan() {
            *offset = last;
        } else {
            last = *offset;
        }
    }
    RowAnchor {
        path,
        origin,
        offsets,
        advances,
        width: last,
        height,
        depth,
    }
}

/// Alignment of visual column `col` in a line stack: alignment points alternate right and left.
fn line_side(matrix: &Matrix, col: usize) -> Side {
    if let Some(side) = matrix.columns.get(col) {
        return *side;
    }
    if col % 2 == 0 {
        Side::Right
    } else {
        Side::Left
    }
}

/// Alignment of column `col`: an explicit per-column rule wins, else the kind decides.
fn column_side(matrix: &Matrix, col: usize) -> Side {
    if let Some(side) = matrix.columns.get(col) {
        return *side;
    }
    match matrix.kind {
        MatrixKind::Cases | MatrixKind::Aligned => Side::Left,
        MatrixKind::LongDivision => Side::Right,
        _ => matrix.align,
    }
}

/// Delimiters a table kind draws when it does not carry an explicit pair.
fn default_delims(kind: MatrixKind) -> (Delim, Delim) {
    match kind {
        MatrixKind::Cases => (Delim::Brace, Delim::None),
        MatrixKind::Matrix
        | MatrixKind::Aligned
        | MatrixKind::Array
        | MatrixKind::Pile
        | MatrixKind::LongDivision => (Delim::None, Delim::None),
        // A table kind this version does not know draws no delimiters.
        _ => (Delim::None, Delim::None),
    }
}

// -------------------------------------------------------------------------------------------
// Accents
// -------------------------------------------------------------------------------------------

/// An accent over or under its base.
///
/// Glyph accents are enlarged until they cover the base and centred on it. Their ink, not their
/// baseline, sits one accent gap from the base's ink: a spacing accent's ink is entirely above
/// its own baseline, so measuring from the baseline would leave a second gap the size of that
/// offset. `Bar`, `Line` and `Strike` are drawn as rules, `Line` as a pair of them, `Hat` and
/// `WideHat` as a caret of two strokes, and `Vector` uses an arrow glyph.
fn layout_accent(accent: &Accent, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let base = layout_node(&accent.base, &ctx.slot(0), 0.0, 0.0);
    let size = ctx.size();
    let spacing = &ctx.style.spacing;
    let gap = ctx.percent(spacing.embellishment_gap);
    let over = !accent.under;
    let font = ctx.font_override.unwrap_or(Font::Upright);

    let mut accent_node: Box;
    // Accent width, and its ink bounds relative to the accent's own baseline. Both bounds are
    // signed: a glyph whose ink sits entirely above the baseline has a positive lower bound.
    let (accent_w, accent_lower, accent_upper);
    if matches!(
        accent.kind,
        AccentKind::Bar | AccentKind::Line | AccentKind::Strike
    ) {
        let thickness = ctx.percent(spacing.strike_through_thickness);
        // A doubled line is the plain rule plus a second one a gap away from it.
        let doubled = accent.kind == AccentKind::Line;
        let pitch = if doubled {
            thickness + ctx.em(spacing.accent_double_rule_gap / 100.0)
        } else {
            0.0
        };
        let near = match accent.kind {
            AccentKind::Strike => (base.d - base.h) / 2.0,
            _ if over => -(base.h + gap + thickness / 2.0),
            _ => base.d + gap + thickness / 2.0,
        };
        let far = if doubled {
            Some(if over { near - pitch } else { near + pitch })
        } else {
            None
        };
        let ink = thickness + pitch;
        let mut rules = Vec::with_capacity(2);
        for centre in std::iter::once(near).chain(far) {
            rules.push(Box::Rule {
                x: 0.0,
                y: oy + centre,
                width: base.w,
                height: thickness / 2.0,
                depth: thickness / 2.0,
                dashed: false,
            });
        }
        accent_node = Box::HBox {
            items: rules,
            width: base.w,
            height: ink / 2.0,
            depth: ink / 2.0,
        };
        accent_w = base.w;
        accent_lower = -ink / 2.0;
        accent_upper = ink / 2.0;
    } else if matches!(accent.kind, AccentKind::Hat | AccentKind::WideHat) {
        // MathType draws a hat itself instead of taking a face's circumflex: two arms meeting at
        // an apex, weighted like a fraction rule. The text faces' U+02C6 is a filled wedge, which
        // reads far heavier than the hat MathType puts on the same formula.
        let thickness = ctx.em(ACCENT_HAT_THICKNESS);
        let half = thickness / 2.0;
        let natural = ctx.em(ACCENT_HAT_WIDTH);
        let width = if accent.kind == AccentKind::WideHat {
            base.w.max(natural)
        } else {
            natural
        };
        let ink = ctx.em(ACCENT_HAT_HEIGHT);
        // Ink edges one gap from the base's ink. The points sit half a stroke inside them, which
        // sizes the box to the constants; a filled cap overruns the edge by
        // `half * (|u_x| + |u_y| - 1)`, about 0.008 em.
        let (arm_y, apex_y) = if over {
            let bottom = -(base.h + gap);
            (bottom - half, bottom - ink + half)
        } else {
            let top = base.d + gap;
            (top + half, top + ink - half)
        };
        let points = vec![
            [half, oy + arm_y],
            [width / 2.0, oy + apex_y],
            [width - half, oy + arm_y],
        ];
        let stroke = Box::Stroke { points, thickness };
        // The stroke's own baseline is the ink edge nearer the base, so the leaf carries the
        // caret's ink the way a glyph leaf carries its glyph's ink.
        let (lower, upper) = if over { (0.0, ink) } else { (-ink, 0.0) };
        accent_node = leaf(stroke, width, upper.max(0.0), (-lower).max(0.0)).node;
        accent_w = width;
        accent_lower = lower;
        accent_upper = upper;
    } else if matches!(
        accent.kind,
        AccentKind::OverBrace
            | AccentKind::UnderBrace
            | AccentKind::OverBracket
            | AccentKind::UnderBracket
    ) {
        // A horizontal brace spans its base. Its ink, not its baseline, sits one accent gap from
        // the base's ink.
        let fit = fit_horizontal_brace(ctx, accent.kind, base.w);
        let y = if over {
            -(base.h + gap) + fit.lower
        } else {
            base.d + gap + fit.upper
        };
        accent_node = leaf(
            Box::Glyph {
                ch: fit.ch,
                font: fit.font,
                x: 0.0,
                y: oy + y,
                size,
                yscale: 1.0,
                xscale: fit.xscale,
                variant: fit.variant,
            },
            fit.advance,
            fit.upper.max(0.0),
            (-fit.lower).max(0.0),
        )
        .node;
        accent_w = fit.advance;
        accent_lower = fit.lower;
        accent_upper = fit.upper;
    } else if matches!(
        accent.kind,
        AccentKind::StrikeUp | AccentKind::StrikeDown | AccentKind::CrossStrike
    ) {
        // A diagonal cross-out runs through the base's ink, from one corner of its box to the
        // opposite one. The X form draws both slashes.
        let thickness = ctx.percent(spacing.strike_through_thickness);
        let mut items = Vec::new();
        if accent.kind != AccentKind::StrikeDown {
            items.push(Box::Stroke {
                points: vec![[0.0, oy + base.d], [base.w, oy - base.h]],
                thickness,
            });
        }
        if accent.kind != AccentKind::StrikeUp {
            items.push(Box::Stroke {
                points: vec![[0.0, oy - base.h], [base.w, oy + base.d]],
                thickness,
            });
        }
        accent_node = Box::HBox {
            items,
            width: base.w,
            height: base.h,
            depth: base.d,
        };
        accent_w = base.w;
        accent_lower = -base.d;
        accent_upper = base.h;
    } else if accent.kind == AccentKind::Arc {
        // MathType draws the arc itself: a half circle spanning the base.
        let thickness = ctx.percent(spacing.strike_through_thickness);
        let rise = ctx.em(ARC_RISE);
        let width = base.w.max(ctx.em(ARC_MIN_WIDTH));
        let top = -(base.h + gap);
        let bottom = base.d + gap;
        let mut points = Vec::with_capacity(17);
        for step in 0..=16 {
            let t = f64::from(step) / 16.0;
            let y = if over {
                top - rise * (std::f64::consts::PI * t).sin()
            } else {
                bottom + rise * (std::f64::consts::PI * t).sin()
            };
            points.push([width * t, oy + y]);
        }
        accent_node = Box::Stroke { points, thickness };
        accent_w = width;
        accent_lower = if over { 0.0 } else { -rise };
        accent_upper = if over { rise } else { 0.0 };
    } else if accent.kind == AccentKind::JointStatus {
        // A rule with a short tick at its left end. MathType has no published drawing for this
        // construct, so this is the shape the preview gives it.
        let thickness = ctx.percent(spacing.strike_through_thickness);
        let tick = ctx.em(JOINT_STATUS_TICK);
        let y = if over { -(base.h + gap) } else { base.d + gap };
        let rule = Box::Rule {
            x: 0.0,
            y: oy + y,
            width: base.w,
            height: thickness / 2.0,
            depth: thickness / 2.0,
            dashed: false,
        };
        let tick_points = if over {
            vec![[0.0, oy + y], [0.0, oy + y - tick]]
        } else {
            vec![[0.0, oy + y], [0.0, oy + y + tick]]
        };
        accent_node = Box::HBox {
            items: vec![
                rule,
                Box::Stroke {
                    points: tick_points,
                    thickness,
                },
            ],
            width: base.w,
            height: base.h,
            depth: base.d,
        };
        accent_w = base.w;
        accent_lower = if over { 0.0 } else { -tick - thickness / 2.0 };
        accent_upper = if over { tick + thickness / 2.0 } else { 0.0 };
    } else {
        let ch = accent_glyph(accent.kind).unwrap_or('~');
        let natural = ctx.metrics.advance(ch, font) * size;
        // Only the accents that legitimately span their base stretch to cover it; a dot or a
        // breve keeps its natural size, centred — stretched to a wide base it would balloon
        // and drift far above the glyph it belongs to.
        let stretches = matches!(
            accent.kind,
            AccentKind::WideTilde
                | AccentKind::Vector
                | AccentKind::ArrowRight
                | AccentKind::ArrowLeft
                | AccentKind::HarpoonRight
                | AccentKind::HarpoonLeft
                | AccentKind::DoubleArrow
        );
        let scale = if stretches {
            fit_scale(&ACCENT_SCALES, natural, base.w)
        } else {
            1.0
        };
        let w = natural * scale;
        let (lower, upper) = ctx.metrics.ink_bounds(ch, font);
        let (lower, upper) = (lower * size * scale, upper * size * scale);
        // Put the glyph's ink edge, not its baseline, one gap away from the base's ink.
        let y = if over {
            -(base.h + gap) + lower
        } else {
            base.d + gap + upper
        };
        let glyph = Box::Glyph {
            ch,
            font,
            x: 0.0,
            y: oy + y,
            size: size * scale,
            yscale: 1.0,
            xscale: 1.0,
            variant: 0,
        };
        accent_node = leaf(glyph, w, upper.max(0.0), (-lower).max(0.0)).node;
        accent_w = w;
        accent_lower = lower;
        accent_upper = upper;
    }
    translate(&mut accent_node, ox + (base.w - accent_w) / 2.0, 0.0);

    let strike = matches!(
        accent.kind,
        AccentKind::Strike
            | AccentKind::StrikeUp
            | AccentKind::StrikeDown
            | AccentKind::CrossStrike
    );
    let ink = accent_upper - accent_lower;
    let height = if over && !strike {
        base.h + gap + ink
    } else {
        base.h
    };
    let depth = if !over && !strike {
        base.d + gap + ink
    } else {
        base.d
    };
    let width = base.w.max(accent_w);
    // The accent adds ink above (or below) the base, but a superscript has to clear only the
    // material the accent decorates.
    let script_top = base.script_top;

    let mut items = Vec::new();
    let mut base_node = base.node;
    place(&mut base_node, &ctx.slot(0), ox, oy);
    if over {
        items.push(accent_node);
        items.push(base_node);
    } else {
        items.push(base_node);
        items.push(accent_node);
    }
    let mut laid = Laid::new(
        Box::VBox {
            items,
            width,
            height,
            depth,
        },
        width,
        height,
        depth,
    );
    laid.script_top = script_top;
    laid
}

/// A horizontal brace accent widened to cover its base.
struct BraceFit {
    ch: char,
    font: Font,
    /// Advance width in points, after any horizontal stretch.
    advance: f64,
    /// Signed ink bounds relative to the glyph's baseline, in points, like `ink_bounds`.
    lower: f64,
    upper: f64,
    /// Horizontal stretch applied to the chosen glyph.
    xscale: f64,
    /// Horizontal size variant the face supplied, 0 for the base shape.
    variant: u16,
}

/// Widen a brace-like accent to cover `target` points.
///
/// MathType's Fences face carries the horizontal braces as a family of complete glyphs, and a
/// math font carries horizontal size variants of the brace character. The narrowest shape that
/// covers the target is drawn as it is, so its stroke keeps the weight the face gave it; a base
/// wider than every shape stretches the widest one.
fn fit_horizontal_brace(ctx: &Ctx, kind: AccentKind, target: f64) -> BraceFit {
    let size = ctx.size();
    let under = matches!(kind, AccentKind::UnderBrace | AccentKind::UnderBracket);
    if matches!(kind, AccentKind::OverBrace | AccentKind::UnderBrace) {
        let mut family = Vec::new();
        for candidate in crate::fences::horizontal_braces(under) {
            if let Some(piece) = ctx.metrics.fence_piece(PieceFace::Fences, candidate) {
                family.push(BraceFit {
                    ch: candidate,
                    font: Font::Fences,
                    advance: piece.advance * size,
                    lower: -piece.depth * size,
                    upper: piece.height * size,
                    xscale: 1.0,
                    variant: 0,
                });
            }
        }
        if !family.is_empty() {
            return fit_closest(family, target);
        }
    }
    let font = ctx.font_override.unwrap_or(Font::Upright);
    let ch = accent_glyph(kind).unwrap_or('~');
    let (lower, upper) = ctx.metrics.ink_bounds(ch, font);
    let mut shapes = vec![BraceFit {
        ch,
        font,
        advance: ctx.metrics.advance(ch, font) * size,
        lower: lower * size,
        upper: upper * size,
        xscale: 1.0,
        variant: 0,
    }];
    for level in 1..=ctx.metrics.horizontal_variant_count(ch, font) {
        let Some(entry) = ctx.metrics.horizontal_variant(ch, font, level) else {
            continue;
        };
        let (lower, upper) = match ctx.metrics.horizontal_variant_ink_bounds(ch, font, level) {
            Some((lo, up)) => (lo * size, up * size),
            // A face that reports only clamped extents still sizes the brace; the gap then grows
            // by however far its ink sits from the baseline.
            None => (-entry.depth * size, entry.height * size),
        };
        shapes.push(BraceFit {
            ch,
            font,
            advance: entry.advance * size,
            lower,
            upper,
            xscale: 1.0,
            variant: level,
        });
    }
    fit_closest(shapes, target)
}

/// The narrowest shape among `shapes` that covers `target`, stretched when none does.
///
/// Prepared shapes are drawn as they are so their strokes keep the weight the face gave them.
/// Only a base wider than every shape is covered by stretching the widest one.
fn fit_closest(mut shapes: Vec<BraceFit>, target: f64) -> BraceFit {
    shapes.sort_by(|a, b| a.advance.total_cmp(&b.advance));
    let pick = shapes
        .iter()
        .position(|shape| shape.advance >= target)
        .unwrap_or(shapes.len() - 1);
    let mut chosen = shapes.swap_remove(pick);
    if chosen.advance > 0.0 && chosen.advance < target {
        chosen.xscale = target / chosen.advance;
        chosen.advance = target;
    }
    chosen
}

/// The glyph an accent is drawn with.
///
/// The wide accents use the spacing shapes rather than the combining ones the model stores, since
/// layout stretches them itself. It draws `Hat` and `WideHat` as strokes and never asks for their
/// character.
fn accent_glyph(kind: AccentKind) -> Option<char> {
    match kind {
        AccentKind::WideTilde => Some('~'),
        AccentKind::Vector => Some('\u{2192}'),
        other => other.glyph(),
    }
}

// -------------------------------------------------------------------------------------------
// Style overrides
// -------------------------------------------------------------------------------------------

fn layout_styled(styled: &Styled, ctx: &Ctx, ox: f64, oy: f64) -> Laid {
    let mut child = ctx.clone();
    // A class fixes the level its material sits at, so the slots inside it step down the ladder
    // as usual; a class that names a size also fixes the points at this level, and a recorded
    // size adjusts or replaces them.
    if let Some(style) = styled.style {
        child.level = level_of(style);
        child.own_size = None;
    }
    let base = match styled.style {
        Some(style) => ctx.style.tier_size(style),
        None => ctx.size(),
    };
    let size = match styled.size {
        Some(Size::Delta(delta)) => Some(base + f64::from(delta) / 32.0),
        Some(Size::Points(points)) => Some(f64::from(points) / 32.0),
        // A size form this version does not know keeps the class's size.
        Some(_) => Some(base),
        None if styled.style.is_some() => Some(base),
        None => None,
    };
    if let Some(size) = size.filter(|size| *size > 0.0) {
        child.own_size = Some(size);
    }
    if let Some(font) = styled.font {
        child.font_override = Some(font);
    }
    let mut laid = layout_node(&styled.body, &child.slot(0), ox, oy);
    // A nudge moves the ink without changing the space the item takes in the row, so the
    // surrounding material keeps its layout and only the subtree, anchors included, shifts.
    if let Some(nudge) = styled.nudge.filter(|nudge| !nudge.is_zero()) {
        let dx = f64::from(nudge.dx) / 32.0;
        // The stream counts upwards while the box coordinates grow downwards.
        let dy = -f64::from(nudge.dy) / 32.0;
        translate(&mut laid.node, dx, dy);
        child.slot(0).shift_rows(dx, dy);
    }
    laid
}
