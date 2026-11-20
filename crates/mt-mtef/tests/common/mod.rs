//! Helpers shared by the tests that read recorded equations.

use mt_core::{Delim, Font, Node};

/// Whether `node` draws something in `font`, through every container a recorded equation uses.
pub fn has_font(node: &Node, font: Font) -> bool {
    match node {
        Node::Row(items) => items.iter().any(|item| has_font(item, font)),
        Node::Char(character) => character.font == font,
        Node::Text(run) => run.font == font,
        Node::Frac(frac) => has_font(&frac.num, font) || has_font(&frac.den, font),
        Node::Sqrt(sqrt) => {
            sqrt.index
                .as_ref()
                .is_some_and(|index| has_font(index, font))
                || has_font(&sqrt.radicand, font)
        }
        Node::Scripts(scripts) => {
            has_font(&scripts.base, font)
                || scripts.sub.as_ref().is_some_and(|sub| has_font(sub, font))
                || scripts.sup.as_ref().is_some_and(|sup| has_font(sup, font))
        }
        Node::Limits(limits) => {
            has_font(&limits.base, font)
                || limits
                    .under
                    .as_ref()
                    .is_some_and(|under| has_font(under, font))
                || limits
                    .over
                    .as_ref()
                    .is_some_and(|over| has_font(over, font))
        }
        Node::Fence(fence) => has_font(&fence.body, font),
        Node::Matrix(matrix) => matrix
            .rows
            .iter()
            .flatten()
            .any(|cell| has_font(cell, font)),
        Node::Accent(accent) => has_font(&accent.base, font),
        Node::Big(big) => {
            has_font(&big.base, font)
                || big.sub.as_ref().is_some_and(|sub| has_font(sub, font))
                || big.sup.as_ref().is_some_and(|sup| has_font(sup, font))
        }
        Node::Styled(styled) => has_font(&styled.body, font),
        Node::Space(_) | Node::Align | Node::Error(_) => false,
    }
}

/// Whether `node` draws a double-bar fence anywhere.
pub fn has_double_bar_fence(node: &Node) -> bool {
    let mut found = false;
    node.walk(&mut |node| {
        found |= matches!(
            node,
            Node::Fence(fence)
                if matches!(fence.open, Delim::DoubleBar | Delim::Norm)
                    || matches!(fence.close, Delim::DoubleBar | Delim::Norm)
        );
    });
    found
}

/// Whether `node` spells a character in Unicode's private use area.
pub fn has_private_use(node: &Node) -> bool {
    let mut found = false;
    node.walk(&mut |node| {
        found |= matches!(node, Node::Char(ch) if ('\u{E000}'..='\u{F8FF}').contains(&ch.ch));
    });
    found
}
