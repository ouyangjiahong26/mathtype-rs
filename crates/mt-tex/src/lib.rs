//! LaTeX math input and output for the `mt-core` equation model.
//!
//! ```
//! use mt_core::Node;
//! use mt_tex::{parse, to_latex};
//!
//! let math = parse("\\frac{a}{b}").unwrap();
//! assert!(matches!(math.body.slot(0), Some(Node::Frac(_))));
//! assert_eq!(to_latex(&math).value, "\\frac{a}{b}");
//! ```

mod latex;
mod parse;
mod symbols;
#[cfg(test)]
mod tests;

pub use parse::{ParseError, parse};

use mt_core::{Math, MathStyle, Node, Written};

/// The function names the LaTeX writer recognises as named operators, in table order.
///
/// The editor draws its factory list of automatically recognised functions from here, so a name
/// the writer turns into a macro and a name typing sets in the function style come from one
/// table.
pub fn named_operators() -> impl Iterator<Item = &'static str> {
    symbols::NAMED_OPS.iter().map(|(name, _)| *name)
}

/// Serialise a whole equation to LaTeX.
///
/// Equations that are not at full size are wrapped in `$...$`; full size equations are emitted
/// bare, matching how [`parse`] strips those wrappers. The report names what the output does not
/// carry, such as a recorded size or a positional offset on a subtree.
pub fn to_latex(math: &Math) -> Written<String> {
    let written = to_latex_fragment(&math.body);
    wrap(written, math.style)
}

/// Serialise a single node to a LaTeX fragment.
pub fn to_latex_fragment(node: &Node) -> Written<String> {
    latex::render_to_string(node, latex::Flavor::Dialect)
}

/// Serialise a whole equation to standard LaTeX that compiles under amsmath and amssymb.
///
/// Unlike [`to_latex`], which keeps MathType spellings so every face and fraction round trips,
/// this output drops faces with no standard macro, restores script letters stored in MathType's
/// private use area, writes fractions and piles in their standard forms, and promotes set
/// operators with scripts to the large operator. The wrapping rule matches [`to_latex`].
pub fn to_latex_standard(math: &Math) -> Written<String> {
    let written = to_latex_standard_fragment(&math.body);
    wrap(written, math.style)
}

/// Serialise a single node to a standard LaTeX fragment.
pub fn to_latex_standard_fragment(node: &Node) -> Written<String> {
    latex::render_to_string(node, latex::Flavor::Standard)
}

/// Wrap a fragment in `$...$` unless the equation is at full size.
fn wrap(written: Written<String>, style: MathStyle) -> Written<String> {
    let value = if style == MathStyle::Full {
        written.value
    } else {
        format!("${}$", written.value)
    };
    Written::new(value, written.report)
}
