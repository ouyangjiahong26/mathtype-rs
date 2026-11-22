//! SVG preview of a laid-out box.
//!
//! The output is a self-contained document: one `<text>` per glyph, one `<rect>` per rule and one
//! `<line>` per stroked segment, with no external references, so it can be shown in a browser,
//! embedded in a report or diffed in a test. Two elements do name a face a reader may not have:
//! a piece of an assembled delimiter or a tall radical is set in the Symbol face, a system font
//! most Linux installs lack, a bar or corner piece is set in the Fences face, which is MathType's
//! own, and a stroked angle bracket is drawn as lines instead of a glyph. A viewer without the
//! named face shows a missing-glyph box for a Symbol piece, which is a private-use codepoint, or
//! the piece's own letter for a Fences piece.
//! [`to_svg`] documents those limits. Use `mt_render::render_svg` for a picture whose glyphs are
//! outlines.

use crate::constants::{PLACEHOLDER_DASH, PLACEHOLDER_STROKE, SVG_PADDING};
use crate::{Box, LayoutStyle, PieceFace};
use mt_core::Font;
use mt_core::faces::symbol_private_use_code;

/// Font stack every glyph is set in.
const FONT_FAMILY: &str = "Latin Modern Math, STIX Two Math, Cambria Math, serif";

/// Stroke colour of the dashed empty-slot placeholder.
const PLACEHOLDER_COLOR: &str = "#888888";

/// The rectangle `to_svg` draws into, as `x`, `y`, `width` and `height`.
///
/// `y` is negative because the root box's baseline sits `height` points below its top edge.
pub fn view_box(root: &Box, style: &LayoutStyle) -> (f64, f64, f64, f64) {
    let padding = SVG_PADDING * style.size;
    let width = root.width() + 2.0 * padding;
    let height = root.height() + root.depth() + 2.0 * padding;
    (-padding, -root.height() - padding, width, height)
}

/// Render `root` as a self-contained SVG document.
///
/// This is the text-based preview: every glyph is a `<text>` element set in an installed math
/// font, so the result stays selectable and searchable. Use `mt_render::render_svg` for an
/// exported picture whose glyphs are outlines and do not depend on an installed font.
///
/// A `<text>` element names a character, not an OpenType MATH size variant. A delimiter or radical
/// that the layout grew through a size variant is therefore drawn at the base shape's size here,
/// smaller than the height its box reserved. A glyph that grew by vertical stretch keeps that
/// stretch. The pieces of an assembled delimiter are named in the Symbol or Fences face. Symbol
/// is a system font absent from most Linux installs, Fences is MathType's own. A viewer without
/// the named face shows a missing-glyph box where a Symbol piece belongs, or the piece's own
/// letter for a Fences piece. Use `mt_render::render_svg` for an exported picture that draws the
/// chosen variant and the pieces as outlines.
pub fn to_svg(root: &Box, style: &LayoutStyle) -> String {
    let (x, y, width, height) = view_box(root, style);
    let mut svg = String::new();
    svg.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\"");
    svg.push_str(&format!(
        " viewBox=\"{} {} {} {}\"",
        number(x),
        number(y),
        number(width),
        number(height)
    ));
    svg.push_str(&format!(
        " width=\"{}pt\" height=\"{}pt\">\n",
        number(width),
        number(height)
    ));
    write_box(&mut svg, root);
    svg.push_str("</svg>\n");
    svg
}

fn write_box(svg: &mut String, node: &Box) {
    match node {
        Box::HBox { items, .. } | Box::VBox { items, .. } => {
            for item in items {
                write_box(svg, item);
            }
        }
        Box::Kern { .. } => {}
        Box::Glyph {
            ch,
            font,
            x,
            y,
            size,
            yscale,
            xscale,
            // A text element has no way to name a MATH size variant. The stretch factors still
            // apply the fallback of a face that had no variant.
            variant: _,
        } => {
            let stretch = (*yscale != 1.0 || *xscale != 1.0).then_some((*xscale, *yscale));
            // A Fences codepoint is a letter of that face, and the Symbol face's private-use
            // glyphs, the radical among them, have no character in the math-font stack.
            let family = if *font == Font::Fences {
                "Fences"
            } else if *font == Font::Symbol && symbol_private_use_code(*ch).is_some() {
                "Symbol"
            } else {
                FONT_FAMILY
            };
            write_text(
                svg,
                *ch,
                (*x, *y, *size),
                family,
                (font.is_bold(), font.is_italic()),
                stretch,
            );
        }
        // The piece's face is not part of the math font stack, so the text names it; a reader
        // without it sees the piece's own codepoint instead.
        Box::FenceGlyph {
            face,
            ch,
            x,
            y,
            size,
        } => {
            let family = match face {
                PieceFace::Symbol => "Symbol",
                PieceFace::Fences => "Fences",
            };
            write_text(svg, *ch, (*x, *y, *size), family, (false, false), None);
        }
        // Square caps extend each segment by half the stroke width, matching the outline backends,
        // which lengthen every segment the same way so two arms overlap at a shared vertex.
        Box::Stroke { points, thickness } => {
            let width = number(*thickness);
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                svg.push_str(&format!(
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"black\" stroke-width=\"{width}\" stroke-linecap=\"square\"/>\n",
                    number(a[0]),
                    number(a[1]),
                    number(b[0]),
                    number(b[1])
                ));
            }
        }
        Box::Rule {
            x,
            y,
            width,
            height,
            depth,
            dashed,
        } => {
            let top = number(y - height);
            let (x, width, full_height) = (number(*x), number(*width), number(height + depth));
            if *dashed {
                let dash = number(PLACEHOLDER_DASH);
                svg.push_str(&format!(
                    "<rect x=\"{x}\" y=\"{top}\" width=\"{width}\" height=\"{full_height}\" fill=\"none\" stroke=\"{PLACEHOLDER_COLOR}\" stroke-width=\"{}\" stroke-dasharray=\"{dash} {dash}\"/>\n",
                    number(PLACEHOLDER_STROKE)
                ));
            } else {
                svg.push_str(&format!(
                    "<rect x=\"{x}\" y=\"{top}\" width=\"{width}\" height=\"{full_height}\" fill=\"black\"/>\n"
                ));
            }
        }
    }
}

/// Format a coordinate: three decimals, trailing zeros removed, never `-0`.
fn number(value: f64) -> String {
    let rounded = if value == 0.0 {
        0.0
    } else {
        (value * 1000.0).round() / 1000.0
    };
    format!("{rounded}")
}

/// Write one glyph as a `<text>` element, optionally stretched about its baseline.
#[allow(clippy::too_many_arguments)]
fn write_text(
    svg: &mut String,
    ch: char,
    (x, y, size): (f64, f64, f64),
    family: &str,
    (bold, italic): (bool, bool),
    stretch: Option<(f64, f64)>,
) {
    let (x, y, size) = (number(x), number(y), number(size));
    svg.push_str(&format!(
        "<text x=\"{x}\" y=\"{y}\" font-size=\"{size}\" font-family=\"{family}\""
    ));
    if italic {
        svg.push_str(" font-style=\"italic\"");
    }
    if bold {
        svg.push_str(" font-weight=\"bold\"");
    }
    if let Some((xs, ys)) = stretch {
        let (xs, ys) = (number(xs), number(ys));
        svg.push_str(&format!(
            " transform=\"translate({x} {y}) scale({xs} {ys}) translate(-{x} -{y})\""
        ));
    }
    svg.push('>');
    push_escaped(svg, ch);
    svg.push_str("</text>\n");
}

/// Append `ch` with the XML special characters escaped.
fn push_escaped(svg: &mut String, ch: char) {
    match ch {
        '&' => svg.push_str("&amp;"),
        '<' => svg.push_str("&lt;"),
        '>' => svg.push_str("&gt;"),
        '"' => svg.push_str("&quot;"),
        '\'' => svg.push_str("&apos;"),
        other => svg.push(other),
    }
}
