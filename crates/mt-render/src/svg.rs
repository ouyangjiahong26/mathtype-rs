//! SVG backend.
//!
//! Glyphs are written as filled outline paths rather than `<text>` elements, so the MathType
//! letter shapes travel with the document and no font has to be installed where it is viewed.
//! Curves are emitted as quadratic and cubic path commands straight from the glyph outlines.
//! Coordinates are points, `y` growing downwards, the same system the layout already uses.

use crate::Item;
use crate::outline::{Path, Seg};
use mt_layout::constants::{PLACEHOLDER_DASH, PLACEHOLDER_STROKE};

/// Render the collected items as a self-contained SVG document.
pub(crate) fn render(
    items: &[Item],
    bounds: (f64, f64, f64, f64),
    foreground: [u8; 4],
    background: Option<[u8; 4]>,
) -> String {
    let (x0, y0, x1, y1) = bounds;
    let width = (x1 - x0).max(1e-9);
    let height = (y1 - y0).max(1e-9);
    let mut svg = String::new();
    svg.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\"");
    svg.push_str(&format!(
        " viewBox=\"{} {} {} {}\"",
        number(x0),
        number(y0),
        number(width),
        number(height)
    ));
    svg.push_str(&format!(
        " width=\"{}pt\" height=\"{}pt\">\n",
        number(width),
        number(height)
    ));
    if let Some(background) = background {
        svg.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
            number(x0),
            number(y0),
            number(width),
            number(height),
            colour(background)
        ));
    }

    let fill = colour(foreground);
    for item in items {
        match item {
            Item::Glyph { path } => {
                let Some(data) = path_data(path) else {
                    continue;
                };
                svg.push_str(&format!(
                    "<path d=\"{data}\" fill=\"{fill}\" fill-rule=\"nonzero\"/>\n"
                ));
            }
            Item::Rule {
                x,
                y,
                width,
                height,
                depth,
                dashed,
            } => {
                let top = number(y - height);
                let (x, width, height) = (number(*x), number(*width), number(height + depth));
                if *dashed {
                    let dash = number(PLACEHOLDER_DASH);
                    svg.push_str(&format!(
                        "<rect x=\"{x}\" y=\"{top}\" width=\"{width}\" height=\"{height}\" fill=\"none\" stroke=\"{fill}\" stroke-width=\"{}\" stroke-dasharray=\"{dash} {dash}\"/>\n",
                        number(PLACEHOLDER_STROKE)
                    ));
                } else {
                    svg.push_str(&format!(
                        "<rect x=\"{x}\" y=\"{top}\" width=\"{width}\" height=\"{height}\" fill=\"{fill}\"/>\n"
                    ));
                }
            }
        }
    }
    svg.push_str("</svg>\n");
    svg
}

/// The `d` attribute of one glyph outline, or `None` when the glyph has no contours.
fn path_data(path: &Path) -> Option<String> {
    let mut data = String::new();
    for contour in &path.contours {
        if contour.segs.is_empty() {
            continue;
        }
        data.push('M');
        point(&mut data, contour.start);
        for segment in &contour.segs {
            match *segment {
                Seg::Line(end) => {
                    data.push('L');
                    point(&mut data, end);
                }
                Seg::Quad(control, end) => {
                    data.push('Q');
                    point(&mut data, control);
                    point(&mut data, end);
                }
                Seg::Cubic(first, second, end) => {
                    data.push('C');
                    point(&mut data, first);
                    point(&mut data, second);
                    point(&mut data, end);
                }
            }
        }
        data.push('Z');
    }
    if data.is_empty() { None } else { Some(data) }
}

/// Append one coordinate pair, with a separating space before it.
fn point(data: &mut String, p: [f64; 2]) {
    data.push(' ');
    data.push_str(&number(p[0]));
    data.push(' ');
    data.push_str(&number(p[1]));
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

/// An RGBA colour as an SVG paint value.
fn colour(rgba: [u8; 4]) -> String {
    if rgba[3] == 255 {
        format!("#{:02x}{:02x}{:02x}", rgba[0], rgba[1], rgba[2])
    } else {
        format!(
            "rgba({},{},{},{})",
            rgba[0],
            rgba[1],
            rgba[2],
            number(f64::from(rgba[3]) / 255.0)
        )
    }
}
