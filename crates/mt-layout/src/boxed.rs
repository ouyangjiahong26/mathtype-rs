//! The positioned box tree that layout produces.

use mt_core::Font;

use crate::PieceFace;

/// A positioned piece of a laid-out equation.
///
/// Coordinates are in points and absolute within the root box of the equation: `x` grows to the
/// right, `y` grows downwards with the baseline of the leftmost item at zero, which is also the
/// orientation SVG uses. Every variant that can contain children reports its own width, height
/// (above the baseline) and depth (below it).
///
/// Leaves are always placed inside an [`Box::HBox`] that carries their extents, so
/// [`Box::width`], [`Box::height`] and [`Box::depth`] are exact for every box layout returns.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Box {
    /// Horizontal sequence, laid out left to right.
    HBox {
        items: Vec<Box>,
        width: f64,
        height: f64,
        depth: f64,
    },
    /// Vertical sequence, listed top to bottom.
    VBox {
        items: Vec<Box>,
        width: f64,
        height: f64,
        depth: f64,
    },
    /// One glyph, positioned by the baseline point of its left edge.
    ///
    /// `size` is the font size in points. `yscale` is the vertical stretch factor applied about
    /// the anchor: 1.0 for ordinary glyphs, larger for delimiters and radicals that had to grow
    /// beyond the tallest shape the face offers. `xscale` is the matching horizontal stretch about
    /// the pen, used by a brace that outgrew the widest shape its face offers, and 1.0 otherwise.
    /// `variant` selects a prepared
    /// shape of the face's OpenType MATH table: 0 is the base shape, `n` is the nth shape along
    /// the axis the glyph grows, taller for a delimiter and wider for a horizontal brace.
    Glyph {
        ch: char,
        font: Font,
        x: f64,
        y: f64,
        size: f64,
        yscale: f64,
        xscale: f64,
        variant: u16,
    },
    /// One tall piece of a delimiter, positioned by the baseline point of its left edge.
    ///
    /// MathType assembles a delimiter taller than its base glyph from pieces of the Symbol face:
    /// a top hook, a repeating extension segment and a bottom hook. The Fences face supplies the
    /// bar, floor and ceiling corners. `face` names the face the codepoint belongs to, and the
    /// piece is drawn at the surrounding size, so its stroke keeps the weight the face gave it
    /// whatever the assembled height is.
    FenceGlyph {
        face: PieceFace,
        ch: char,
        x: f64,
        y: f64,
        size: f64,
    },
    /// A stroked polyline: the segments a delimiter is drawn with instead of glyphs.
    ///
    /// `points` are the vertices in layout point coordinates and `thickness` the width of the
    /// stroke in points. A tall angle bracket is two such segments meeting at the middle of its
    /// height, which is how MathType draws it: the face has no angled pieces to assemble.
    Stroke {
        points: Vec<[f64; 2]>,
        thickness: f64,
    },
    /// Filled rectangle, spanning `x .. x + width` horizontally and
    /// `y - height .. y + depth` vertically. `dashed` marks the placeholder of an empty slot.
    Rule {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        depth: f64,
        dashed: bool,
    },
    /// Horizontal advance without ink, either an explicit space or inter-atom spacing.
    Kern { width: f64 },
}

impl Box {
    /// A horizontal sequence with the given extents.
    pub fn hbox(items: Vec<Box>, width: f64, height: f64, depth: f64) -> Self {
        Box::HBox {
            items,
            width,
            height,
            depth,
        }
    }

    /// A vertical sequence with the given extents.
    pub fn vbox(items: Vec<Box>, width: f64, height: f64, depth: f64) -> Self {
        Box::VBox {
            items,
            width,
            height,
            depth,
        }
    }

    /// One glyph, positioned by the baseline point of its left edge.
    #[allow(clippy::too_many_arguments)]
    pub fn glyph(
        ch: char,
        font: Font,
        x: f64,
        y: f64,
        size: f64,
        yscale: f64,
        xscale: f64,
        variant: u16,
    ) -> Self {
        Box::Glyph {
            ch,
            font,
            x,
            y,
            size,
            yscale,
            xscale,
            variant,
        }
    }

    /// One tall piece of a delimiter, positioned by the baseline point of its left edge.
    pub fn fence_glyph(face: PieceFace, ch: char, x: f64, y: f64, size: f64) -> Self {
        Box::FenceGlyph {
            face,
            ch,
            x,
            y,
            size,
        }
    }

    /// A stroked polyline.
    pub fn stroke(points: Vec<[f64; 2]>, thickness: f64) -> Self {
        Box::Stroke { points, thickness }
    }

    /// A filled rectangle, dashed when it is an empty slot's placeholder.
    pub fn rule(x: f64, y: f64, width: f64, height: f64, depth: f64, dashed: bool) -> Self {
        Box::Rule {
            x,
            y,
            width,
            height,
            depth,
            dashed,
        }
    }

    /// Horizontal advance without ink.
    pub fn kern(width: f64) -> Self {
        Box::Kern { width }
    }

    /// Horizontal extent in points.
    ///
    /// Zero for a bare glyph or stroke, whose extent lives in the box that encloses it.
    pub fn width(&self) -> f64 {
        match self {
            Box::HBox { width, .. } | Box::VBox { width, .. } | Box::Rule { width, .. } => *width,
            Box::Kern { width } => *width,
            Box::Glyph { .. } | Box::FenceGlyph { .. } | Box::Stroke { .. } => 0.0,
        }
    }

    /// Extent above the baseline in points.
    ///
    /// Zero for a bare glyph or stroke, whose extent lives in the box that encloses it.
    pub fn height(&self) -> f64 {
        match self {
            Box::HBox { height, .. } | Box::VBox { height, .. } => *height,
            Box::Rule { height, .. } => *height,
            Box::Kern { .. } | Box::Glyph { .. } | Box::FenceGlyph { .. } | Box::Stroke { .. } => {
                0.0
            }
        }
    }

    /// Extent below the baseline in points.
    ///
    /// Zero for a bare glyph or stroke, whose extent lives in the box that encloses it.
    pub fn depth(&self) -> f64 {
        match self {
            Box::HBox { depth, .. } | Box::VBox { depth, .. } => *depth,
            Box::Rule { depth, .. } => *depth,
            Box::Kern { .. } | Box::Glyph { .. } | Box::FenceGlyph { .. } | Box::Stroke { .. } => {
                0.0
            }
        }
    }

    /// Whether the box contains no children.
    pub fn is_empty(&self) -> bool {
        match self {
            Box::HBox { items, .. } | Box::VBox { items, .. } => items.is_empty(),
            _ => false,
        }
    }

    /// Visit this box and every box inside it, parents before children.
    pub fn visit(&self, visit: &mut impl FnMut(&Box)) {
        visit(self);
        if let Box::HBox { items, .. } | Box::VBox { items, .. } = self {
            for item in items {
                item.visit(visit);
            }
        }
    }
}
