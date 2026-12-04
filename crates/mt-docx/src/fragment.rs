//! The markup this crate writes into a document: replacement items and inserted fragments.
//!
//! Every fragment is namespace-complete on its own root, so it can be spliced into any
//! `word/document.xml` no matter which prefixes the document happens to bind.

use mt_core::Math;

use crate::content_types::escape_into;
use crate::model::{RunStyle, VertAlign};

/// The WordprocessingML namespace.
pub(crate) const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
/// The office-document relationship namespace, the one `r:id` lives in.
pub(crate) const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// The Microsoft Office namespace `o:OLEObject` lives in.
pub(crate) const O: &str = "urn:schemas-microsoft-com:office:office";
/// The VML namespace the cached view of an embedded object lives in.
pub(crate) const V: &str = "urn:schemas-microsoft-com:vml";
/// The WordprocessingML drawing placement namespace.
pub(crate) const WP: &str =
    "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
/// The DrawingML main namespace.
pub(crate) const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
/// The DrawingML picture namespace.
pub(crate) const PIC: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
/// English Metric Units per half-point, the unit `w:position` takes.
const EMU_PER_HALF_POINT: u32 = 6350;

/// A run of text, optionally styled, replacing or following an item.
pub(crate) fn text_run(text: &str, style: &RunStyle) -> String {
    let mut out = String::from("<w:r xmlns:w=\"");
    out.push_str(W);
    out.push_str("\">");
    run_properties(&mut out, style);
    out.push_str("<w:t xml:space=\"preserve\">");
    escape_into(&mut out, text);
    out.push_str("</w:t></w:r>");
    out
}

/// The `w:rPr` of a generated run, only the parts that are set.
fn run_properties(out: &mut String, style: &RunStyle) {
    if style == &RunStyle::default() {
        return;
    }
    out.push_str("<w:rPr>");
    let toggles = [(style.bold, "b"), (style.italic, "i")];
    for (setting, name) in toggles {
        match setting {
            Some(true) => {
                out.push_str("<w:");
                out.push_str(name);
                out.push_str("/><w:");
                out.push_str(name);
                out.push_str("Cs/>");
            }
            Some(false) => {
                out.push_str("<w:");
                out.push_str(name);
                out.push_str(" w:val=\"0\"/><w:");
                out.push_str(name);
                out.push_str("Cs w:val=\"0\"/>");
            }
            None => {}
        }
    }
    if let Some(size) = style.size_half_points {
        out.push_str("<w:sz w:val=\"");
        out.push_str(&size.to_string());
        out.push_str("\"/><w:szCs w:val=\"");
        out.push_str(&size.to_string());
        out.push_str("\"/>");
    }
    if let Some(alignment) = style.vert_align {
        out.push_str("<w:vertAlign w:val=\"");
        out.push_str(match alignment {
            VertAlign::Superscript => "superscript",
            VertAlign::Subscript => "subscript",
        });
        out.push_str("\"/>");
    }
    out.push_str("</w:rPr>");
}

/// An Office Math formula, inline or displayed, straight from `mt-omml`.
pub(crate) fn o_math(math: &Math, display: bool) -> mt_core::Written<String> {
    if display {
        mt_omml::write_paragraph(math, None)
    } else {
        mt_omml::write(math)
    }
}

/// An inline picture. `extent` is the size in English Metric Units (914400 per inch);
/// `baseline_emu` is the distance from the picture's bottom edge up to the equation's baseline,
/// written as a lowering so the host puts that baseline on the text baseline; `doc_pr_id` must be
/// unique among the drawings of the document.
pub(crate) fn image_run(
    rel_id: &str,
    name: &str,
    extent: (u32, u32),
    baseline_emu: u32,
    doc_pr_id: u32,
) -> String {
    let (cx, cy) = extent;
    let mut out = String::from("<w:r xmlns:w=\"");
    out.push_str(W);
    out.push_str("\" xmlns:r=\"");
    out.push_str(R);
    out.push_str("\">");
    position(&mut out, lowering_half_points(baseline_emu));
    out.push_str("<w:drawing><wp:inline xmlns:wp=\"");
    out.push_str(WP);
    out.push_str("\" distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">");
    out.push_str("<wp:extent cx=\"");
    out.push_str(&cx.to_string());
    out.push_str("\" cy=\"");
    out.push_str(&cy.to_string());
    out.push_str("\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>");
    out.push_str("<wp:docPr id=\"");
    out.push_str(&doc_pr_id.to_string());
    out.push_str("\" name=\"");
    escape_into(&mut out, name);
    out.push_str("\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a=\"");
    out.push_str(A);
    out.push_str("\" noChangeAspect=\"1\"/></wp:cNvGraphicFramePr>");
    out.push_str("<a:graphic xmlns:a=\"");
    out.push_str(A);
    out.push_str(
        "\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">",
    );
    out.push_str("<pic:pic xmlns:pic=\"");
    out.push_str(PIC);
    out.push_str("\"><pic:nvPicPr><pic:cNvPr id=\"");
    out.push_str(&doc_pr_id.to_string());
    out.push_str("\" name=\"");
    escape_into(&mut out, name);
    out.push_str("\"/><pic:cNvPicPr/></pic:nvPicPr>");
    out.push_str("<pic:blipFill><a:blip r:embed=\"");
    escape_into(&mut out, rel_id);
    out.push_str("\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>");
    out.push_str("<pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"");
    out.push_str(&cx.to_string());
    out.push_str("\" cy=\"");
    out.push_str(&cy.to_string());
    out.push_str("\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>");
    out.push_str("</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>");
    out
}

/// The shape type every object preview points at by `type="#_x0000_t75"`. Word writes one per
/// document, beside a preview that needs it; the shapes bind to it by id, so where among them it
/// sits does not matter. It declares the namespaces its own name and attributes use, because a
/// main part without a VML declaration at the root leaves them unbound to a sibling shape.
pub(crate) fn shape_type() -> String {
    format!(
        concat!(
            "<v:shapetype xmlns:v=\"{vml}\" xmlns:o=\"{office}\" id=\"_x0000_t75\" coordsize=\"21600,21600\" o:spt=\"75\" o:preferrelative=\"t\" ",
            "path=\"m@4@5l@4@11@9@11@9@5xe\" filled=\"f\" stroked=\"f\">",
            "<v:stroke joinstyle=\"miter\"/><v:formulas>",
            "<v:f eqn=\"if lineDrawn pixelLineWidth 0\"/><v:f eqn=\"sum @0 1 0\"/>",
            "<v:f eqn=\"sum 0 0 @1\"/><v:f eqn=\"prod @2 1 2\"/>",
            "<v:f eqn=\"prod @3 21600 pixelWidth\"/><v:f eqn=\"prod @3 21600 pixelHeight\"/>",
            "<v:f eqn=\"sum @0 0 1\"/><v:f eqn=\"prod @6 1 2\"/>",
            "<v:f eqn=\"prod @7 21600 pixelWidth\"/><v:f eqn=\"sum @8 21600 0\"/>",
            "<v:f eqn=\"prod @7 21600 pixelHeight\"/><v:f eqn=\"sum @10 21600 0\"/>",
            "</v:formulas><v:path o:extrusionok=\"f\" gradientshapeok=\"t\" o:connecttype=\"rect\"/>",
            "<o:lock v:ext=\"edit\" aspectratio=\"t\"/></v:shapetype>",
        ),
        vml = V,
        office = O,
    )
}

/// The cached view of an embedded object: a VML shape around the preview picture, the shape
/// Word writes for `w:object` previews.
pub(crate) fn object_preview(rel_id: &str, extent_emu: (u32, u32), shape_id: &str) -> String {
    // The size in points, as VML style wants it (914400 EMU per inch, 72 points per inch).
    let width_pt = extent_emu.0 as f64 / 12700.0;
    let height_pt = extent_emu.1 as f64 / 12700.0;
    let mut out = String::from("<v:shape xmlns:v=\"");
    out.push_str(V);
    out.push_str("\" xmlns:o=\"");
    out.push_str(O);
    out.push_str("\" xmlns:r=\"");
    out.push_str(R);
    out.push_str("\" id=\"");
    escape_into(&mut out, shape_id);
    out.push_str("\" o:ole=\"\" type=\"#_x0000_t75\" style=\"width:");
    out.push_str(&format!("{width_pt:.1}pt;height:{height_pt:.1}pt"));
    out.push_str("\"><v:imagedata r:id=\"");
    escape_into(&mut out, rel_id);
    out.push_str("\" o:title=\"\"/></v:shape>");
    out
}

/// The half-points that lower a run by `baseline_emu`: `w:position` counts half-points of 6350
/// EMU and rounds to the nearest one, and a negative value lowers the run.
pub(crate) fn lowering_half_points(baseline_emu: u32) -> i32 {
    -(((baseline_emu + EMU_PER_HALF_POINT / 2) / EMU_PER_HALF_POINT) as i32)
}

/// The run properties that place a run vertically: `w:position` takes half-points (6350 EMU each)
/// and raises text for positive values. Nothing is written for zero.
fn position(out: &mut String, half_points: i32) {
    if half_points != 0 {
        out.push_str("<w:rPr><w:position w:val=\"");
        out.push_str(&half_points.to_string());
        out.push_str("\"/></w:rPr>");
    }
}

/// An embedded object run: the `w:object` markup with its OLE reference, its natural size, and
/// the original preview markup put back when there is some. `shape_id` names the preview shape,
/// written to bind `o:OLEObject` to it only when such a shape exists; `object_id` names the
/// object itself. `position_half_points` places the run vertically: a preview picture carries no
/// baseline of its own, so a new one is lowered by it, and an object that keeps its preview keeps
/// the placement its run already had.
pub(crate) fn object_run(
    data_rel_id: &str,
    prog_id: &str,
    preview: Option<&str>,
    shape_id: Option<&str>,
    object_id: &str,
    extent_twips: Option<(u32, u32)>,
    position_half_points: i32,
) -> String {
    let mut out = String::from("<w:r xmlns:w=\"");
    out.push_str(W);
    out.push_str("\">");
    position(&mut out, position_half_points);
    out.push_str("<w:object");
    if let Some((width, height)) = extent_twips {
        out.push_str(" w:dxaOrig=\"");
        out.push_str(&width.to_string());
        out.push_str("\" w:dyaOrig=\"");
        out.push_str(&height.to_string());
        out.push('"');
    }
    out.push('>');
    if let Some(preview) = preview {
        out.push_str(preview);
    }
    out.push_str("<o:OLEObject xmlns:o=\"");
    out.push_str(O);
    out.push_str("\" xmlns:r=\"");
    out.push_str(R);
    out.push_str("\" Type=\"Embed\" ProgID=\"");
    escape_into(&mut out, prog_id);
    out.push('"');
    if let Some(shape_id) = shape_id {
        out.push_str(" ShapeID=\"");
        escape_into(&mut out, shape_id);
        out.push('"');
    }
    out.push_str(" DrawAspect=\"Content\" ObjectID=\"");
    escape_into(&mut out, object_id);
    out.push_str("\" r:id=\"");
    escape_into(&mut out, data_rel_id);
    out.push_str("\"/></w:object></w:r>");
    out
}

/// A whole paragraph holding nothing but the given run-level fragment, for body-level insertion.
pub(crate) fn paragraph(run_xml: &str) -> String {
    let mut out = String::from("<w:p xmlns:w=\"");
    out.push_str(W);
    out.push_str("\">");
    out.push_str(run_xml);
    out.push_str("</w:p>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_runs_carry_their_style() {
        assert!(text_run("a<b", &RunStyle::default()).contains("a&lt;b"));
        let styled = RunStyle {
            bold: Some(true),
            italic: None,
            vert_align: Some(VertAlign::Superscript),
            size_half_points: Some(24),
        };
        let xml = text_run("x", &styled);
        assert!(xml.contains("<w:b/>"));
        assert!(xml.contains("<w:sz w:val=\"24\"/>"));
        assert!(xml.contains("superscript"));
    }

    #[test]
    fn object_runs_reference_their_part() {
        let xml = object_run(
            "rId5",
            "Equation.3",
            None,
            Some("_mt_shape_7"),
            "_mt_object_7",
            Some((1800, 800)),
            0,
        );
        assert!(xml.contains("ProgID=\"Equation.3\""));
        assert!(xml.contains("r:id=\"rId5\""));
        assert!(xml.contains("ShapeID=\"_mt_shape_7\""));
        assert!(xml.contains("ObjectID=\"_mt_object_7\""));
        assert!(xml.contains("w:dxaOrig=\"1800\""));
        assert!(xml.contains("w:dyaOrig=\"800\""));
        // A run with no placement carries no properties at all.
        assert!(xml.contains("<w:r xmlns:w=\""), "{xml}");
        assert!(!xml.contains("<w:rPr>"), "{xml}");
    }

    #[test]
    fn object_runs_keep_the_placement_they_are_given() {
        // -7 is 3.6 pt in the half-points `w:position` takes, and the object follows the lowering.
        let lowered = object_run("rId5", "Equation.3", None, None, "_mt_object_7", None, -7);
        assert!(
            lowered.contains("<w:rPr><w:position w:val=\"-7\"/></w:rPr><w:object"),
            "{lowered}"
        );
        // A placement read back from an earlier run is written verbatim, sign and all, so
        // rewriting an object does not reset how it sits.
        let raised = object_run("rId5", "Equation.3", None, None, "_mt_object_7", None, 2);
        assert!(raised.contains("w:val=\"2\""), "{raised}");
        let unplaced = object_run("rId5", "Equation.3", None, None, "_mt_object_7", None, 0);
        assert!(!unplaced.contains("<w:rPr>"), "{unplaced}");
    }

    #[test]
    fn a_picture_baseline_becomes_a_lowering_in_half_points() {
        // 45720 EMU is 3.6 pt: -7 half-points.
        assert_eq!(lowering_half_points(45_720), -7);
        // Half a half-point rounds up to one; below it the picture stays on the baseline.
        assert_eq!(lowering_half_points(3_175), -1);
        assert_eq!(lowering_half_points(3_174), 0);
    }
}
