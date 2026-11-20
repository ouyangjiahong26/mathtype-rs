//! The Fences pieces a delimiter taller than its base glyph is assembled from.
//!
//! MathType draws template delimiters from the Fences face, a piece font: each delimiter family
//! carries a top hook, an extension segment and a bottom hook, and a brace adds a middle cusp.
//! MathType registers those pieces as private codes and butts them together on the face's own
//! design grid, so the stroke keeps the weight the face gave it however tall the assembly is.
//!
//! The codepoints here are the pieces' own codepoints in that face. They match MathType's
//! registration table: parentheses take `F`/`G`/`H` and `I`/`J`/`K`, brackets `L`/`M`/`N` and
//! `O`/`P`/`Q`, braces `R`/`|`/`S`/`T` and `U`/`|`/`V`/`W`, the vertical bar the extension segment
//! alone, and floor and ceiling one bracket corner with extension segments. A radical takes
//! `X`/`Y`/`Z`: a top hook, an extension segment and a bottom piece.

use crate::{FontMetrics, GlyphVariant};

/// One piece of an assembly, with the baseline offset it is drawn at.
pub(crate) struct Piece {
    /// Codepoint of the piece in the Fences face.
    pub(crate) ch: char,
    /// Baseline offset below the assembly's ink top, in em.
    pub(crate) offset: f64,
}

/// A delimiter measured as a stack of Fences pieces, in em at full size.
pub(crate) struct Assembly {
    pub(crate) pieces: Vec<Piece>,
    /// Advance width of the assembly in em, the widest piece's.
    pub(crate) advance: f64,
    /// Ink height of the whole assembly in em.
    pub(crate) height: f64,
}

/// The pieces one delimiter is assembled from.
struct Parts {
    top: Option<char>,
    extend: char,
    middle: Option<char>,
    bottom: Option<char>,
}

/// The pieces the delimiter `ch` is assembled from, or `None` when the face has no pieces for it.
fn parts(ch: char) -> Option<Parts> {
    let parts = match ch {
        '(' => Parts::hooked('F', 'G', 'H'),
        ')' => Parts::hooked('I', 'J', 'K'),
        '[' => Parts::hooked('L', 'M', 'N'),
        ']' => Parts::hooked('O', 'P', 'Q'),
        '{' => Parts {
            top: Some('R'),
            extend: '|',
            middle: Some('S'),
            bottom: Some('T'),
        },
        '}' => Parts {
            top: Some('U'),
            extend: '|',
            middle: Some('V'),
            bottom: Some('W'),
        },
        '|' => Parts {
            top: None,
            extend: '|',
            middle: None,
            bottom: None,
        },
        // A floor or a ceiling is one bracket corner plus extension segments: the corner carries
        // the arm on the side the bracket opens towards and the other end is a plain stem.
        '\u{230A}' => Parts::ceiling_and_floor(None, 'M', Some('N')),
        '\u{230B}' => Parts::ceiling_and_floor(None, 'P', Some('Q')),
        '\u{2308}' => Parts::ceiling_and_floor(Some('L'), 'M', None),
        '\u{2309}' => Parts::ceiling_and_floor(Some('O'), 'P', None),
        '\u{221A}' => Parts {
            top: Some('X'),
            extend: 'Y',
            middle: None,
            bottom: Some('Z'),
        },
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

/// Assemble the delimiter `ch` so that it covers `need` em, or `None` when the face cannot.
///
/// The pieces sit on the extension segment's own grid: each piece's baseline is one segment height
/// below the previous one's, which is how far the face's hooks reach past the segment they cap. A
/// piece whose ink would not reach the previous piece on that grid is moved up until the two edges
/// meet, so the stack never shows a gap. The top piece starts at the assembly's ink top and the
/// stack grows downwards.
///
/// A part the table names but the face lacks is a failure, not an absent part: an assembly without
/// its hook looks like a broken glyph, and a face that ships partial coverage would otherwise be
/// drawn instead of falling back to the stretched base glyph.
pub(crate) fn assemble(metrics: &dyn FontMetrics, ch: char, need: f64) -> Option<Assembly> {
    let parts = parts(ch)?;
    let extend = metrics.fence_piece(parts.extend)?;
    let declared = |ch: Option<char>| -> Option<Option<GlyphVariant>> {
        match ch {
            Some(ch) => metrics.fence_piece(ch).map(Some),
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
        let (pieces, height) = stack(&order, step)?;
        // A brace's cusp only sits on the box's centre when the segments are split evenly.
        let balanced = middle.is_none() || segments % 2 == 0;
        if height >= need && balanced {
            return Some(Assembly {
                pieces,
                advance,
                height,
            });
        }
    }
    None
}

/// How many extension segments an assembly may grow to before it gives up.
const MAX_SEGMENTS: usize = 64;

/// How far each piece is drawn into the one below it, in em.
///
/// The pieces are solid where they join, so a hair of overlap is invisible yet keeps the raster
/// backend from leaving a light line between two fills that meet exactly.
const JOINT_OVERLAP: f64 = 0.001;

/// Place `order` top to bottom and return the pieces with their baselines, plus the ink height.
///
/// A piece is put one extension grid step below the previous one, unless its ink would not reach
/// that far, in which case it is pulled up until the two ink edges meet.
fn stack(order: &[(char, GlyphVariant)], step: f64) -> Option<(Vec<Piece>, f64)> {
    let (first_char, first) = *order.first()?;
    let mut baseline = first.height;
    let mut pieces = Vec::with_capacity(order.len());
    pieces.push(Piece {
        ch: first_char,
        offset: baseline,
    });
    for window in order.windows(2) {
        let (_, previous) = window[0];
        let (ch, next) = window[1];
        let advance = step.min(previous.depth + next.height) - JOINT_OVERLAP;
        baseline += advance.max(0.0);
        pieces.push(Piece {
            ch,
            offset: baseline,
        });
    }
    let height = baseline + order.last()?.1.depth;
    Some((pieces, height))
}
