//! Glyph metrics: the interface layout draws its measurements from, plus a deterministic
//! built-in approximation for tests and previews.

use mt_core::Font;

/// One vertical size variant of a glyph that can grow, in em units at full size.
///
/// A math font stores a few prepared taller shapes for delimiters and radicals in its OpenType
/// MATH table, so a growing glyph can step through shapes whose strokes stay close to the base
/// weight instead of being scaled uniformly.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct GlyphVariant {
    /// Advance width of the variant in em units.
    pub advance: f64,
    /// Extent above the baseline in em units.
    pub height: f64,
    /// Extent below the baseline in em units.
    pub depth: f64,
    /// Horizontal offset, in em, that moves a tall piece's outline onto the position the face's
    /// horizontal metrics declare for its ink.
    ///
    /// The standard Symbol face draws the right-hand tall pieces at the left of their cell and
    /// gives them the side bearing that puts them on the hook's stem. Layout places a piece at
    /// `pen + inset`, so its ink lands at the declared side bearing. Zero for a glyph whose
    /// outline already starts there, and for the vertical variants, which are drawn at the pen.
    pub inset: f64,
    /// Ink's left edge, in em units at full size, relative to the pen the glyph is drawn at
    /// once [`inset`](Self::inset) is applied.
    ///
    /// A tall piece lands its outline at `pen + inset`, so this is the side bearing its face
    /// declares. An assembled delimiter takes the smallest of its pieces' values as its own ink
    /// left edge, which is what a left delimiter keeps on the bearing of the base glyph it
    /// replaces. A vertical size variant has no inset and reports its outline's own left edge.
    pub ink_left: f64,
    /// Left edge of the glyph's top stroke, in em units at full size, in the frame of
    /// the outline's own coordinates: the left end of the flat top the radical's diagonal
    /// ends in.
    ///
    /// A radical's overbar starts here, so its left end is the flat top's left end and the
    /// corner is square. `None` when the face does not say, and the overbar then covers the
    /// whole sign.
    pub top_left: Option<f64>,
}

impl GlyphVariant {
    /// A variant with the given advance and ink extents, drawn at the pen and naming no flat
    /// top.
    pub fn new(advance: f64, height: f64, depth: f64, ink_left: f64) -> Self {
        Self {
            advance,
            height,
            depth,
            inset: 0.0,
            ink_left,
            top_left: None,
        }
    }

    /// The horizontal offset that moves the outline onto the face's side bearing.
    pub fn with_inset(mut self, inset: f64) -> Self {
        self.inset = inset;
        self
    }

    /// The left edge of a radical's flat top, in em units.
    pub fn with_top_left(mut self, top_left: f64) -> Self {
        self.top_left = Some(top_left);
        self
    }
}

/// The face a tall piece is drawn from.
///
/// MathType draws a delimiter taller than its base glyph from the Symbol face's prepared tall
/// glyphs, the same pieces its own preview stacks, and draws a tall radical from that face's whole
/// radical glyph. The Fences face supplies the pieces of the constructs MathType registers there
/// instead: the vertical bar, the floor and ceiling corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PieceFace {
    /// The Symbol face's extended delimiter glyphs and its radical.
    Symbol,
    /// The Fences face's pieces.
    Fences,
}

/// Measurements layout needs from a font, all in em units at full size.
pub trait FontMetrics {
    /// Advance width of a glyph in em units at full size.
    fn advance(&self, ch: char, font: Font) -> f64;

    /// Glyph extent above the baseline, in em units at full size.
    fn height(&self, ch: char, font: Font) -> f64;

    /// Glyph extent below the baseline, in em units at full size.
    fn depth(&self, ch: char, font: Font) -> f64;

    /// Distance a superscript keeps from the glyph's advance width, in em units at full size.
    ///
    /// The correction pushes a superscript past ink that overhangs the advance, such as the right
    /// arm of an italic capital. A face that carries no correction reports zero.
    fn italic_correction(&self, _ch: char, _font: Font) -> f64 {
        0.0
    }

    /// Glyph ink extent below and above the baseline, in em units at full size.
    ///
    /// Both bounds are signed, so a glyph whose ink sits entirely above the baseline, such as a
    /// spacing accent, reports a positive lower bound. `height` and `depth` clamp at the baseline
    /// instead, since a glyph box and the glyphs fitted to it only care how far their ink reaches
    /// to each side.
    fn ink_bounds(&self, ch: char, font: Font) -> (f64, f64) {
        (-self.depth(ch, font), self.height(ch, font))
    }

    /// Ink's left edge, in em units at full size, relative to the glyph's pen position.
    ///
    /// A delimiter that fits in its base glyph is drawn at the pen and keeps the left bearing
    /// the face gives that glyph. A delimiter assembled from tall pieces lays its ink out from
    /// the pen instead, so a left delimiter reads this bearing to start its ink where the base
    /// glyph would. `None` leaves an assembled delimiter's ink where its pieces put it.
    fn ink_left(&self, _ch: char, _font: Font) -> Option<f64> {
        None
    }

    /// Distance from the baseline to the axis of a fraction rule, in em units.
    fn axis_height(&self) -> f64 {
        0.25
    }

    /// Number of vertical size variants the face offers for `ch`, beyond its base shape.
    ///
    /// A face without an OpenType MATH table has none, and growing glyphs are stretched instead.
    fn variant_count(&self, _ch: char, _font: Font) -> u16 {
        0
    }

    /// Metrics of vertical size variant `level`, counted from 1 in increasing height.
    fn variant(&self, _ch: char, _font: Font, _level: u16) -> Option<GlyphVariant> {
        None
    }

    /// Number of horizontal size variants the face offers for `ch`, beyond its base shape.
    ///
    /// A horizontal brace is a few prepared wider shapes in a math font's OpenType MATH table, so
    /// widening one steps through those shapes instead of stretching the base one.
    fn horizontal_variant_count(&self, _ch: char, _font: Font) -> u16 {
        0
    }

    /// Metrics of horizontal size variant `level`, counted from 1 in increasing width.
    fn horizontal_variant(&self, _ch: char, _font: Font, _level: u16) -> Option<GlyphVariant> {
        None
    }

    /// Ink bounds of horizontal size variant `level`, signed like [`ink_bounds`](Self::ink_bounds).
    ///
    /// A variant's advance and clamped extents size it; the signed bounds place its ink exactly,
    /// which a horizontal brace needs because its ink sits entirely above or below its baseline.
    fn horizontal_variant_ink_bounds(
        &self,
        _ch: char,
        _font: Font,
        _level: u16,
    ) -> Option<(f64, f64)> {
        None
    }

    /// Metrics of the tall piece drawn at codepoint `ch` in `face`, in em units at full size.
    ///
    /// MathType assembles a delimiter taller than its base glyph from the Symbol face's prepared
    /// tall glyphs: a top hook, a repeating extension segment and a bottom hook, with a brace
    /// adding a middle cusp. The same face holds the radical as one whole glyph. Its Fences face
    /// holds the pieces of the vertical bar and the floor and ceiling corners. A source without
    /// the named face returns `None`, which makes layout fall back to stretching the base glyph.
    fn fence_piece(&self, _face: PieceFace, _ch: char) -> Option<GlyphVariant> {
        None
    }
}

/// A deterministic approximation of a math font, for tests and for previews that carry no real
/// font metrics.
///
/// The numbers are Computer-Modern-like: a lowercase x-height of 0.45 em, uppercase letters and
/// digits about 0.7 em tall, delimiters 1 em tall, and a math axis 0.25 em above the baseline.
/// The face is ignored, so a bold or italic glyph measures like its upright counterpart.
#[derive(Clone, Copy, Debug, Default)]
pub struct ApproxMetrics;

impl FontMetrics for ApproxMetrics {
    fn advance(&self, ch: char, _font: Font) -> f64 {
        measurement(ch).0
    }

    fn height(&self, ch: char, _font: Font) -> f64 {
        measurement(ch).1
    }

    fn depth(&self, ch: char, _font: Font) -> f64 {
        measurement(ch).2
    }
}

/// Advance, height and depth of `ch`, measuring a styled variant like its plain letter.
fn measurement(ch: char) -> (f64, f64, f64) {
    let ch = crate::math_base(ch).unwrap_or(ch);
    match ch {
        '0'..='9' => (0.5, 0.65, 0.0),
        'A'..='Z' => (0.7, 0.7, 0.0),
        'a'..='z' => match ch {
            'i' | 'l' => (0.28, 0.45, 0.0),
            'j' => (0.28, 0.45, 0.2),
            'g' | 'p' | 'q' | 'y' => (0.5, 0.45, 0.2),
            _ => (0.5, 0.45, 0.0),
        },
        '+' => (0.78, 0.58, 0.08),
        '-' | '\u{2212}' => (0.78, 0.25, 0.25),
        '=' => (0.78, 0.37, 0.37),
        '*' => (0.5, 0.45, 0.0),
        '/' => (0.5, 0.75, 0.25),
        '(' | ')' | '\u{230A}' | '\u{230B}' | '\u{2308}' | '\u{2309}' => (0.389, 0.75, 0.25),
        '[' | ']' | '|' | '\u{2016}' | '\u{27E8}' | '\u{27E9}' => (0.278, 0.75, 0.25),
        '{' | '}' => (0.5, 0.75, 0.25),
        ',' | ';' => (0.278, 0.1, 0.15),
        ':' => (0.278, 0.35, 0.15),
        '.' => (0.278, 0.05, 0.0),
        '\u{221A}' => (0.8, 0.85, 0.15),
        '\u{222B}' | '\u{222E}' => (0.4, 0.85, 0.35),
        '\u{2211}' | '\u{220F}' | '\u{22C3}' => (1.0, 0.75, 0.25),
        '\u{02C6}' | '\u{02DC}' | '~' | '\u{02D9}' | '\u{00A8}' | '\u{02D8}' | '\u{02C7}'
        | '\u{00B4}' | '`' | '\u{02DA}' | '\u{2192}' | '\u{2190}' | '\u{23DE}' | '\u{23DF}'
        | '\u{23B4}' | '\u{23B5}' | '\u{23DC}' | '\u{23DD}' => (0.4, 0.25, 0.0),
        _ => (0.5, 0.6, 0.0),
    }
}
