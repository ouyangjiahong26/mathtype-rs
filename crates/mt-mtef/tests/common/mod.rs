//! Helpers shared by the tests that read recorded equations. Shared by several test binaries,
//! so not every helper is used in each.

#![allow(dead_code)]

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
        Node::LabeledArrow(arrow) => {
            arrow.over.as_ref().is_some_and(|over| has_font(over, font))
                || arrow
                    .under
                    .as_ref()
                    .is_some_and(|under| has_font(under, font))
        }
        Node::Big(big) => {
            has_font(&big.base, font)
                || big.sub.as_ref().is_some_and(|sub| has_font(sub, font))
                || big.sup.as_ref().is_some_and(|sup| has_font(sup, font))
        }
        Node::Styled(styled) => has_font(&styled.body, font),
        Node::Space(_) | Node::Align | Node::Error(_) => false,
        // A node variant a later version adds names no face.
        _ => false,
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

/// The read-back a stream has when it names the extra face: a symbol the Symbol encoding does
/// not place is written there, so it reads back in that face. Returns whether anything changed.
pub fn extra_face_symbols(node: &mut Node) -> bool {
    let mut changed = false;
    if let Node::Char(character) = node {
        if matches!(character.ch, '\u{22C2}' | '\u{22C3}') && character.font == Font::Upright {
            character.font = Font::Extra;
            changed = true;
        }
    }
    for index in 0..node.slot_count() {
        if let Some(slot) = node.slot_mut(index) {
            changed |= extra_face_symbols(slot);
        }
    }
    changed
}
