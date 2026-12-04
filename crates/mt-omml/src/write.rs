//! Writing Office Math from the equation tree.

use crate::{
    NAMESPACE, accent_char, base_jc_name, delim_chars, font_properties, is_group_character,
    side_name, space_text,
};
use mt_core::{
    Accent, AccentKind, Class, Delim, FenceAlign, Font, FracKind, LineStyle, Math, MathStyle,
    Matrix, MatrixKind, Node, Path, Report, Scripts, Styled, VerticalAlign, Written,
};
use quick_xml::escape::escape;

/// Writes an `<m:oMath>` fragment with the namespace declared, ready to paste into a paragraph.
///
/// The report names what Office Math cannot carry, such as a wrapper's size or face, a table's
/// partition lines or a positional offset.
pub fn write(math: &Math) -> Written<String> {
    let mut out = String::new();
    let mut report = Report::new();
    if math.style != MathStyle::Full {
        report.lose(
            Path::root().to_string(),
            "Math.style",
            "Office Math has no equation size class, so the preset is not written",
        );
    }
    out.push_str("<m:oMath xmlns:m=\"");
    out.push_str(NAMESPACE);
    out.push_str("\">");
    items(&mut out, &math.body, &mut report, &Path::root());
    out.push_str("</m:oMath>");
    Written::new(out, report)
}

/// Writes an `<m:oMathPara>` fragment, the display form of an equation.
///
/// `align` is the paragraph justification (`center`, `centerGroup`, `left` or `right`); anything
/// else, including `None`, is written as centred.
pub fn write_paragraph(math: &Math, align: Option<&str>) -> Written<String> {
    let mut out = String::new();
    let mut report = Report::new();
    if math.style != MathStyle::Full {
        report.lose(
            Path::root().to_string(),
            "Math.style",
            "Office Math has no equation size class, so the preset is not written",
        );
    }
    out.push_str("<m:oMathPara xmlns:m=\"");
    out.push_str(NAMESPACE);
    out.push_str("\">");
    if let Some(align) = align {
        out.push_str("<m:oMathParaPr>");
        valued(&mut out, "m:jc", justification(align));
        out.push_str("</m:oMathParaPr>");
    }
    out.push_str("<m:oMath>");
    items(&mut out, &math.body, &mut report, &Path::root());
    out.push_str("</m:oMath></m:oMathPara>");
    Written::new(out, report)
}

/// The justification Office Math knows, falling back to centred.
fn justification(align: &str) -> &'static str {
    match align {
        "left" => "left",
        "right" => "right",
        "centerGroup" => "centerGroup",
        _ => "center",
    }
}

/// Writes a node as a sequence of items, which is how Office Math spells a row.
fn items(out: &mut String, node: &Node, report: &mut Report, path: &Path) {
    match node {
        Node::Row(row) => {
            for (index, entry) in row.iter().enumerate() {
                item(out, entry, report, &path.child(index));
            }
        }
        other => item(out, other, report, path),
    }
}

/// Writes one item.
fn item(out: &mut String, node: &Node, report: &mut Report, path: &Path) {
    match node {
        Node::Row(row) => {
            for (index, entry) in row.iter().enumerate() {
                item(out, entry, report, &path.child(index));
            }
        }
        Node::Char(character) => {
            let mut buffer = [0u8; 4];
            run(
                out,
                character.ch.encode_utf8(&mut buffer),
                character.font,
                false,
            );
        }
        Node::Text(text) => run(out, &text.text, text.font, true),
        Node::Space(space) => {
            out.push_str("<m:r>");
            text_element(out, space_text(*space));
            out.push_str("</m:r>");
        }
        Node::Frac(fraction) => {
            if fraction.small {
                report.lose(
                    path.to_string(),
                    "Frac.small",
                    "OMML has no fraction size preset flag, so the smaller size is not written",
                );
            }
            out.push_str("<m:f>");
            let rule = match fraction.kind {
                FracKind::Bar => None,
                FracKind::Slash => Some("skw"),
                FracKind::NoBar => Some("noBar"),
                FracKind::Linear => Some("lin"),
            };
            if let Some(rule) = rule {
                out.push_str("<m:fPr>");
                valued(out, "m:type", rule);
                out.push_str("</m:fPr>");
            }
            argument(out, "m:num", &fraction.num, report, &path.child(0));
            argument(out, "m:den", &fraction.den, report, &path.child(1));
            out.push_str("</m:f>");
        }
        Node::Sqrt(radical) => {
            out.push_str("<m:rad><m:radPr>");
            valued(
                out,
                "m:degHide",
                if radical.index.is_some() { "0" } else { "1" },
            );
            out.push_str("</m:radPr>");
            // `m:deg` is a required child of `m:rad` (ECMA-376 Part 4, 7.1.2.88: the element has
            // no `minOccurs="0"`, and 7.1.2.27 says every rad has a deg, hidden or not), so the
            // element is written empty when the degree is hidden. Readers that take the children
            // by position (LibreOffice's importer) read `m:e` as the degree when it is missing,
            // and the radicand is lost.
            let radicand_path = if radical.index.is_some() {
                path.child(1)
            } else {
                path.child(0)
            };
            match &radical.index {
                Some(index) => argument_or_empty(out, "m:deg", Some(index), report, &path.child(0)),
                None => argument_or_empty(out, "m:deg", None, report, &path.child(0)),
            }
            argument(out, "m:e", &radical.radicand, report, &radicand_path);
            out.push_str("</m:rad>");
        }
        Node::Scripts(scripts) => scripts_element(out, scripts, report, path),
        Node::Limits(limits) => limits_element(
            out,
            &limits.base,
            limits.under.as_ref(),
            limits.over.as_ref(),
            report,
            path,
        ),
        Node::Big(big) => match &big.base {
            // A character base is the n-ary operator itself.
            Node::Char(character) => {
                let mut buffer = [0u8; 4];
                let operator = character.ch.encode_utf8(&mut buffer);
                out.push_str("<m:nary><m:naryPr>");
                valued(out, "m:chr", operator);
                if big.limits {
                    valued(out, "m:limLoc", "undOvr");
                }
                out.push_str("</m:naryPr>");
                argument_or_empty(out, "m:sub", big.sub.as_ref(), report, &path.child(1));
                argument_or_empty(out, "m:sup", big.sup.as_ref(), report, &path.child(2));
                argument_or_empty(out, "m:e", None, report, &path.child(0));
                out.push_str("</m:nary>");
            }
            // Any other base cannot be an `m:chr`; write it as ordinary attached material.
            other => {
                if big.limits {
                    limits_element(out, other, big.sub.as_ref(), big.sup.as_ref(), report, path);
                } else {
                    scripts_element(
                        out,
                        &Scripts {
                            base: other.clone(),
                            sub: big.sub.clone(),
                            sup: big.sup.clone(),
                            precedes: false,
                        },
                        report,
                        path,
                    );
                }
            }
        },
        Node::Fence(fence) => {
            if fence.align != FenceAlign::Axis {
                report.lose(
                    path.to_string(),
                    "Fence.align",
                    format!(
                        "Office Math has no fence alignment, so {:?} is not written",
                        fence.align
                    ),
                );
            }
            delimiter_element(out, fence.open, fence.close, &fence.body, report, path);
        }
        Node::Matrix(matrix) => matrix_element(out, matrix, report, path),
        Node::Accent(accent) => accent_element(out, accent, report, path),
        // Office Math has no labeled arrow element. The arrow becomes a relation character and
        // the labels become over/under material around it.
        Node::LabeledArrow(arrow) => {
            let base = Node::row([Node::symbol(
                arrow.arrow.glyph().unwrap_or('\u{2192}'),
                Class::Rel,
            )]);
            // The arrow's slots are the over material first when there is one, then the under
            // material, matching `LabeledArrow::slot`.
            let over_path = path.child(0);
            let under_path = if arrow.over.is_some() {
                path.child(1)
            } else {
                path.child(0)
            };
            limits_element_at(
                out,
                &base,
                arrow.under.as_ref(),
                arrow.over.as_ref(),
                report,
                &path.child(0),
                &under_path,
                &over_path,
            );
        }
        Node::Styled(styled) => styled_element(out, styled, report, path),
        Node::Align => out.push_str("<m:r><m:rPr><m:aln m:val=\"1\"/></m:rPr><m:t></m:t></m:r>"),
        // Office Math has no error element, so the text is written literally.
        Node::Error(reason) => run(out, reason, Font::Upright, true),
        // A node variant a later version adds has no Office Math element, so it is recorded and
        // left out rather than written as some other node.
        _ => report.lose(
            path.to_string(),
            "node",
            "a node variant this version does not know has no Office Math spelling",
        ),
    }
}

/// Writes a run: a character or literal text with the face it is set in.
fn run(out: &mut String, text: &str, font: Font, normal: bool) {
    out.push_str("<m:r>");
    if normal || font != Font::Italic {
        let (script, style) = font_properties(font);
        out.push_str("<m:rPr>");
        if normal {
            valued(out, "m:nor", "1");
        }
        if script != "roman" {
            valued(out, "m:scr", script);
        }
        valued(out, "m:sty", style);
        out.push_str("</m:rPr>");
    }
    text_element(out, text);
    out.push_str("</m:r>");
}

/// Writes attached scripts, choosing the element that records which slots are filled.
fn scripts_element(out: &mut String, scripts: &Scripts, report: &mut Report, path: &Path) {
    let name = if scripts.precedes {
        "m:sPre"
    } else {
        match (&scripts.sub, &scripts.sup) {
            (Some(_), Some(_)) => "m:sSubSup",
            (None, Some(_)) => "m:sSup",
            _ => "m:sSub",
        }
    };
    out.push('<');
    out.push_str(name);
    out.push('>');
    if scripts.precedes {
        // `m:sPre` lists the scripts before the base.
        argument_or_empty(out, "m:sub", scripts.sub.as_ref(), report, &path.child(1));
        argument_or_empty(out, "m:sup", scripts.sup.as_ref(), report, &path.child(2));
        argument(out, "m:e", &scripts.base, report, &path.child(0));
    } else {
        argument(out, "m:e", &scripts.base, report, &path.child(0));
        if name != "m:sSup" {
            argument_or_empty(out, "m:sub", scripts.sub.as_ref(), report, &path.child(1));
        }
        if name != "m:sSub" {
            argument_or_empty(out, "m:sup", scripts.sup.as_ref(), report, &path.child(2));
        }
    }
    close(out, name);
}

/// Writes over/under material, nesting `m:limUpp` inside `m:limLow` when both sides are filled.
fn limits_element(
    out: &mut String,
    base: &Node,
    under: Option<&Node>,
    over: Option<&Node>,
    report: &mut Report,
    path: &Path,
) {
    limits_element_at(
        out,
        base,
        under,
        over,
        report,
        &path.child(0),
        &path.child(1),
        &path.child(2),
    );
}

/// Writes over/under material at explicit slot paths, for a construct whose slots do not follow
/// the base, under, over order.
// The arguments are the output, the material, the loss report and the three slot paths; grouping
// them into a struct would only hide the recursive thread they carry.
#[allow(clippy::too_many_arguments)]
fn limits_element_at(
    out: &mut String,
    base: &Node,
    under: Option<&Node>,
    over: Option<&Node>,
    report: &mut Report,
    base_path: &Path,
    under_path: &Path,
    over_path: &Path,
) {
    match (under, over) {
        (Some(under), Some(over)) => {
            out.push_str("<m:limLow><m:e><m:limUpp>");
            argument(out, "m:e", base, report, base_path);
            argument(out, "m:lim", over, report, over_path);
            out.push_str("</m:limUpp></m:e>");
            argument(out, "m:lim", under, report, under_path);
            out.push_str("</m:limLow>");
        }
        (Some(under), None) => {
            out.push_str("<m:limLow>");
            argument(out, "m:e", base, report, base_path);
            argument(out, "m:lim", under, report, under_path);
            out.push_str("</m:limLow>");
        }
        (None, Some(over)) => {
            out.push_str("<m:limUpp>");
            argument(out, "m:e", base, report, base_path);
            argument(out, "m:lim", over, report, over_path);
            out.push_str("</m:limUpp>");
        }
        (None, None) => {
            out.push_str("<m:limLow>");
            argument(out, "m:e", base, report, base_path);
            out.push_str("<m:lim/>");
            out.push_str("</m:limLow>");
        }
    }
}

/// Writes delimiters around a body.
fn delimiter_element(
    out: &mut String,
    open: Delim,
    close: Delim,
    body: &Node,
    report: &mut Report,
    path: &Path,
) {
    let (open_character, close_character) = delim_chars(open, close);
    out.push_str("<m:d><m:dPr>");
    valued(
        out,
        "m:begChr",
        &open_character.map(String::from).unwrap_or_default(),
    );
    valued(
        out,
        "m:endChr",
        &close_character.map(String::from).unwrap_or_default(),
    );
    out.push_str("</m:dPr>");
    argument(out, "m:e", body, report, &path.child(0));
    out.push_str("</m:d>");
}

/// Record the table properties Office Math cannot express.
fn report_matrix_losses(matrix: &Matrix, report: &mut Report, path: &Path) {
    let mut lose = |field: &'static str, detail: &str| report.lose(path.to_string(), field, detail);
    if matrix.row_lines.iter().any(|line| *line != LineStyle::None) {
        lose(
            "Matrix.row_lines",
            "Office Math has no partition rules between table rows",
        );
    }
    if matrix.col_lines.iter().any(|line| *line != LineStyle::None) {
        lose(
            "Matrix.col_lines",
            "Office Math has no partition rules between table columns",
        );
    }
    if matrix.line_spacings.iter().any(Option::is_some) {
        lose(
            "Matrix.line_spacings",
            "Office Math has no explicit baseline-to-baseline distance between rows",
        );
    }
    if matrix.cell_align != VerticalAlign::Center {
        lose(
            "Matrix.cell_align",
            "Office Math has no cell alignment within a row",
        );
    }
}

/// Writes a table, with delimiters around it when it has them.
fn matrix_element(out: &mut String, matrix: &Matrix, report: &mut Report, path: &Path) {
    report_matrix_losses(matrix, report, path);
    let fenced = matrix.delims.is_some();
    if let Some((open, close)) = matrix.delims {
        let (open_character, close_character) = delim_chars(open, close);
        out.push_str("<m:d><m:dPr>");
        valued(
            out,
            "m:begChr",
            &open_character.map(String::from).unwrap_or_default(),
        );
        valued(
            out,
            "m:endChr",
            &close_character.map(String::from).unwrap_or_default(),
        );
        out.push_str("</m:dPr><m:e>");
    }
    let mut slot = 0;
    // Stacked one-column material is an equation array; everything else is a matrix.
    if matrix.kind == MatrixKind::Aligned && matrix.col_count() <= 1 && !matrix.rows.is_empty() {
        out.push_str("<m:eqArr>");
        for row in &matrix.rows {
            out.push_str("<m:e>");
            for cell in row {
                items(out, cell, report, &path.child(slot));
                slot += 1;
            }
            out.push_str("</m:e>");
        }
        out.push_str("</m:eqArr>");
    } else {
        out.push_str("<m:m><m:mPr>");
        valued(out, "m:baseJc", base_jc_name(matrix.stack_align));
        let columns = matrix.col_count();
        if columns > 0 {
            out.push_str("<m:mcs>");
            for column in 0..columns {
                let side = matrix.columns.get(column).copied().unwrap_or(matrix.align);
                out.push_str("<m:mc><m:mcPr>");
                valued(out, "m:count", "1");
                valued(out, "m:mcJc", side_name(side));
                out.push_str("</m:mcPr></m:mc>");
            }
            out.push_str("</m:mcs>");
        }
        out.push_str("</m:mPr>");
        for row in &matrix.rows {
            out.push_str("<m:mr>");
            // Office Math requires at least one cell per row.
            if row.is_empty() {
                out.push_str("<m:e/>");
            }
            for cell in row {
                argument(out, "m:e", cell, report, &path.child(slot));
                slot += 1;
            }
            out.push_str("</m:mr>");
        }
        out.push_str("</m:m>");
    }
    if fenced {
        out.push_str("</m:e></m:d>");
    }
}

/// Writes an accent as the element the shape calls for.
fn accent_element(out: &mut String, accent: &Accent, report: &mut Report, path: &Path) {
    let mut buffer = [0u8; 4];
    let mark = accent_char(accent.kind).encode_utf8(&mut buffer);
    let base_path = path.child(0);
    if accent.kind == AccentKind::Bar {
        out.push_str("<m:bar><m:barPr>");
        valued(out, "m:pos", if accent.under { "bot" } else { "top" });
        out.push_str("</m:barPr>");
        argument(out, "m:e", &accent.base, report, &base_path);
        out.push_str("</m:bar>");
    } else if is_group_character(accent.kind) || accent.under {
        // `m:acc` has no position attribute in the schema, so a mark below the base is written
        // as the character grouped under it, which `parse` reads back as the same accent.
        out.push_str("<m:groupChr><m:groupChrPr>");
        valued(out, "m:chr", mark);
        valued(out, "m:pos", if accent.under { "bot" } else { "top" });
        out.push_str("</m:groupChrPr>");
        argument(out, "m:e", &accent.base, report, &base_path);
        out.push_str("</m:groupChr>");
    } else {
        out.push_str("<m:acc><m:accPr>");
        valued(out, "m:chr", mark);
        out.push_str("</m:accPr>");
        argument(out, "m:e", &accent.base, report, &base_path);
        out.push_str("</m:acc>");
    }
}

/// Writes a wrapper: a border box only when the tree marks it as an inner atom.
///
/// Office Math records a face on each run, not on a wrapper, so a wrapper asking for the upright
/// face marks the variables it encloses. That is how `\mathrm` keeps its letters upright in Word.
fn styled_element(out: &mut String, styled: &Styled, report: &mut Report, path: &Path) {
    let bordered =
        styled.class == Some(Class::Inner) && styled.style.is_none() && styled.font.is_none();
    if styled.class.is_some() && !bordered {
        report.lose(
            path.to_string(),
            "Styled.class",
            "Office Math keeps only the inner class, as a border box",
        );
    }
    if styled.font.is_some_and(|font| font != Font::Upright) {
        report.lose(
            path.to_string(),
            "Styled.font",
            "Office Math has no face on a wrapper, so the subtree keeps the faces of its runs",
        );
    }
    if styled.style.is_some() {
        report.lose(
            path.to_string(),
            "Styled.style",
            "Office Math has no size class on a wrapper",
        );
    }
    if styled.size.is_some() {
        report.lose(
            path.to_string(),
            "Styled.size",
            "Office Math has no size adjustment on a wrapper",
        );
    }
    if styled.nudge.is_some() {
        report.lose(
            path.to_string(),
            "Styled.nudge",
            "Office Math has no positional offset on a wrapper",
        );
    }
    let name = if bordered { "m:borderBox" } else { "m:box" };
    out.push('<');
    out.push_str(name);
    out.push('>');
    let body_path = path.child(0);
    if styled.font == Some(Font::Upright) {
        let mut body = styled.body.clone();
        upright(&mut body);
        argument(out, "m:e", &body, report, &body_path);
    } else {
        argument(out, "m:e", &styled.body, report, &body_path);
    }
    close(out, name);
}

/// Marks the variables of a subtree upright, stopping at a wrapper that names its own face.
fn upright(node: &mut Node) {
    match node {
        Node::Char(character) => {
            if character.font == Font::Italic {
                character.font = Font::Upright;
            }
            return;
        }
        Node::Styled(styled) if styled.font.is_some() => return,
        _ => {}
    }
    for index in 0..node.slot_count() {
        if let Some(slot) = node.slot_mut(index) {
            upright(slot);
        }
    }
}

/// Writes one argument element around a node.
fn argument(out: &mut String, name: &str, node: &Node, report: &mut Report, path: &Path) {
    out.push('<');
    out.push_str(name);
    out.push('>');
    items(out, node, report, path);
    close(out, name);
}

/// Writes one argument element, empty when the slot is not filled.
fn argument_or_empty(
    out: &mut String,
    name: &str,
    node: Option<&Node>,
    report: &mut Report,
    path: &Path,
) {
    match node {
        Some(node) => argument(out, name, node, report, path),
        None => {
            out.push('<');
            out.push_str(name);
            out.push_str("/>");
        }
    }
}

/// Writes a text element, preserving leading and trailing whitespace.
fn text_element(out: &mut String, text: &str) {
    out.push_str("<m:t");
    if text.starts_with(char::is_whitespace) || text.ends_with(char::is_whitespace) {
        out.push_str(" xml:space=\"preserve\"");
    }
    out.push('>');
    out.push_str(&escape(valid_xml(text)));
    out.push_str("</m:t>");
}

/// Writes an element whose only content is a `m:val` attribute.
fn valued(out: &mut String, name: &str, value: &str) {
    out.push('<');
    out.push_str(name);
    out.push_str(" m:val=\"");
    out.push_str(&escape(valid_xml(value)));
    out.push_str("\"/>");
}

/// Drops the characters XML 1.0 forbids, keeping tab, line feed and carriage return.
///
/// MTEF carries characters as raw bytes, so a record can hold a control character such as
/// `U+0001`; written through it would make the XML ill-formed.
fn valid_xml(text: &str) -> String {
    text.chars()
        .filter(|ch| match ch {
            '\u{0009}' | '\u{000A}' | '\u{000D}' => true,
            ch if (*ch as u32) < 0x20 => false,
            ch => matches!(ch, '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'),
        })
        .collect()
}

/// Writes a closing tag.
fn close(out: &mut String, name: &str) {
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}
