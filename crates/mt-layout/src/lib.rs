//! Layout engine for the equation editor: turns the tree in [`mt_core`] into positioned boxes and
//! into an SVG preview.
//!
//! The SVG [`to_svg`] emits is text-based and needs an installed math font. `mt-render` exports
//! outline SVG for pictures that must carry their glyph shapes.
//!
//! ```
//! use mt_core::{Math, Node};
//! use mt_layout::{layout, to_svg, ApproxMetrics, LayoutStyle};
//!
//! let equation = Math::new(Node::row([Node::variable('x'), Node::symbol('+', mt_core::Class::Bin), Node::variable('y')]));
//! let boxes = layout(&equation, &ApproxMetrics, &LayoutStyle::display(10.0));
//! let svg = to_svg(&boxes, &LayoutStyle::display(10.0));
//! assert!(svg.contains("<text"));
//! assert!(boxes.width() > 0.0);
//! ```
//!
//! Coordinates are in points. In a laid-out box `x` grows to the right from the left edge of the
//! equation, and `y` grows downwards with the baseline at zero, matching SVG; `height` is the
//! extent above that baseline and `depth` the extent below it. Glyphs and rules carry the position
//! they must be drawn at, so drawing never needs the metrics again.
//!
//! The layout rules are the classic ones: atom classes drive the spacing between neighbours,
//! template argument slots are laid out one nesting level deeper, and the pieces that have to grow
//! (delimiters, radicals, accents) are fitted to the material they cover. All the numbers the
//! engine uses live in [`constants`].
//!
//! The crate also computes the object box MathType 7 gives an equation it typesets itself
//! ([`object_box`]), for hosts that create new MathType objects without spawning MathType.

#![forbid(unsafe_code)]

mod boxed;
pub mod constants;
mod fences;
mod layout;
mod metrics;
mod object_box;
mod object_box_glyphs;
mod spacing;
mod style;
mod svg;
mod variants;

pub use boxed::Box;
pub use layout::{RowAnchor, layout, layout_with_anchors};
pub use metrics::{ApproxMetrics, FontMetrics, GlyphVariant, PieceFace};
pub use object_box::{ObjectBox, object_box};
pub use spacing::Spacing;
pub use style::{LayoutStyle, StyleFonts};
pub use svg::{to_svg, view_box};
pub use variants::{math_base, math_variant};
