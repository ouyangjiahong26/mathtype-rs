//! Reading the equation object an issue brought in: a line with a ruler written by MathType 7.

use mt_mtef::{read, read_from_ole};

// The writer carries a loss report; these fixtures assert the bytes alone.
fn write(math: &mt_core::Math) -> Vec<u8> {
    mt_mtef::write(math).into_value()
}

/// The equation as `mt-tex` spells it. The stream ends with a comma, which belongs to the
/// equation and is kept.
const LATEX: &str = "\\delta \\boldsymbol {x}\\left(t_0\\right)\\mathsymbol {=}\
\\begin{bmatrix}\\delta x_0 & 0 & \\delta z_0 & 0 & \\delta \\dot {y}_0 & 0\\end{bmatrix}^\\mathrm {T},";

#[test]
fn reads_an_equation_with_an_inline_ruler() {
    let ole = include_bytes!("data/ruler-line.ole");
    let stream = read_from_ole(ole)
        .expect("the compound file reads")
        .expect("it holds an equation stream");
    let parsed = read(&stream).expect("the equation reads");

    assert_eq!(mt_tex::to_latex(&parsed.math).value, LATEX);

    let again = read(&write(&parsed.math)).expect("the written equation reads");
    assert_eq!(again.math, parsed.math);

    // MathType reads the equation by the length word in the object header; a stale length makes
    // the object fail to open.
    let written = write(&parsed.math);
    let start = u32::from_le_bytes(written[..4].try_into().unwrap()) as usize;
    let stated = u32::from_le_bytes(written[8..12].try_into().unwrap()) as usize;
    assert_eq!(start, 28);
    assert_eq!(stated, written.len() - start);
}
