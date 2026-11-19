//! Reading the equation object an issue brought in: a line with a ruler written by MathType 7.

use mt_mtef::{read, read_from_ole, write};

/// The equation as `mt-tex` spells it. The stream ends with a comma, which belongs to the
/// equation and is kept.
const LATEX: &str = "\\mathsymbol {\\delta }\\boldsymbol {x}\\left(t_0\\right)\\mathsymbol {=}\
\\begin{bmatrix}\\mathsymbol {\\delta }x_0 & 0 & \\mathsymbol {\\delta }z_0 & 0 & \
\\mathsymbol {\\delta }\\dot {y}_0 & 0\\end{bmatrix}^\\mathrm {T},";

#[test]
fn reads_an_equation_with_an_inline_ruler() {
    let ole = include_bytes!("data/ruler-line.ole");
    let stream = read_from_ole(ole)
        .expect("the compound file reads")
        .expect("it holds an equation stream");
    let parsed = read(&stream).expect("the equation reads");

    assert_eq!(mt_tex::to_latex(&parsed.math), LATEX);

    let again = read(&write(&parsed.math)).expect("the written equation reads");
    assert_eq!(again.math, parsed.math);
}
