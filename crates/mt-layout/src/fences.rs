//! The tall pieces a delimiter taller than its base glyph is assembled from.
//!
//! MathType draws a template delimiter taller than its base glyph from prepared glyphs of the
//! Symbol face: each delimiter family carries a top hook, an extension segment and a bottom hook,
//! and a brace adds a middle cusp. The pieces are the face's own extended characters, so the
//! stroke keeps the weight the face gave it however tall the assembly is. This is the face
//! MathType's own preview stacks, at the legacy codes its preview draws them with.
//!
//! Parentheses take `U+F0E6`/`F0E7`/`F0E8` and `U+F0F6`/`F0F7`/`F0F8`, brackets
//! `U+F0E9`/`F0EA`/`F0EB` and `U+F0F9`/`F0FA`/`F0FB`, braces `U+F0EC`/`F0EF`/`F0ED`/`F0EE` and
//! `U+F0FC`/`F0EF`/`F0FD`/`F0FE`. The Fences face supplies the pieces MathType registers there:
//! the vertical bar is extension segments alone, and floor and ceiling one bracket corner with
//! extension segments. The radical is not assembled: the Symbol face carries it as one whole
//! glyph, which layout stretches to the height of its radicand.

use crate::{FontMetrics, GlyphVariant, PieceFace};

/// One piece of an assembly, with the baseline offset it is drawn at.
pub(crate) struct Piece {
    /// Codepoint of the piece in its face.
    pub(crate) ch: char,
    /// Baseline offset below the assembly's ink top, in em.
    pub(crate) offset: f64,
    /// Horizontal offset, in em, that moves this piece's outline onto its declared ink left edge.
    pub(crate) inset: f64,
    /// Ink's left edge, in em, relative to the pen once `inset` is applied.
    pub(crate) ink_left: f64,
}

/// A delimiter measured as a stack of pieces, in em at full size.
pub(crate) struct Assembly {
    pub(crate) pieces: Vec<Piece>,
    /// Advance width of the assembly in em, the widest piece's.
    pub(crate) advance: f64,
    /// Ink height of the whole assembly in em.
    pub(crate) height: f64,
    /// Ink's left edge of the whole assembly in em, the leftmost piece's.
    pub(crate) ink_left: f64,
}

/// The pieces one delimiter is assembled from.
struct Parts {
    top: Option<char>,
    extend: char,
    middle: Option<char>,
    bottom: Option<char>,
}

/// The pieces the delimiter `ch` is assembled from, or `None` when that face has none for it.
fn parts(face: PieceFace, ch: char) -> Option<Parts> {
    let parts = match (face, ch) {
        (PieceFace::Symbol, '(') => Parts::hooked('\u{F0E6}', '\u{F0E7}', '\u{F0E8}'),
        (PieceFace::Symbol, ')') => Parts::hooked('\u{F0F6}', '\u{F0F7}', '\u{F0F8}'),
        (PieceFace::Symbol, '[') => Parts::hooked('\u{F0E9}', '\u{F0EA}', '\u{F0EB}'),
        (PieceFace::Symbol, ']') => Parts::hooked('\u{F0F9}', '\u{F0FA}', '\u{F0FB}'),
        (PieceFace::Symbol, '{') => Parts {
            top: Some('\u{F0EC}'),
            extend: '\u{F0EF}',
            middle: Some('\u{F0ED}'),
            bottom: Some('\u{F0EE}'),
        },
        (PieceFace::Symbol, '}') => Parts {
            top: Some('\u{F0FC}'),
            extend: '\u{F0EF}',
            middle: Some('\u{F0FD}'),
            bottom: Some('\u{F0FE}'),
        },
        (PieceFace::Fences, '|') => Parts {
            top: None,
            extend: '|',
            middle: None,
            bottom: None,
        },
        // A floor or a ceiling is one bracket corner plus extension segments: the corner carries
        // the arm on the side the bracket opens towards and the other end is a plain stem.
        (PieceFace::Fences, '\u{230A}') => Parts::ceiling_and_floor(None, 'M', Some('N')),
        (PieceFace::Fences, '\u{230B}') => Parts::ceiling_and_floor(None, 'P', Some('Q')),
        (PieceFace::Fences, '\u{2308}') => Parts::ceiling_and_floor(Some('L'), 'M', None),
        (PieceFace::Fences, '\u{2309}') => Parts::ceiling_and_floor(Some('O'), 'P', None),
        _ => return None,
    };
    Some(parts)
}

impl Parts {
    fn hooked(top: char, extend: char, bottom: char) -> Self {
        Self {
            top: Some(top),
            extend,
            middle: None,
            bottom: Some(bottom),
        }
    }

    fn ceiling_and_floor(top: Option<char>, extend: char, bottom: Option<char>) -> Self {
        Self {
            top,
            extend,
            middle: None,
            bottom,
        }
    }
}

/// The Fences face's horizontal brace glyphs, narrowest first: under, then over.
///
/// Each member is a complete brace whose straight runs lengthen with its width, so a base is
/// covered by picking the narrowest one that reaches it rather than by stretching the smallest.
const HORIZONTAL_BRACES: [[char; 7]; 2] = [
    ['0', '1', '2', '3', '4', ':', ';'],
    ['5', '6', '7', '8', '9', '<', '='],
];

/// The Fences face's horizontal brace glyphs, narrowest first for the side asked for.
pub(crate) fn horizontal_braces(under: bool) -> [char; 7] {
    if under {
        HORIZONTAL_BRACES[0]
    } else {
        HORIZONTAL_BRACES[1]
    }
}

/// The face the pieces of the delimiter `ch` live in.
///
/// MathType draws parentheses, brackets and braces from the Symbol face's extended glyphs, and
/// keeps the bar, the floor and ceiling corners in the Fences face. The radical is not a stack,
/// so its codepoint has no parts either. A delimiter with pieces in neither face falls through to
/// the stretched base glyph in [`assemble`].
pub(crate) fn face_of(ch: char) -> PieceFace {
    match ch {
        '(' | ')' | '[' | ']' | '{' | '}' => PieceFace::Symbol,
        _ => PieceFace::Fences,
    }
}

/// Assemble the delimiter `ch` so that its ink covers `need` em, or `None` when the face cannot.
///
/// The stack takes the fewest pieces that can reach `need`, then closes its joints until the ink
/// spans exactly that height: each piece sits at most one extension segment below the previous
/// one, which is how far the face's hooks reach past the segment they cap, and no more than that,
/// so the pieces overlap instead of leaving a gap. The top piece starts at the assembly's ink top
/// and the stack grows downwards.
///
/// A joint may close to no less than [`MIN_JOINT_FACTOR`] of its natural step when it joins two
/// pieces that are not extension segments, which is the case once no segment separates them. A
/// hook's straight stem is about a quarter of its piece, so a tighter joint between the two hooks
/// slides the upper hook past the lower one's stem and the two no longer meet: the assembly looks
/// like two detached strokes. A cusp stays connected at any overlap, because its stem runs through
/// its whole cell, but a tighter joint at a cusp carries that stem past the hook's straight part
/// into its curve and squares the hook off. A joint beside an extension segment never closes that
/// far: the stack takes the fewest segments that reach the target, so every such joint keeps more
/// than half its step.
///
/// A target short enough to need a tighter joint between neighbouring pieces is not a shorter
/// assembly but a different shape, and the caller draws the stretched base glyph instead. Adding an
/// extension segment cannot help there: the hooks still sit at the two ends of the same span, so
/// their stems stay just as far apart.
///
/// A part the table names but the face lacks is a failure, not an absent part: an assembly without
/// its hook looks like a broken glyph, and a face that ships partial coverage would otherwise be
/// drawn instead of falling back to the stretched base glyph.
pub(crate) fn assemble(
    metrics: &dyn FontMetrics,
    face: PieceFace,
    ch: char,
    need: f64,
) -> Option<Assembly> {
    let parts = parts(face, ch)?;
    let extend = metrics.fence_piece(face, parts.extend)?;
    let declared = |ch: Option<char>| -> Option<Option<GlyphVariant>> {
        match ch {
            Some(ch) => metrics.fence_piece(face, ch).map(Some),
            None => Some(None),
        }
    };
    let top = declared(parts.top)?;
    let middle = declared(parts.middle)?;
    let bottom = declared(parts.bottom)?;

    let step = extend.height + extend.depth;
    if step <= 0.0 {
        return None;
    }
    let fixed =
        usize::from(top.is_some()) + usize::from(middle.is_some()) + usize::from(bottom.is_some());
    let advance = [Some(extend), top, middle, bottom]
        .into_iter()
        .flatten()
        .map(|piece| piece.advance)
        .fold(0.0_f64, f64::max);

    // A delimiter with no hook at all, such as the vertical bar, is a run of segments and needs at
    // least one of them.
    let first = usize::from(fixed == 0);
    for segments in first..first + MAX_SEGMENTS {
        let mut order = Vec::with_capacity(fixed + segments);
        if let Some(piece) = top {
            order.push((parts.top?, piece));
        }
        let before = if middle.is_some() {
            segments / 2
        } else {
            segments
        };
        for _ in 0..before {
            order.push((parts.extend, extend));
        }
        if let Some(piece) = middle {
            order.push((parts.middle?, piece));
        }
        for _ in before..segments {
            order.push((parts.extend, extend));
        }
        if let Some(piece) = bottom {
            order.push((parts.bottom?, piece));
        }
        // A brace's cusp only sits on the box's centre when the segments are split evenly.
        if middle.is_some() && segments % 2 != 0 {
            continue;
        }
        // With no segment between them, the pieces meet each other directly: a hook meets the
        // cusp or the other hook. That is the one kind of joint whose closure pulls the pieces
        // apart or squares a hook off.
        let pieces_abut = segments == 0 && order.len() > 1;
        let fitted = stack(&order, step, need)?;
        if fitted.natural >= need {
            if pieces_abut && fitted.factor < MIN_JOINT_FACTOR {
                return None;
            }
            let ink_left = fitted
                .pieces
                .iter()
                .map(|piece| piece.ink_left)
                .fold(f64::INFINITY, f64::min);
            return Some(Assembly {
                pieces: fitted.pieces,
                advance,
                height: fitted.height,
                ink_left,
            });
        }
    }
    None
}

/// How many extension segments an assembly may grow to before it gives up.
const MAX_SEGMENTS: usize = 64;

/// How far a fitted joint may close, as a fraction of the step at which its pieces meet.
///
/// A hook's straight stem covers roughly the end quarter of its piece. Two hooks at the natural
/// step meet stem to stem; closing the joint by half still overlaps their stems, while closing it
/// further leaves the hooks facing each other with nothing between them. Half the natural step is
/// the tightest hook-to-hook joint that keeps the stroke connected. A brace's cusp takes the same
/// limit at its two joints: its stem runs through its whole cell, and a tighter joint would carry
/// it into the hooks' curves.
const MIN_JOINT_FACTOR: f64 = 0.5;

/// How far each piece is drawn into the one below it, in em.
///
/// The pieces are solid where they join, so a hair of overlap is invisible yet keeps the raster
/// backend from leaving a light line between two fills that meet exactly.
const JOINT_OVERLAP: f64 = 0.001;

/// A stack of pieces placed for a target height.
struct Stack {
    pieces: Vec<Piece>,
    /// Ink height the stack takes once its joints are fitted to the target.
    height: f64,
    /// Ink height the stack takes with every joint at its natural step, the tallest it reaches.
    natural: f64,
    /// The fraction of their natural step the joints were closed to, from 0 to 1.
    factor: f64,
}

/// Place `order` top to bottom so that its ink spans `target` em, and report both heights.
///
/// A joint takes at most the step at which the two pieces' ink meets: one extension segment's own
/// extent, or less when a shallow hook meets the piece above it. The joints are then closed by the
/// same fraction until the stack spans `target`, so the pieces overlap rather than separate and
/// the whole stack is exactly as tall as the material it covers.
fn stack(order: &[(char, GlyphVariant)], step: f64, target: f64) -> Option<Stack> {
    let (first_char, first) = *order.first()?;
    let (_, last) = *order.last()?;
    let advances: Vec<f64> = order
        .windows(2)
        .map(|window| {
            let (_, previous) = window[0];
            let (_, next) = window[1];
            (step.min(previous.depth + next.height) - JOINT_OVERLAP).max(0.0)
        })
        .collect();
    let natural = first.height + advances.iter().sum::<f64>() + last.depth;
    // The joints have to span whatever the two end pieces' own ink leaves uncovered.
    let span = (target - first.height - last.depth).max(0.0);
    let total: f64 = advances.iter().sum();
    let factor = if total > 0.0 {
        (span / total).min(1.0)
    } else {
        1.0
    };
    let mut baseline = first.height;
    let mut pieces = Vec::with_capacity(order.len());
    pieces.push(Piece {
        ch: first_char,
        offset: baseline,
        inset: first.inset,
        ink_left: first.ink_left,
    });
    for (advance, window) in advances.iter().zip(order.windows(2)) {
        let (ch, next) = window[1];
        baseline += advance * factor;
        pieces.push(Piece {
            ch,
            offset: baseline,
            inset: next.inset,
            ink_left: next.ink_left,
        });
    }
    Some(Stack {
        pieces,
        height: baseline + last.depth,
        natural,
        factor,
    })
}
