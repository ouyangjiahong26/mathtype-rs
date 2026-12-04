//! Writing MathML from the equation tree.
//!
//! The four structural size classes are written as the `scriptlevel` and `displaystyle` they
//! correspond to. The symbol and user classes name a size rather than a structure, and MathML
//! keeps no size but the inherited one, so they are written at full size; a size recorded on a
//! subtree is dropped for the same reason. A character in a user style is written in its explicit
//! face, because MathML has no style slot to name.

use crate::{
    NAMESPACE, accent_char, class_marker, class_of, delim_chars, font_marker, kind_marker,
    line_name, side_name, space_width, table_align_name, variant_of,
};
use mt_core::{
    Char, Class, FenceAlign, Font, FracKind, LineStyle, Math, MathStyle, Matrix, Node, Path,
    Report, Side, Styled, VerticalAlign, Written,
};

/// Writes a MathML presentation document.
///
/// The result is a self-contained `m:math` fragment with the namespace declared, so it can be
/// embedded anywhere a MathML element is allowed. The report names what the markup cannot carry,
/// such as a recorded size, a positional offset or a table's row distances.
pub fn write(math: &Math) -> Written<String> {
    let mut out = String::new();
    let mut report = Report::new();
    let path = Path::root();
    out.push_str("<m:math xmlns:m=\"");
    out.push_str(NAMESPACE);
    out.push_str("\" display=\"");
    out.push_str(if math.inline { "inline" } else { "block" });
    out.push_str("\">");
    match math.style {
        MathStyle::Script | MathStyle::ScriptScript => {
            out.push_str("<m:mstyle scriptlevel=\"");
            out.push_str(if math.style == MathStyle::Script {
                "1"
            } else {
                "2"
            });
            out.push_str("\">");
            node(&mut out, &math.body, &mut report, &path);
            close(&mut out, "m:mstyle");
        }
        MathStyle::Text => {
            out.push_str("<m:mstyle scriptlevel=\"0\" displaystyle=\"false\">");
            node(&mut out, &math.body, &mut report, &path);
            close(&mut out, "m:mstyle");
        }
        // The symbol and user classes name a size rather than a structure, and MathML keeps no
        // sizes of its own beyond the script levels: they write at full size.
        MathStyle::Symbol | MathStyle::SubSymbol | MathStyle::User1 | MathStyle::User2 => {
            report.lose(
                path.to_string(),
                "Math.style",
                "MathML has no size class for this preset, so the equation is written at full size",
            );
            node(&mut out, &math.body, &mut report, &path);
        }
        MathStyle::Full => node(&mut out, &math.body, &mut report, &path),
        // A size preset a later version adds has no MathML spelling either.
        _ => {
            report.lose(
                path.to_string(),
                "Math.style",
                "MathML has no size class for a preset this version does not know",
            );
            node(&mut out, &math.body, &mut report, &path);
        }
    }
    close(&mut out, "m:math");
    Written::new(out, report)
}

/// Writes one node.
fn node(out: &mut String, value: &Node, report: &mut Report, path: &Path) {
    match value {
        Node::Row(row) => {
            if row.is_empty() {
                return out.push_str("<m:mrow/>");
            }
            open(out, "m:mrow", &[]);
            for (index, item) in row.iter().enumerate() {
                node(out, item, report, &path.child(index));
            }
            close(out, "m:mrow");
        }
        Node::Char(character) => character_node(out, character),
        Node::Text(text) => text_node(out, "m:mtext", &text.text, text.font),
        Node::Space(space) => empty_element(out, "m:mspace", &[("width", space_width(*space))]),
        Node::Frac(fraction) => {
            if fraction.small {
                report.lose(
                    path.to_string(),
                    "Frac.small",
                    "MathML has no fraction size preset flag, so the smaller size is not written",
                );
            }
            let mut attrs: Vec<(&str, &str)> = Vec::new();
            match fraction.kind {
                FracKind::Bar => {}
                FracKind::Slash => attrs.push(("bevelled", "true")),
                FracKind::NoBar => attrs.push(("linethickness", "0")),
                FracKind::Linear => {
                    attrs.push(("bevelled", "true"));
                    attrs.push(("linethickness", "0"));
                }
            }
            open(out, "m:mfrac", &attrs);
            node(out, &fraction.num, report, &path.child(0));
            node(out, &fraction.den, report, &path.child(1));
            close(out, "m:mfrac");
        }
        Node::Sqrt(radical) => match &radical.index {
            None => {
                open(out, "m:msqrt", &[]);
                node(out, &radical.radicand, report, &path.child(0));
                close(out, "m:msqrt");
            }
            Some(index) => {
                open(out, "m:mroot", &[]);
                // `mroot` lists the base first and the index second; the tree names them in the
                // same order, so the slots follow the markup.
                node(out, &radical.radicand, report, &path.child(1));
                node(out, index, report, &path.child(0));
                close(out, "m:mroot");
            }
        },
        Node::Scripts(scripts) => {
            if scripts.precedes {
                open(out, "m:mmultiscripts", &[]);
                node(out, &scripts.base, report, &path.child(0));
                // The post-script slots are empty; the pre scripts follow `<mprescripts/>`.
                out.push_str("<m:none/><m:none/><m:mprescripts/>");
                match &scripts.sub {
                    Some(sub) => node(out, sub, report, &path.child(1)),
                    None => out.push_str("<m:none/>"),
                }
                match &scripts.sup {
                    Some(sup) => node(out, sup, report, &path.child(2)),
                    None => out.push_str("<m:none/>"),
                }
                close(out, "m:mmultiscripts");
            } else {
                attached(
                    out,
                    &scripts.base,
                    scripts.sub.as_ref(),
                    scripts.sup.as_ref(),
                    false,
                    &[],
                    report,
                    path,
                );
            }
        }
        Node::LabeledArrow(arrow) => {
            let base = Char::new(
                arrow.arrow.glyph().unwrap_or('\u{2192}'),
                mt_core::Class::Rel,
                mt_core::Font::Upright,
            );
            // The arrow glyph is not a slot; the upper text is slot 0 and the lower
            // text is slot 1, so the loss paths follow `LabeledArrow::slot` rather than
            // the synthetic base/under/over order of `attached`.
            match (arrow.under.as_ref(), arrow.over.as_ref()) {
                (None, None) => character_node(out, &base),
                (under, over) => {
                    let name = match (under, over) {
                        (Some(_), Some(_)) => "m:munderover",
                        (None, Some(_)) => "m:mover",
                        _ => "m:munder",
                    };
                    open(out, name, &[]);
                    character_node(out, &base);
                    if let Some(under) = under {
                        node(out, under, report, &path.child(usize::from(over.is_some())));
                    }
                    if let Some(over) = over {
                        node(out, over, report, &path.child(0));
                    }
                    close(out, name);
                }
            }
        }
        Node::Limits(limits) => {
            let align = side_name(limits.align);
            let attrs: &[(&str, &str)] = if limits.align == Side::Center {
                &[]
            } else {
                &[("align", align)]
            };
            attached(
                out,
                &limits.base,
                limits.under.as_ref(),
                limits.over.as_ref(),
                true,
                attrs,
                report,
                path,
            );
        }
        Node::Big(big) => {
            attached(
                out,
                &big.base,
                big.sub.as_ref(),
                big.sup.as_ref(),
                big.limits,
                &[],
                report,
                path,
            );
        }
        Node::Fence(fence) => {
            if fence.align != FenceAlign::Axis {
                report.lose(
                    path.to_string(),
                    "Fence.align",
                    format!(
                        "MathML has no fence alignment, so {:?} is not written",
                        fence.align
                    ),
                );
            }
            let (open_character, close_character) = delim_chars(fence.open, fence.close);
            let open_text = open_character.map(String::from).unwrap_or_default();
            let close_text = close_character.map(String::from).unwrap_or_default();
            open(
                out,
                "m:mfenced",
                &[("open", &open_text), ("close", &close_text)],
            );
            node(out, &fence.body, report, &path.child(0));
            close(out, "m:mfenced");
        }
        Node::Matrix(matrix) => matrix_node(out, matrix, report, path),
        Node::Accent(accent) => {
            let (name, flag) = if accent.under {
                ("m:munder", "accentunder")
            } else {
                ("m:mover", "accent")
            };
            open(out, name, &[(flag, "true")]);
            node(out, &accent.base, report, &path.child(0));
            character_node(
                out,
                &Char::new(accent_char(accent.kind), Class::Ord, Font::Upright),
            );
            close(out, name);
        }
        Node::Styled(styled) => styled_node(out, styled, report, path),
        Node::Align => out.push_str("<m:malignmark/>"),
        // The model keeps markup it could not read in an error node; a MathML reader can show it.
        Node::Error(reason) => {
            open(out, "m:merror", &[]);
            out.push_str(&quick_xml::escape::escape(reason.as_str()));
            close(out, "m:merror");
        }
        // A node variant a later version adds has no MathML spelling, so it is recorded and
        // left out rather than written as some other node.
        _ => report.lose(
            path.to_string(),
            "node",
            "a node variant this version does not know has no MathML spelling",
        ),
    }
}

/// Writes a base with an over/under or sub/sup pair.
///
/// The element name records which of the two slots are filled, and a missing slot the element
/// still takes is written as an empty row, which reads back as absent.
// The arguments are the output, the two slots, the element name inputs, the loss report and the
// tree path; grouping them into a struct would only hide the recursive thread they carry.
#[allow(clippy::too_many_arguments)]
fn attached(
    out: &mut String,
    base: &Node,
    lower: Option<&Node>,
    upper: Option<&Node>,
    limits: bool,
    attrs: &[(&str, &str)],
    report: &mut Report,
    path: &Path,
) {
    let name = match (lower, upper) {
        (Some(_), Some(_)) if limits => "m:munderover",
        (None, Some(_)) if limits => "m:mover",
        (_, _) if limits => "m:munder",
        (Some(_), Some(_)) => "m:msubsup",
        (None, Some(_)) => "m:msup",
        _ => "m:msub",
    };
    open(out, name, attrs);
    node(out, base, report, &path.child(0));
    if !matches!(name, "m:msup" | "m:mover") {
        match lower {
            Some(lower) => node(out, lower, report, &path.child(1)),
            None => out.push_str("<m:mrow/>"),
        }
    }
    if !matches!(name, "m:msub" | "m:munder") {
        match upper {
            Some(upper) => node(out, upper, report, &path.child(2)),
            None => out.push_str("<m:mrow/>"),
        }
    }
    close(out, name);
}

/// Writes a character, choosing the token element MathML renders it as.
fn character_node(out: &mut String, character: &Char) {
    let name = if character.class == Class::Ord && character.ch.is_alphabetic() {
        "m:mi"
    } else if character.class == Class::Ord && character.ch.is_numeric() {
        "m:mn"
    } else {
        "m:mo"
    };
    let mut marker_tokens: Vec<&str> = Vec::new();
    if let Some(marker) = font_marker(character.font) {
        marker_tokens.push(marker);
    }
    if character.class != class_of(character.ch) {
        marker_tokens.push(class_marker(character.class));
    }
    let markers = marker_tokens.join(" ");
    let default = if name == "m:mi" {
        Font::Italic
    } else {
        Font::Upright
    };
    let mut attrs: Vec<(&str, &str)> = Vec::new();
    if character.font != default {
        if let Some(variant) = variant_of(character.font) {
            attrs.push(("mathvariant", variant));
        }
    }
    if name == "m:mo" && matches!(character.class, Class::Open | Class::Close) {
        attrs.push(("fence", "true"));
    }
    if !markers.is_empty() {
        attrs.push(("class", markers.as_str()));
    }
    open(out, name, &attrs);
    let mut buffer = [0u8; 4];
    let encoded = character.ch.encode_utf8(&mut buffer);
    out.push_str(&quick_xml::escape::escape(&*encoded));
    close(out, name);
}

/// Writes literal text in a token element.
fn text_node(out: &mut String, name: &str, text: &str, font: Font) {
    let mut marker_tokens: Vec<&str> = Vec::new();
    if let Some(marker) = font_marker(font) {
        marker_tokens.push(marker);
    }
    let markers = marker_tokens.join(" ");
    let mut attrs: Vec<(&str, &str)> = Vec::new();
    if font != Font::Upright {
        if let Some(variant) = variant_of(font) {
            attrs.push(("mathvariant", variant));
        }
    }
    if !markers.is_empty() {
        attrs.push(("class", markers.as_str()));
    }
    open(out, name, &attrs);
    out.push_str(&quick_xml::escape::escape(text));
    close(out, name);
}

/// Writes a table, wrapped in delimiters when it has them.
fn matrix_node(out: &mut String, matrix: &Matrix, report: &mut Report, path: &Path) {
    if matrix.line_spacings.iter().any(Option::is_some) {
        report.lose(
            path.to_string(),
            "Matrix.line_spacings",
            "MathML has no explicit baseline-to-baseline distance between rows",
        );
    }
    if matrix.cell_align != VerticalAlign::Center {
        report.lose(
            path.to_string(),
            "Matrix.cell_align",
            "MathML has no cell alignment within a row, so the cells stay centred",
        );
    }
    let fenced = matrix.delims.is_some();
    if let Some((open_delim, close_delim)) = matrix.delims {
        let (open_character, close_character) = delim_chars(open_delim, close_delim);
        let open_text = open_character.map(String::from).unwrap_or_default();
        let close_text = close_character.map(String::from).unwrap_or_default();
        open(
            out,
            "m:mfenced",
            &[("open", &open_text), ("close", &close_text)],
        );
    }
    let columns = if matrix.columns.is_empty() {
        if matrix.align == Side::Center {
            String::new()
        } else {
            side_name(matrix.align).to_owned()
        }
    } else {
        matrix
            .columns
            .iter()
            .map(|side| side_name(*side))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let kind = kind_marker(matrix.kind);
    let rowlines = line_list(&matrix.row_lines, matrix.row_count());
    let columnlines = line_list(&matrix.col_lines, matrix.col_count());
    let mut attrs: Vec<(&str, &str)> = Vec::new();
    if !columns.is_empty() {
        attrs.push(("columnalign", columns.as_str()));
    }
    if let Some(rowlines) = rowlines.as_deref() {
        attrs.push(("rowlines", rowlines));
    }
    if let Some(columnlines) = columnlines.as_deref() {
        attrs.push(("columnlines", columnlines));
    }
    attrs.push(("align", table_align_name(matrix.stack_align)));
    if let Some(marker) = kind {
        attrs.push(("class", marker));
    }
    if matrix.rows.is_empty() {
        empty_element(out, "m:mtable", &attrs);
    } else {
        open(out, "m:mtable", &attrs);
        let mut slot = 0;
        for row in &matrix.rows {
            if row.is_empty() {
                out.push_str("<m:mtr/>");
                continue;
            }
            open(out, "m:mtr", &[]);
            for cell in row {
                open(out, "m:mtd", &[]);
                node(out, cell, report, &path.child(slot));
                slot += 1;
                close(out, "m:mtd");
            }
            close(out, "m:mtr");
        }
        close(out, "m:mtable");
    }
    if fenced {
        close(out, "m:mfenced");
    }
}

/// Writes a style, font or class wrapper.
fn styled_node(out: &mut String, styled: &Styled, report: &mut Report, path: &Path) {
    if styled.size.is_some() {
        report.lose(
            path.to_string(),
            "Styled.size",
            "MathML keeps no size adjustment on a subtree",
        );
    }
    if styled.nudge.is_some() {
        report.lose(
            path.to_string(),
            "Styled.nudge",
            "MathML has no positional offset on a subtree",
        );
    }
    if matches!(
        styled.style,
        Some(MathStyle::Symbol | MathStyle::SubSymbol | MathStyle::User1 | MathStyle::User2)
    ) {
        report.lose(
            path.to_string(),
            "Styled.style",
            "MathML has no spelling for a symbol or user size class, so the subtree writes at full size",
        );
    }
    if styled
        .font
        .is_some_and(|font| font_marker(font).is_none() && variant_of(font).is_none())
    {
        report.lose(
            path.to_string(),
            "Styled.font",
            "MathML has no mathvariant or marker for this face, so the subtree keeps the inherited face",
        );
    }
    let mut marker_tokens: Vec<&str> = Vec::new();
    if let Some(marker) = styled.font.and_then(font_marker) {
        marker_tokens.push(marker);
    }
    if let Some(class) = styled.class {
        marker_tokens.push(class_marker(class));
    }
    let markers = marker_tokens.join(" ");
    let mut attrs: Vec<(&str, &str)> = Vec::new();
    match styled.style {
        Some(MathStyle::Full) => {
            attrs.push(("scriptlevel", "0"));
            attrs.push(("displaystyle", "true"));
        }
        Some(MathStyle::Text) => {
            attrs.push(("scriptlevel", "0"));
            attrs.push(("displaystyle", "false"));
        }
        Some(MathStyle::Script) => attrs.push(("scriptlevel", "1")),
        Some(MathStyle::ScriptScript) => attrs.push(("scriptlevel", "2")),
        // Sizes MathML cannot spell, and sizes recorded in points, write at full size.
        Some(MathStyle::Symbol | MathStyle::SubSymbol | MathStyle::User1 | MathStyle::User2)
        | None => {}
        // A size class a later version adds writes at full size.
        Some(_) => {}
    }
    if let Some(variant) = styled.font.and_then(variant_of) {
        attrs.push(("mathvariant", variant));
    }
    if !markers.is_empty() {
        attrs.push(("class", markers.as_str()));
    }
    open(out, "m:mstyle", &attrs);
    node(out, &styled.body, report, &path.child(0));
    close(out, "m:mstyle");
}

/// The `rowlines` or `columnlines` value of a table, when it draws any line.
///
/// The list names one style per boundary, the outer edges included, so a table this crate writes
/// reads back with the same per-boundary styles.
fn line_list(lines: &[LineStyle], count: usize) -> Option<String> {
    let names: Vec<&str> = (0..=count)
        .map(|index| line_name(lines.get(index).copied().unwrap_or_default()))
        .collect();
    if names.iter().all(|name| *name == "none") {
        None
    } else {
        Some(names.join(" "))
    }
}

/// Writes an opening tag.
fn open(out: &mut String, name: &str, attrs: &[(&str, &str)]) {
    out.push('<');
    out.push_str(name);
    for (key, value) in attrs {
        attribute(out, key, value);
    }
    out.push('>');
}

/// Writes a self-closing tag.
fn empty_element(out: &mut String, name: &str, attrs: &[(&str, &str)]) {
    out.push('<');
    out.push_str(name);
    for (key, value) in attrs {
        attribute(out, key, value);
    }
    out.push_str("/>");
}

/// Writes a closing tag.
fn close(out: &mut String, name: &str) {
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}

/// Writes one attribute with an escaped value.
fn attribute(out: &mut String, key: &str, value: &str) {
    out.push(' ');
    out.push_str(key);
    out.push_str("=\"");
    out.push_str(&quick_xml::escape::escape(value));
    out.push('"');
}
