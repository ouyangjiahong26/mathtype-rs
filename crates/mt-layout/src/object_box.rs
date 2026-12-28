//! The object box MathType 7 gives an equation it typesets itself.
//!
//! When Word opens an embedded MathType object and saves it back unchanged, MathType recomputes
//! the object's frame from its own typesetting: the width, the height above the baseline and the
//! depth below it, each rounded up to whole points. A host that creates a new object must declare
//! the same frame up front, or MathType's update moves the formula on its line (issue #275).
//!
//! This module reproduces that typesetting from the equation tree and the static glyph tables in
//! [`crate::object_box_glyphs`], without MathType, system fonts or a graphics context. The rules
//! were measured against MathType 7's own output for the default preferences (full size 12 pt,
//! factory spacing): the ink of every glyph and rule, the gaps between atoms by kind, the script
//! anchors of each base glyph, and the frame rules of every template. The frame is the ink
//! bounding box padded by 2 pt on each side and rounded up to whole points; `points` scales the
//! type sizes and the measured constants proportionally, which keeps the common constructs exact
//! at the default size and close to MathType elsewhere.

use mt_core::faces::{extra_code, is_integral_sign, symbol_code};
use mt_core::{AccentKind, Char, Class, Delim, Font, FracKind, Math, MatrixKind, Node, Size};

use crate::object_box_glyphs::{Face, metric};

/// The frame MathType 7 gives an equation: width, height above the baseline and depth below it.
///
/// All three values are in 1/32 pt and are multiples of 32, because the frame is rounded up to
/// whole points. A host creating a MathType object writes `width` and `height` to
/// `w:dxaOrig`/`w:dyaOrig` and the preview extents, and lowers the run by `depth`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ObjectBox {
    /// The object width, in 1/32 pt, rounded up to whole points.
    pub width: i32,
    /// The height above the baseline, in 1/32 pt, rounded up to whole points.
    pub height: i32,
    /// The depth below the baseline, in 1/32 pt, rounded up to whole points.
    pub depth: i32,
}

/// Rounds `value` up to a multiple of 32, keeping it positive.
fn ceil32(value: i32) -> i32 {
    (value + 31).div_euclid(32) * 32
}

/// The type sizes an equation is set in, in 1/32 pt: full, script, sub-script, symbol and
/// sub-symbol, scaled from the 12 pt defaults.
#[derive(Clone, Copy)]
struct Sizes {
    full: i32,
    script: i32,
    sub_script: i32,
    symbol: i32,
    sub_symbol: i32,
}

impl Sizes {
    fn new(points: f64) -> Self {
        let full = (points * 32.0).round() as i32;
        let scale = |value: i32| (i64::from(value) * i64::from(full) / 384) as i32;
        Self {
            full,
            script: scale(224),
            sub_script: scale(160),
            symbol: scale(576),
            sub_symbol: scale(384),
        }
    }

    /// A constant measured at the default size, scaled to `size`.
    fn scaled(self, value: i32, size: i32) -> i32 {
        ((i64::from(value) * i64::from(size)) / 384) as i32
    }

    /// The size a script slot takes inside material at `size`.
    fn step(self, size: i32) -> i32 {
        if size >= self.full {
            self.script
        } else {
            self.sub_script
        }
    }
}

/// Layout context flags a template sets for the slots it lays out.
#[derive(Clone, Copy, Default)]
struct Flags {
    /// Limits are set tight: every gap is the minimum gap whatever the atom kinds.
    tight: bool,
    /// A large operator keeps its own baseline instead of centring on the math axis.
    no_axis: bool,
}

/// How a laid node spaces against its neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Row,
    Var,
    Greek,
    SymOp,
    Big,
    Op,
    Delim,
    Punct,
    Num,
    Other,
    Slash,
    Text,
    /// Scripts and the radical: a template the neighbours treat as an ordinary atom.
    Tmpl,
    Sqrt,
    /// The overbar and underline templates.
    Accent,
    /// A fraction, matrix or other inner atom.
    Inner,
    Fence,
    /// A function name or operator carrying limits.
    Limits,
    Space,
    Align,
}

/// A laid node: ink extents, frame box and spacing edges relative to its pen and baseline.
#[derive(Clone, Debug)]
struct Laid {
    l: i32,
    r: i32,
    top: i32,
    bot: i32,
    /// Frame ascent and descent: the ink padded by 2 pt, rounded up to whole points.
    a: i32,
    d: i32,
    /// The advance the next item naturally starts at.
    adv: i32,
    kind: Kind,
    cls: Class,
    /// The spacing edges: where a gap before and after this node is measured from.
    left: i32,
    right: i32,
    pen: i32,
    /// The content width a fraction centres.
    cw: i32,
    /// The top and bottom a fence around this node is sized to, when they differ from the ink.
    fence_top: Option<i32>,
    fence_bot: Option<i32>,
    /// The top of a scripts node's base alone, for templates that ignore the scripts.
    base_top: Option<i32>,
    /// The top of a scripts node's superscript, relative to the baseline.
    sup_top: Option<i32>,
    is_frac: bool,
    /// The face, slant, character and right bearing of a glyph, for script anchors.
    face: Option<Face>,
    italic: bool,
    ch: Option<char>,
    rsb: i32,
    has_ink: bool,
}

impl Laid {
    fn new(kind: Kind, cls: Class) -> Self {
        Self {
            l: 0,
            r: 0,
            top: 0,
            bot: 0,
            a: 0,
            d: 0,
            adv: 0,
            kind,
            cls,
            left: 0,
            right: 0,
            pen: 0,
            cw: 0,
            fence_top: None,
            fence_bot: None,
            base_top: None,
            sup_top: None,
            is_frac: false,
            face: None,
            italic: false,
            ch: None,
            rsb: 0,
            has_ink: false,
        }
    }

    /// Extends the ink to cover `l..r` horizontally and `top..bot` vertically.
    fn ink(&mut self, l: i32, r: i32, top: i32, bot: i32) {
        if !self.has_ink {
            self.l = l;
            self.r = r;
            self.top = top;
            self.bot = bot;
            self.has_ink = true;
            return;
        }
        self.l = self.l.min(l);
        self.r = self.r.max(r);
        self.top = self.top.max(top);
        self.bot = self.bot.min(bot);
    }

    /// Raises the frame to cover an ascent of `a` and a descent of `d`.
    fn frame(&mut self, a: i32, d: i32) {
        self.a = self.a.max(a);
        self.d = self.d.max(d);
    }

    /// The frame ascent of ink reaching `top` above the baseline, at the default padding.
    fn ascent(pad: i32, top: i32) -> i32 {
        ceil32(pad + top.max(0))
    }

    /// The frame descent of ink reaching `bot` below the baseline, at the default padding.
    fn descent(pad: i32, bot: i32) -> i32 {
        ceil32(pad - bot.min(0))
    }

    /// Copies the geometry of `other`, leaving the kind to the caller.
    fn from(other: &Laid, kind: Kind) -> Self {
        let mut copy = other.clone();
        copy.kind = kind;
        copy
    }
}

// ---------------------------------------------------------------------------------------------
// Glyphs
// ---------------------------------------------------------------------------------------------

const LARGE_OPS: &[char] = &[
    '\u{2211}', '\u{220F}', '\u{2210}', '\u{22C0}', '\u{22C1}', '\u{22C2}', '\u{22C3}', '\u{2A00}',
    '\u{2A01}', '\u{2A02}', '\u{2A03}', '\u{2A04}', '\u{2A05}', '\u{2A06}',
];

/// The ordinary symbols MathType draws from a symbol-encoded face although they are neither
/// operators nor relations.
const SYMBOL_ORDINARY: &[char] = &[
    '\u{2200}', '\u{2203}', '\u{2205}', '\u{221E}', '\u{2202}', '\u{2207}', '\u{210F}', '\u{2113}',
    '\u{2135}', '\u{2118}', '\u{2220}', '\u{22EF}',
];

/// The face, slant and code MathType draws `ch` with, following the MTEF writer's typeface rule.
fn face_of(ch: char, font: Font, cls: Class) -> (Face, bool, u32) {
    let code = ch as u32;
    let symbol_font = matches!(
        font,
        Font::Symbol
            | Font::EuclidSymbol
            | Font::EuclidSymbolItalic
            | Font::EuclidSymbolBold
            | Font::EuclidSymbolBoldItalic
    );
    if symbol_font {
        return (
            Face::Symbol,
            false,
            symbol_code(ch).map_or(code & 0xFF, u32::from),
        );
    }
    if matches!(
        font,
        Font::Extra | Font::EuclidExtra | Font::EuclidExtraBold
    ) {
        return (
            Face::Extra,
            false,
            extra_code(ch).map_or(code & 0xFF, u32::from),
        );
    }
    let uppercase_greek = (0x0391..=0x03A9).contains(&code);
    let lowercase_greek =
        (0x03B1..=0x03C9).contains(&code) || matches!(code, 0x03D1 | 0x03D5 | 0x03D6);
    if uppercase_greek && font == Font::Upright {
        if let Some(position) = symbol_code(ch) {
            return (Face::Symbol, false, u32::from(position));
        }
    }
    if lowercase_greek && font == Font::Italic {
        if let Some(position) = symbol_code(ch) {
            return (Face::Symbol, true, u32::from(position));
        }
    }
    // The lunate epsilon and the varrho MathType saves in the extra face.
    if matches!(code, 0x03F5 | 0x03F1) {
        return (Face::Extra, false, 0x6E);
    }
    let italic_face = font.is_italic();
    if !ch.is_ascii()
        && (LARGE_OPS.contains(&ch)
            || is_integral_sign(ch)
            || matches!(cls, Class::Bin | Class::Rel)
            || SYMBOL_ORDINARY.contains(&ch)
            || extra_code(ch).is_some())
    {
        if let Some(position) = symbol_code(ch) {
            return (Face::Symbol, false, u32::from(position));
        }
        if let Some(position) = extra_code(ch) {
            return (Face::Extra, false, u32::from(position));
        }
    }
    if italic_face {
        (Face::Times, true, code)
    } else {
        (Face::Times, false, code)
    }
}

/// Lays a glyph at `size`.
fn glyph(ctx: &Ctx, ch: char, font: Font, cls: Class, size: i32) -> Laid {
    let (face, italic, code) = face_of(ch, font, cls);
    let m = metric(face, italic, code).map_or_else(
        || crate::object_box_glyphs::Metric {
            adv: 32,
            left: 0,
            right: 32,
            bottom: 0,
            top: 45,
        },
        |metric| metric.at(size),
    );
    let to_i32 = |v: i16| i32::from(v);
    let mut node = Laid::new(Kind::Var, cls);
    node.adv = to_i32(m.adv);
    node.l = to_i32(m.left);
    node.r = to_i32(m.right);
    node.top = to_i32(m.top);
    node.bot = to_i32(m.bottom);
    node.left = node.l;
    node.right = node.r;
    node.cw = node.r - node.l;
    node.has_ink = true;
    node.frame(
        Laid::ascent(ctx.pad, node.top),
        Laid::descent(ctx.pad, node.bot),
    );
    node.face = Some(face);
    node.italic = italic;
    node.ch = Some(ch);
    node.rsb = node.r;
    node.kind = if face == Face::Symbol && matches!(cls, Class::Bin | Class::Rel) {
        Kind::SymOp
    } else if face == Face::Symbol && (LARGE_OPS.contains(&ch) || is_integral_sign(ch)) {
        Kind::Big
    } else if matches!(face, Face::Symbol | Face::Extra) {
        Kind::Greek
    } else if matches!(cls, Class::Bin | Class::Rel) {
        Kind::Op
    } else if matches!(cls, Class::Open | Class::Close) || ch == '|' {
        Kind::Delim
    } else if ch == '/' {
        Kind::Slash
    } else if ch == '.' || cls == Class::Punct {
        Kind::Punct
    } else if ch.is_ascii_digit() {
        Kind::Num
    } else if font.is_italic() {
        Kind::Var
    } else {
        Kind::Other
    };
    node
}

// ---------------------------------------------------------------------------------------------
// Script anchors
// ---------------------------------------------------------------------------------------------

/// The subscript anchor correction of a Greek lower-case letter, at the default size.
fn greek_sub_correction(ch: char) -> i32 {
    match ch {
        '\u{3B2}' | '\u{3B4}' | '\u{3C6}' => -20,
        '\u{3B3}' | '\u{3BA}' | '\u{3BD}' | '\u{3C1}' | '\u{3C2}' | '\u{3C5}' | '\u{3D5}'
        | '\u{3C7}' => -6,
        '\u{3B6}' | '\u{3B8}' | '\u{3D1}' | '\u{3BB}' | '\u{3BE}' => -14,
        '\u{3BC}' | '\u{3C0}' | '\u{3D6}' | '\u{3C3}' | '\u{3C4}' => 1,
        _ => 0,
    }
}

/// Correction to the right bearing of a Greek lower-case letter for a superscript anchor.
fn greek_sup_correction(ch: char) -> i32 {
    if matches!(
        ch,
        '\u{3B2}'
            | '\u{3B3}'
            | '\u{3B4}'
            | '\u{3BA}'
            | '\u{3BD}'
            | '\u{3C1}'
            | '\u{3C2}'
            | '\u{3C5}'
            | '\u{3C6}'
            | '\u{3D6}'
            | '\u{3C7}'
    ) {
        24
    } else {
        30
    }
}

/// Correction to the right bearing of a Latin lower-case letter for a subscript anchor.
fn latin_sub_correction(ch: char) -> i32 {
    match ch {
        'b' | 'd' | 'h' | 'k' | 'l' => -4,
        'f' => -52,
        'r' => -40,
        'i' | 'j' => 0,
        't' => 3,
        'z' => 9,
        _ => 8,
    }
}

/// The correction MathType adds to a base glyph's right bearing to find where a script's ink
/// starts, measured at the default size and kept per glyph: every glyph has its own pair.
fn anchor(base: &Laid, sup: bool) -> i32 {
    let ch = base.ch.unwrap_or(' ');
    match base.face {
        Some(Face::Symbol) => {
            if base.italic {
                if sup {
                    greek_sup_correction(ch)
                } else {
                    greek_sub_correction(ch)
                }
            } else {
                30
            }
        }
        Some(Face::Extra) => {
            if sup {
                30
            } else {
                47
            }
        }
        _ => {
            if sup {
                return if ch == 'L' { -18 } else { 30 };
            }
            if base.kind == Kind::Num || !ch.is_alphabetic() {
                return 30;
            }
            if ch.is_uppercase() {
                return if matches!(ch, 'F' | 'P' | 'T' | 'V' | 'W' | 'Y') {
                    -51
                } else {
                    -3
                };
            }
            latin_sub_correction(ch)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------------------------

struct Ctx {
    sizes: Sizes,
    /// 2 pt of padding in 1/32 pt.
    pad: i32,
    flags: Flags,
}

impl Ctx {
    fn new(points: f64) -> Self {
        Self {
            sizes: Sizes::new(points),
            pad: 64,
            flags: Flags::default(),
        }
    }

    /// A constant measured at the default size, scaled to `size`.
    fn scaled(&self, value: i32, size: i32) -> i32 {
        self.sizes.scaled(value, size)
    }

    fn lay(&self, node: &Node, size: i32) -> Laid {
        match node {
            Node::Row(items) => self.lay_row(items, size),
            Node::Char(character) => self.lay_char(character, size),
            Node::Text(run) => self.lay_text(&run.text, run.font, size),
            Node::Space(space) => {
                let mut laid = Laid::new(Kind::Space, Class::Ord);
                laid.adv = (space.em(f64::from(self.sizes.full) / 32.0)
                    * f64::from(self.sizes.full))
                .round() as i32;
                laid.right = 0;
                laid
            }
            Node::Align => Laid::new(Kind::Align, Class::Ord),
            Node::Frac(frac) => self.lay_frac(frac, size),
            Node::Sqrt(sqrt) => self.lay_sqrt(sqrt, size),
            Node::Scripts(scripts) => self.lay_scripts(scripts, size),
            Node::Limits(limits) => self.lay_limits(limits, size),
            Node::Fence(fence) => self.lay_fence(fence, size),
            Node::Matrix(matrix) => self.lay_matrix(matrix, size),
            Node::Accent(accent) => self.lay_accent(accent, size),
            Node::Big(big) => self.lay_big(big, size),
            Node::LabeledArrow(arrow) => {
                let shaft = Node::Text(Box::new(
                    mt_core::TextRun::new("\u{2192}").with_font(Font::Symbol),
                ));
                let mut limits = mt_core::Limits::new(shaft);
                limits.over = arrow.over.clone();
                limits.under = arrow.under.clone();
                self.lay_limits(&limits, size)
            }
            Node::Styled(styled) => self.lay_styled(styled, size),
            Node::Error(text) => self.lay_text(text, Font::Upright, size),
            _ => Laid::new(Kind::Other, Class::Ord),
        }
    }

    fn lay_char(&self, character: &Char, size: i32) -> Laid {
        glyph(self, character.ch, character.font, character.class, size)
    }

    fn lay_text(&self, text: &str, font: Font, size: i32) -> Laid {
        let mut laid = Laid::new(Kind::Text, Class::Ord);
        let mut pen = 0;
        let mut last_right = 0;
        let mut has = false;
        for ch in text.chars() {
            let g = glyph(self, ch, font, Class::Ord, size);
            laid.ink(pen + g.l, pen + g.r, g.top, g.bot);
            laid.frame(g.a, g.d);
            if !has {
                laid.left = pen + g.left;
                has = true;
            }
            pen += g.adv;
            last_right = pen - g.adv + g.r;
        }
        laid.adv = pen;
        if has {
            laid.right = last_right;
        } else {
            laid.right = 0;
        }
        laid.cw = laid.r - laid.l;
        laid.fence_top = Some(laid.top);
        laid.fence_bot = Some(laid.bot);
        laid
    }

    /// The pen `next` starts at after `prev`, with `leading` true when `prev` starts the row.
    fn next_pen(&self, prev: &Laid, next: &Laid, leading: bool) -> i32 {
        let edge = prev.pen
            + if prev.kind == Kind::Space {
                prev.adv
            } else {
                prev.right
            };
        let natural = prev.pen + prev.adv;
        let constrained = edge + self.scaled(30, self.sizes.full) - next.left;
        if self.flags.tight {
            return constrained;
        }
        match prev.kind {
            Kind::Space | Kind::Align => return natural,
            Kind::Limits => return natural,
            Kind::Inner => return edge + self.scaled(72, self.sizes.full) - next.left,
            _ => {}
        }
        if next.kind == Kind::Inner {
            return edge + self.scaled(72, self.sizes.full) - next.left;
        }
        if prev.kind == Kind::Fence {
            return edge + self.scaled(30, self.sizes.full) - next.left;
        }
        if next.kind == Kind::Fence {
            return edge + self.scaled(77, self.sizes.full) - next.left;
        }
        if prev.kind == Kind::SymOp || next.kind == Kind::SymOp {
            let binary = (prev.kind == Kind::SymOp && prev.cls == Class::Bin)
                || (next.kind == Kind::SymOp && next.cls == Class::Bin);
            let gap = if binary { 84 } else { 108 };
            return edge + self.scaled(gap, self.sizes.full) - next.left;
        }
        if prev.kind == Kind::Big || next.kind == Kind::Big {
            if next.kind == Kind::Big {
                return constrained;
            }
            return match next.kind {
                Kind::Var | Kind::Greek | Kind::Text | Kind::Other | Kind::Accent | Kind::Tmpl => {
                    edge - next.left
                }
                _ => constrained,
            };
        }
        if prev.kind == Kind::Op {
            if leading {
                if prev.cls == Class::Rel {
                    return if next.kind == Kind::Num {
                        constrained
                    } else {
                        natural
                    };
                }
                return if next.kind == Kind::Num {
                    natural
                } else {
                    constrained
                };
            }
            return match next.kind {
                Kind::Var | Kind::Greek | Kind::Op | Kind::Text | Kind::SymOp | Kind::Big => {
                    natural
                }
                Kind::Accent => natural + self.scaled(48, self.sizes.full),
                _ => natural.min(constrained),
            };
        }
        if leading && matches!(prev.kind, Kind::SymOp | Kind::Other | Kind::Slash) {
            return constrained;
        }
        if prev.kind == Kind::Slash {
            return match next.kind {
                Kind::Var | Kind::Greek => edge,
                _ => constrained,
            };
        }
        if prev.kind == Kind::Greek && next.kind != Kind::Greek {
            return edge + self.scaled(18, self.sizes.full) - next.left;
        }
        if next.kind == Kind::Greek && matches!(prev.kind, Kind::Var | Kind::Accent) {
            return edge + self.scaled(18, self.sizes.full) - next.left;
        }
        if prev.kind == Kind::Sqrt {
            return match next.kind {
                Kind::Var | Kind::Greek | Kind::Other | Kind::Text | Kind::Accent => {
                    edge - next.left
                }
                _ => constrained,
            };
        }
        if prev.kind == Kind::Num {
            return if next.kind == Kind::Num {
                natural
            } else {
                constrained
            };
        }
        if matches!(
            prev.kind,
            Kind::Punct | Kind::Delim | Kind::Other | Kind::Text
        ) {
            return if next.kind == Kind::Num {
                constrained
            } else {
                natural
            };
        }
        if matches!(
            prev.kind,
            Kind::Var | Kind::Greek | Kind::Tmpl | Kind::Accent
        ) {
            if matches!(
                next.kind,
                Kind::Var
                    | Kind::Greek
                    | Kind::Other
                    | Kind::Text
                    | Kind::Accent
                    | Kind::Tmpl
                    | Kind::Limits
                    | Kind::Sqrt
            ) {
                if prev.kind == Kind::Tmpl {
                    return if next.kind == Kind::Tmpl || next.kind == Kind::Sqrt {
                        constrained
                    } else {
                        edge - next.left
                    };
                }
                if prev.kind == Kind::Accent {
                    return edge - next.left;
                }
                return natural;
            }
            return constrained;
        }
        constrained
    }

    fn lay_row(&self, items: &[Node], size: i32) -> Laid {
        let (_, row) = self.lay_row_nodes(items, size);
        row
    }

    /// Lays a row and returns its visible items in order, each with its pen set.
    fn lay_row_nodes(&self, items: &[Node], size: i32) -> (Vec<Laid>, Laid) {
        let mut row = Laid::new(Kind::Row, Class::Ord);
        let mut laid: Vec<Laid> = items.iter().map(|item| self.lay(item, size)).collect();
        let mut pen;
        let mut count = 0;
        let mut previous: Option<Laid> = None;
        for node in laid.iter_mut() {
            if node.kind == Kind::Align {
                continue;
            }
            pen = match &previous {
                None => -node.left,
                Some(prev) => self.next_pen(prev, node, count == 1),
            };
            node.pen = pen;
            if node.kind != Kind::Space {
                row.ink(pen + node.l, pen + node.r, node.top, node.bot);
                row.frame(node.a, node.d);
                if let (Some(top), Some(bot)) = (node.fence_top, node.fence_bot) {
                    row.fence_top = Some(row.fence_top.map_or(top, |t| t.max(top)));
                    row.fence_bot = Some(row.fence_bot.map_or(bot, |b| b.min(bot)));
                }
                count += 1;
            }
            previous = Some(node.clone());
        }
        let visible: Vec<&Laid> = laid
            .iter()
            .filter(|n| !matches!(n.kind, Kind::Space | Kind::Align))
            .collect();
        if let (Some(first), Some(last)) = (visible.first(), visible.last()) {
            row.left = first.pen + first.left;
            row.right = last.pen + last.right;
            row.kind = last.kind;
            row.cls = last.cls;
            row.adv = last.pen + last.adv;
            row.face = last.face;
            row.rsb = last.rsb;
            row.italic = last.italic;
            row.ch = last.ch;
        }
        row.cw = row.r - row.l;
        (laid, row)
    }
    // -----------------------------------------------------------------------------------------
    // Scripts
    // -----------------------------------------------------------------------------------------

    fn lay_scripts(&self, scripts: &mt_core::Scripts, size: i32) -> Laid {
        let base = self.lay(&scripts.base, size);
        let mut node = Laid::new(Kind::Tmpl, base.cls);
        node.ink(base.l, base.r, base.top, base.bot);
        node.frame(base.a, base.d);
        node.fence_top = Some(base.top);
        node.fence_bot = Some(base.bot);
        let is_char = matches!(scripts.base, Node::Char(_));
        let pad = self.pad;
        let mut right = base.r.max(base.adv);
        if let Some(sup) = &scripts.sup {
            let s = self.lay(sup, self.sizes.step(size));
            let shift = self.scaled(172, size);
            let anc = if is_char {
                base.rsb + self.scaled(anchor(&base, true), size)
            } else {
                base.right + self.scaled(30, size)
            };
            let off = anc - s.l;
            node.ink(off + s.l, off + s.r, shift + s.top, shift + s.bot);
            node.frame(ceil32(pad + shift + ceil32(s.top.max(0))), 0);
            node.frame(self.scaled(416, size), 0);
            right = right.max(off + s.r + self.scaled(36, size));
            node.sup_top = Some(shift + s.top);
            if template_slot(sup) {
                node.r = node.r.max(off + s.right);
                right = right.max(off + s.right);
            }
        }
        if let Some(sub) = &scripts.sub {
            let s = self.lay(sub, self.sizes.step(size));
            let shift = -self.scaled(99, size);
            let anc = if is_char {
                base.rsb + self.scaled(anchor(&base, false), size)
            } else {
                base.right + self.scaled(30, size)
            };
            let off = anc - s.l;
            node.ink(off + s.l, off + s.r, shift + s.top, shift + s.bot);
            node.frame(0, ceil32(pad - shift - s.bot.min(0)));
            node.frame(0, self.scaled(192, size));
            node.frame(self.scaled(384, size), 0);
            right = right.max(off + s.r + self.scaled(36, size));
            if template_slot(sub) {
                node.r = node.r.max(off + s.right);
                right = right.max(off + s.right);
            }
        }
        node.base_top = Some(base.top);
        node.fence_top = Some(node.top);
        node.fence_bot = Some(node.bot);
        node.right = right;
        node.left = base.l;
        node.adv = right;
        node.cw = right - base.l;
        node
    }

    // -----------------------------------------------------------------------------------------
    // Fractions
    // -----------------------------------------------------------------------------------------

    fn lay_frac(&self, frac: &mt_core::Frac, size: i32) -> Laid {
        if frac.kind == FracKind::Linear {
            let row = vec![
                frac.num.clone(),
                Node::char_with('/', Class::Ord, Font::Upright),
                frac.den.clone(),
            ];
            return self.lay_row(&row, size);
        }
        let num = self.lay_uncentred(&frac.num, size);
        let den = self.lay(&frac.den, size);
        let pad = self.pad;
        let mut node = Laid::new(Kind::Inner, Class::Inner);
        node.is_frac = true;
        if matches!(frac.kind, FracKind::Slash | FracKind::NoBar) {
            let noff = -num.l;
            let doff = num.adv + self.scaled(163, size) - den.l;
            node.ink(noff + num.l, noff + num.r, num.top, num.bot);
            node.frame(num.a, num.d);
            node.ink(doff + den.l, doff + den.r, den.top, den.bot);
            node.frame(den.a, den.d);
            if frac.kind == FracKind::Slash {
                let x0 = num.r + self.scaled(12, size);
                node.ink(
                    x0,
                    x0 + self.scaled(123, size),
                    self.scaled(294, size),
                    -self.scaled(90, size),
                );
                node.frame(
                    ceil32(pad + self.scaled(294, size)),
                    ceil32(pad + self.scaled(90, size)),
                );
            }
            node.left = node.l;
            node.right = node.r;
            node.adv = node.r;
            node.cw = node.r - node.l;
            node.fence_top = Some(node.top);
            node.fence_bot = Some(node.bot);
            return node;
        }
        let nested = size != self.sizes.full;
        let axis = self.scaled(96, size);
        let num_base = if num.kind == Kind::Big {
            self.scaled(198, size)
        } else {
            (axis + self.scaled(if nested { 140 } else { 146 }, size))
                .max(self.scaled(144, size) + self.extent_bottom(&num, size))
        };
        let den_base = (axis - self.scaled(if nested { 390 } else { 396 }, size))
            .min(self.scaled(66, size) - self.extent_top(&den, size));
        let nw = self.content_width(&num, size);
        let dw = self.content_width(&den, size);
        let line = nw.max(dw) + self.scaled(60, size);
        let lc = -line / 2;
        let noff = lc + (line - nw) / 2 - num.l;
        let doff = lc + (line - dw) / 2 - den.l;
        node.ink(lc, lc + line, axis + self.scaled(18, size), axis);
        node.ink(
            noff + num.l,
            noff + num.r,
            num_base + num.top,
            num_base + num.bot,
        );
        node.ink(
            doff + den.l,
            doff + den.r,
            den_base + den.top,
            den_base + den.bot,
        );
        let box_term = if num.kind == Kind::Inner {
            num.a
        } else if num.kind == Kind::Tmpl {
            ceil32(pad + num.top)
        } else {
            0
        };
        let top = self
            .scaled(608, size)
            .max(ceil32(pad + num_base + num.top))
            .max(ceil32(num_base + box_term));
        let bottom = self
            .scaled(384, size)
            .max(ceil32(pad - (den_base + den.bot)));
        node.frame(top, bottom);
        node.left = lc;
        node.right = lc + line;
        node.adv = node.right;
        node.cw = line;
        node.fence_top = Some(node.a - pad);
        node.fence_bot = Some(-(node.d - pad));
        node
    }

    /// The descent a fraction keeps above its rule: a nested fraction's denominator baseline,
    /// otherwise the ink.
    fn extent_bottom(&self, node: &Laid, size: i32) -> i32 {
        if node.is_frac {
            self.scaled(300, size)
        } else {
            -node.bot
        }
    }

    /// The ascent a fraction keeps below its rule: a nested fraction's frame, a scripts node's
    /// superscript, otherwise the ink.
    fn extent_top(&self, node: &Laid, size: i32) -> i32 {
        if node.is_frac {
            self.scaled(544, size)
        } else if node.kind == Kind::Tmpl {
            node.top + self.scaled(30, size)
        } else {
            node.top
        }
    }

    /// The width a fraction centres its slots by.
    fn content_width(&self, node: &Laid, size: i32) -> i32 {
        node.cw
            + if node.kind == Kind::Sqrt {
                self.scaled(36, size)
            } else {
                0
            }
    }

    // -----------------------------------------------------------------------------------------
    // Radicals
    // -----------------------------------------------------------------------------------------

    fn lay_sqrt(&self, sqrt: &mt_core::Sqrt, size: i32) -> Laid {
        let pad = self.pad;
        let mut node = Laid::new(Kind::Sqrt, Class::Ord);
        let mut rad = self.lay(&sqrt.radicand, size);
        if matches!(&sqrt.radicand, Node::Row(items) if items.is_empty()) {
            let width = self.scaled(147, size);
            rad.l = 0;
            rad.r = width;
            rad.top = self.scaled(174, size);
            rad.bot = 0;
        }
        let mut shift = 0;
        if let Some(index) = &sqrt.index {
            let idx = self.lay(index, size);
            let base = self.scaled(151, size) - idx.bot.min(0);
            shift = ((idx.r - idx.l)
                + if idx.kind == Kind::Tmpl {
                    self.scaled(36, size)
                } else {
                    0
                }
                - self.scaled(158, size))
            .max(0);
            node.ink(0, idx.r - idx.l, base + idx.top, base + idx.bot);
            if matches!(index, Node::Char(_)) {
                node.frame(self.scaled(512, size) + ceil32(-idx.bot.min(0)), 0);
            } else if matches!(index, Node::Frac(_) | Node::Fence(_) | Node::Matrix(_)) {
                node.frame(ceil32(base + idx.a), 0);
            } else {
                node.frame(ceil32(pad + base + idx.top), 0);
            }
        }
        let content = shift + self.scaled(260, size) - rad.l;
        let top = if rad.kind == Kind::Inner {
            self.scaled(369, size).max(rad.a + 2)
        } else {
            let base_top = rad.base_top.unwrap_or(rad.top);
            let mut top = self.scaled(369, size).max(ceil32(pad + base_top) + 2);
            if let Some(sup_top) = rad.sup_top {
                top = top.max(sup_top + self.scaled(92, size));
            }
            top
        };
        let bottom = rad.bot - self.scaled(30, size);
        let line_end = content
            + rad.r
            + if rad.kind == Kind::Tmpl {
                self.scaled(36, size)
            } else {
                0
            }
            + self.scaled(30, size);
        node.ink(0, line_end, top, bottom);
        node.ink(content + rad.l, content + rad.r, rad.top, rad.bot);
        node.frame(ceil32(pad + top), ceil32(pad - bottom));
        node.left = 0;
        node.right = line_end;
        node.adv = line_end;
        node.cw = line_end;
        node.fence_top = Some(rad.top);
        node.fence_bot = Some(rad.bot);
        node
    }

    // -----------------------------------------------------------------------------------------
    // Large operators, limits and labelled arrows
    // -----------------------------------------------------------------------------------------

    fn lay_tight(&self, node: &Node, size: i32) -> Laid {
        let inner = Ctx {
            sizes: self.sizes,
            pad: self.pad,
            flags: Flags {
                tight: true,
                no_axis: self.flags.no_axis,
            },
        };
        inner.lay(node, size)
    }

    /// Lays a slot whose large operators keep their own baseline, as a fraction's numerator.
    fn lay_uncentred(&self, node: &Node, size: i32) -> Laid {
        let inner = Ctx {
            sizes: self.sizes,
            pad: self.pad,
            flags: Flags {
                tight: false,
                no_axis: true,
            },
        };
        inner.lay(node, size)
    }
    fn lay_big(&self, big: &mt_core::BigOp, size: i32) -> Laid {
        let pad = self.pad;
        let text_base = matches!(big.base, Node::Text(_));
        let glyph_size = if text_base {
            size
        } else if size < self.sizes.full {
            self.sizes.sub_symbol
        } else {
            self.sizes.symbol
        };
        let g = self.lay(&big.base, glyph_size);
        let axis = self.scaled(96, size);
        let yb = if text_base || self.flags.no_axis {
            0
        } else {
            axis - (g.top + g.bot) / 2
        };
        let mut node = Laid::new(if text_base { Kind::Text } else { Kind::Big }, Class::Op);
        node.ink(g.l, g.r, yb + g.top, yb + g.bot);
        node.frame(ceil32(pad + yb + g.top), ceil32(pad - (yb + g.bot)));
        node.fence_top = Some(yb + g.top);
        node.fence_bot = Some(yb + g.bot);
        let mut right = g.r;
        let mut left = g.l;
        let is_integral = matches!(&big.base, Node::Char(c) if is_integral_sign(c.ch));
        let centre = (g.l + g.r) / 2;
        let step = self.sizes.step(size);
        if big.limits || !is_integral {
            if let Some(sup) = &big.sup {
                let s = self.lay_tight(sup, step);
                let base_top = if text_base {
                    self.scaled(350, size)
                } else {
                    yb + g.top + self.scaled(56, size)
                };
                let shift = base_top - s.bot.min(0);
                let off = centre - (s.l + s.r) / 2;
                node.ink(off + s.l, off + s.r, shift + s.top, shift + s.bot);
                node.frame(ceil32(shift + ceil32(s.top + self.scaled(96, size))), 0);
                if shift + s.bot < 0 {
                    node.frame(0, ceil32(pad - (shift + s.bot)));
                }
                right = right.max(off + s.r);
                left = left.min(off + s.l);
            }
            if let Some(sub) = &big.sub {
                let s = self.lay_tight(sub, step);
                let shift = (yb + g.bot) - self.scaled(84, size) - self.scaled(140, size);
                let off = centre - (s.l + s.r) / 2;
                node.ink(off + s.l, off + s.r, shift + s.top, shift + s.bot);
                node.frame(0, ceil32(pad - (shift + s.bot)));
                node.frame(self.scaled(384, size), 0);
                right = right.max(off + s.r);
                left = left.min(off + s.l);
            }
        } else {
            if let Some(sup) = &big.sup {
                let s = self.lay_tight(sup, step);
                let shift = self.scaled(290, size);
                let off = g.r + self.scaled(48, size) - s.l;
                node.ink(off + s.l, off + s.r, shift + s.top, shift + s.bot);
                node.frame(ceil32(pad + yb + g.top + self.scaled(96, size)), 0);
                if shift + s.bot < 0 {
                    node.frame(0, ceil32(pad - (shift + s.bot)));
                }
                right = right.max(off + s.r);
            }
            if let Some(sub) = &big.sub {
                let s = self.lay_tight(sub, step);
                let shift = -self.scaled(210, size);
                let off = g.r - self.scaled(9, size) - s.l;
                node.ink(off + s.l, off + s.r, shift + s.top, shift + s.bot);
                node.frame(0, ceil32(pad - (shift + s.bot)));
                right = right.max(off + s.r);
            }
        }
        node.left = left;
        node.right = right;
        node.adv = right;
        node.cw = right - left;
        if text_base {
            if big.sub.is_some() || big.sup.is_some() {
                node.kind = Kind::Limits;
                node.adv = right.max(g.pen + g.r) + self.scaled(84, size);
            } else {
                node.adv = g.pen + g.adv;
            }
        }
        node
    }

    fn lay_limits(&self, limits: &mt_core::Limits, size: i32) -> Laid {
        let pad = self.pad;
        let base = self.lay(&limits.base, size);
        let mut node = Laid::from(&base, base.kind);
        node.fence_top = Some(base.top);
        node.fence_bot = Some(base.bot);
        let centre = (base.l + base.r) / 2;
        let mut left = base.l;
        let mut right = base.r;
        let step = self.sizes.step(size);
        if let Some(over) = &limits.over {
            let s = self.lay_tight(over, step);
            let shift = self.scaled(350, size) - s.bot.min(0);
            let off = centre - (s.l + s.r) / 2;
            node.ink(off + s.l, off + s.r, shift + s.top, shift + s.bot);
            node.frame(ceil32(shift + ceil32(s.top + self.scaled(96, size))), 0);
            left = left.min(off + s.l);
            right = right.max(off + s.r);
        }
        if let Some(under) = &limits.under {
            let s = self.lay_tight(under, step);
            let gap = if matches!(limits.base, Node::Char(_)) {
                self.scaled(120, size)
            } else {
                self.scaled(84, size)
            };
            let shift = base.bot - gap - s.top;
            let off = centre - (s.l + s.r) / 2;
            node.ink(off + s.l, off + s.r, shift + s.top, shift + s.bot);
            node.frame(0, ceil32(pad - (shift + s.bot)));
            node.frame(self.scaled(384, size), 0);
            left = left.min(off + s.l);
            right = right.max(off + s.r);
        }
        node.left = left;
        node.right = right;
        node.cw = right - left;
        if limits.over.is_some() || limits.under.is_some() {
            node.kind = Kind::Limits;
            node.adv = right.max(base.pen + base.r) + self.scaled(84, size);
        } else {
            node.adv = base.pen + base.adv;
        }
        node
    }

    // -----------------------------------------------------------------------------------------
    // Accents
    // -----------------------------------------------------------------------------------------

    fn lay_accent(&self, accent: &mt_core::Accent, size: i32) -> Laid {
        let pad = self.pad;
        let base = self.lay(&accent.base, size);
        let kind = accent.kind;
        if matches!(
            kind,
            AccentKind::Bar
                | AccentKind::Line
                | AccentKind::Strike
                | AccentKind::StrikeUp
                | AccentKind::StrikeDown
                | AccentKind::CrossStrike
                | AccentKind::JointStatus
        ) {
            let mut node = Laid::from(&base, Kind::Accent);
            node.fence_top = Some(base.top);
            node.fence_bot = Some(base.bot);
            let strike = matches!(
                kind,
                AccentKind::Strike
                    | AccentKind::StrikeUp
                    | AccentKind::StrikeDown
                    | AccentKind::CrossStrike
            );
            let stroke = self.scaled(15, size);
            let y = if accent.under {
                -self.scaled(68, size)
            } else if strike {
                self.scaled(96, size)
            } else {
                self.scaled(357, size)
            };
            if accent.under {
                node.ink(base.l, base.r, y, y - stroke);
                node.frame(0, ceil32(pad - (y - stroke)));
                node.frame(self.scaled(384, size), 0);
            } else {
                node.ink(base.l, base.r, y + stroke, y);
                node.frame(ceil32(pad + y + stroke), 0);
            }
            node.right = base.r;
            node.adv = node.right;
            node.cw = node.right - node.left;
            return node;
        }
        let mut node = Laid::from(&base, base.kind);
        node.fence_top = Some(base.top);
        node.fence_bot = Some(base.bot);
        if kind == AccentKind::DoubleDot {
            let (face, italic, code) = (Face::Extra, false, u32::from(b'&'));
            if let Some(m) = metric(face, italic, code) {
                let m = m.at(size);
                let shift = self.scaled(18, size);
                for k in 0..2 {
                    let pen = base.pen - self.scaled(8, size) + k * self.scaled(84, size);
                    node.ink(
                        pen + i32::from(m.left),
                        pen + i32::from(m.right),
                        shift + i32::from(m.top),
                        base.bot,
                    );
                }
                node.frame(ceil32(pad + shift + i32::from(m.top)), 0);
            }
            return node;
        }
        let wide = matches!(kind, AccentKind::Hat | AccentKind::WideHat)
            && !matches!(accent.base, Node::Char(_));
        if wide {
            let width = base.r - base.l;
            let glyph_size =
                self.scaled(403, size) + (width - self.scaled(366, size)) * 1106 / 1000;
            let top = base.top + glyph_size * 105 / 100;
            node.ink(base.l, base.r, top, base.bot);
            node.frame(ceil32(pad + top), 0);
            return node;
        }
        if let Some((face, code)) = accent_glyph(kind) {
            if let Some(m) = metric(face, false, code) {
                let m = m.at(size);
                let shift = self.scaled(18, size);
                let centre = (base.l + base.r) / 2;
                let pen = centre - (i32::from(m.left) + i32::from(m.right)) / 2;
                node.ink(
                    base.l.min(pen + i32::from(m.left)),
                    base.r.max(pen + i32::from(m.right)),
                    base.top.max(shift + i32::from(m.top)),
                    base.bot,
                );
                node.frame(ceil32(pad + shift + i32::from(m.top)), 0);
            }
        }
        node
    }

    // -----------------------------------------------------------------------------------------
    // Fences
    // -----------------------------------------------------------------------------------------

    fn lay_fence(&self, fence: &mt_core::Fence, size: i32) -> Laid {
        let body = self.lay(&fence.body, size);
        let pad = self.pad;
        let mut node = Laid::new(Kind::Fence, Class::Inner);
        let top_ink = body.fence_top.unwrap_or(body.top);
        let bottom_ink = body.fence_bot.unwrap_or(body.bot);
        let half = if body.kind == Kind::Inner {
            self.scaled(229, size)
                .max(body.a - pad - self.scaled(76, size))
        } else {
            self.scaled(229, size).max(top_ink - self.scaled(50, size))
        }
        .max(-bottom_ink + self.scaled(126, size));
        let axis = self.scaled(96, size);
        let top = axis + half;
        let bottom = axis - half;
        let assembled = half > self.scaled(350, size);
        let open = delim_name(fence.open);
        let close = delim_name(fence.close);
        let mut content_start = 0;
        let mut has_close = false;
        if let Some(d) = open {
            let (lsb, reach, _, _) = fence_geometry(d, assembled, self, size);
            node.ink(lsb, lsb + self.scaled(60, size), top, bottom);
            content_start = reach;
        }
        let content_offset = content_start - body.l;
        node.ink(
            content_offset + body.l,
            content_offset + body.r,
            body.top,
            body.bot,
        );
        let content_end = content_offset
            + body.r
            + if body.kind == Kind::Tmpl {
                self.scaled(36, size)
            } else {
                0
            };
        let close_pen;
        if let Some(d) = close {
            let (_, _, lead, rsb) = fence_geometry(d, assembled, self, size);
            close_pen = content_end + lead;
            node.ink(close_pen, close_pen + rsb, top, bottom);
            has_close = true;
        } else {
            close_pen = content_end;
        }
        node.frame(ceil32(pad + top), ceil32(pad - bottom));
        node.left = node.l;
        node.right = if has_close {
            close_pen + self.scaled(if assembled { 150 } else { 165 }, size)
        } else {
            node.r
        };
        node.adv = node.right;
        node.cw = node.r - node.l;
        node.fence_top = Some(top);
        node.fence_bot = Some(bottom);
        node
    }

    // -----------------------------------------------------------------------------------------
    // Matrices
    // -----------------------------------------------------------------------------------------

    fn lay_matrix(&self, matrix: &mt_core::Matrix, size: i32) -> Laid {
        if matches!(
            matrix.kind,
            MatrixKind::Aligned | MatrixKind::Array | MatrixKind::Pile
        ) {
            return self.lay_aligned(matrix, size);
        }
        let pad = self.pad;
        let mut node = Laid::new(Kind::Inner, Class::Inner);
        let rows: Vec<Vec<Laid>> = matrix
            .rows
            .iter()
            .map(|row| row.iter().map(|cell| self.lay(cell, size)).collect())
            .collect();
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0; columns];
        for row in &rows {
            for (index, cell) in row.iter().enumerate() {
                widths[index] = widths[index].max(cell.cw);
            }
        }
        let gap = self.scaled(384, size);
        let boxes: Vec<(i32, i32)> = rows
            .iter()
            .map(|cells| {
                cells
                    .iter()
                    .fold((0, 0), |(a, d), c| (a.max(c.a), d.max(c.d)))
            })
            .collect();
        let mut baselines = vec![0; rows.len()];
        for i in 1..rows.len() {
            let step = self
                .scaled(576, size)
                .max(boxes[i - 1].1 + self.scaled(32, size) + boxes[i].0);
            baselines[i] = baselines[i - 1] - step;
        }
        let short = boxes
            .iter()
            .all(|(a, d)| *a <= self.scaled(384, size) && *d <= self.scaled(160, size));
        let count = rows.len() as i32;
        let mut shift = 0;
        if short {
            shift = self.scaled(288, size) * (count - 1)
                - if count % 2 == 0 {
                    self.scaled(6, size)
                } else {
                    0
                };
        }
        for (i, cells) in rows.iter().enumerate() {
            let mut cx = 0;
            for (j, cell) in cells.iter().enumerate() {
                let offset = if matrix.kind == MatrixKind::Cases {
                    cx + (widths[j] - cell.cw) / 2
                } else {
                    cx + (widths[j] - cell.cw)
                };
                let ox = offset - cell.l;
                let oy = shift + baselines[i];
                node.ink(ox + cell.l, ox + cell.r, oy + cell.top, oy + cell.bot);
                cx += widths[j] + gap;
            }
        }
        node.frame(ceil32(pad + node.top), ceil32(pad - node.bot));
        if short {
            node.frame(
                self.scaled(384, size) + self.scaled(288, size) * (count - 1)
                    - if count % 2 == 0 {
                        self.scaled(32, size)
                    } else {
                        0
                    },
                self.scaled(160, size) + self.scaled(288, size) * (count - 1),
            );
        }
        node.left = node.l;
        node.right = node.r;
        node.adv = node.r;
        node.cw = node.r - node.l;
        if let Some((open, close)) = matrix.delims {
            return self.fence_around(open, close, &node, size);
        }
        node
    }

    /// Lays a fence around an already laid body.
    fn fence_around(&self, open: Delim, close: Delim, body: &Laid, size: i32) -> Laid {
        let pad = self.pad;
        let mut node = Laid::new(Kind::Fence, Class::Inner);
        let half = self
            .scaled(229, size)
            .max(body.a - pad - self.scaled(76, size))
            .max(-body.bot + self.scaled(126, size));
        let axis = self.scaled(96, size);
        let top = axis + half;
        let bottom = axis - half;
        let assembled = half > self.scaled(350, size);
        let mut content_start = 0;
        if let Some(d) = delim_name(open) {
            let (lsb, reach, _, _) = fence_geometry(d, assembled, self, size);
            node.ink(lsb, lsb + self.scaled(60, size), top, bottom);
            content_start = reach;
        }
        let content_offset = content_start - body.l;
        node.ink(
            content_offset + body.l,
            content_offset + body.r,
            body.top,
            body.bot,
        );
        let content_end = content_offset + body.r;
        let mut close_pen = content_end;
        let mut has_close = false;
        if let Some(d) = delim_name(close) {
            let (_, _, lead, rsb) = fence_geometry(d, assembled, self, size);
            close_pen = content_end + lead;
            node.ink(close_pen, close_pen + rsb, top, bottom);
            has_close = true;
        }
        node.frame(ceil32(pad + top), ceil32(pad - bottom));
        node.left = node.l;
        node.right = if has_close {
            close_pen + self.scaled(if assembled { 150 } else { 165 }, size)
        } else {
            node.r
        };
        node.adv = node.right;
        node.cw = node.r - node.l;
        node.fence_top = Some(top);
        node.fence_bot = Some(bottom);
        node
    }

    /// An alignment environment: each line is laid as a row and the lines are shifted to share
    /// the alignment point, then stacked like a matrix.
    fn lay_aligned(&self, matrix: &mt_core::Matrix, size: i32) -> Laid {
        let pad = self.pad;
        let mut node = Laid::new(Kind::Inner, Class::Inner);
        // Every cell's items form one line, an alignment point between the cells.
        let rows: Vec<Vec<Node>> = matrix
            .rows
            .iter()
            .map(|row| {
                let mut items = Vec::new();
                for (index, cell) in row.iter().enumerate() {
                    if index > 0 {
                        items.push(Node::Align);
                    }
                    match cell {
                        Node::Row(items_of_cell) => items.extend(items_of_cell.iter().cloned()),
                        other => items.push(other.clone()),
                    }
                }
                items
            })
            .collect();
        let laid: Vec<Laid> = rows.iter().map(|row| self.lay_row(row, size)).collect();
        let mut anchors = Vec::with_capacity(rows.len());
        for row in &rows {
            anchors.push(self.align_x(row, size).unwrap_or(0));
        }
        let target = anchors.iter().copied().max().unwrap_or(0);
        let count = laid.len() as i32;
        let shift = self.scaled(288, size) * (count - 1)
            - if count % 2 == 0 {
                self.scaled(6, size)
            } else {
                0
            };
        for (i, row) in laid.iter().enumerate() {
            let oy = shift - i as i32 * self.scaled(576, size);
            let ox = target - anchors[i];
            node.ink(ox + row.l, ox + row.r, oy + row.top, oy + row.bot);
        }
        node.frame(ceil32(pad + node.top), ceil32(pad - node.bot));
        if laid
            .iter()
            .all(|row| row.a <= self.scaled(384, size) && row.d <= self.scaled(160, size))
        {
            node.frame(
                self.scaled(384, size) + self.scaled(288, size) * (count - 1)
                    - if count % 2 == 0 {
                        self.scaled(32, size)
                    } else {
                        0
                    },
                self.scaled(160, size) + self.scaled(288, size) * (count - 1),
            );
        }
        node.left = node.l;
        node.right = node.r;
        node.adv = node.r;
        node.cw = node.r - node.l;
        if let Some((open, close)) = matrix.delims {
            return self.fence_around(open, close, &node, size);
        }
        node
    }

    /// The ink left of the first item after the alignment point, in row coordinates.
    fn align_x(&self, items: &[Node], size: i32) -> Option<i32> {
        let index = items.iter().position(|item| matches!(item, Node::Align))? + 1;
        let node = items.get(index)?;
        if matches!(node, Node::Space(_)) {
            return None;
        }
        let laid = self.lay(node, size);
        let before = items[..index]
            .iter()
            .filter(|item| !matches!(item, Node::Align | Node::Space(_)))
            .count();
        if before == 0 {
            return Some(laid.l);
        }
        let (prefix_nodes, _) = self.lay_row_nodes(&items[..index], size);
        let last = prefix_nodes
            .iter()
            .rev()
            .find(|n| !matches!(n.kind, Kind::Space | Kind::Align))?;
        let pen = self.next_pen(last, &laid, before == 1 && last.kind == Kind::Op);
        Some(pen + laid.l)
    }
    // -----------------------------------------------------------------------------------------
    // Styled subtrees
    // -----------------------------------------------------------------------------------------

    fn lay_styled(&self, styled: &mt_core::Styled, size: i32) -> Laid {
        let mut new_size = styled.style.map_or(size, |style| self.size_for(style));
        let body = match &styled.font {
            Some(font) => apply_font(&styled.body, *font),
            None => styled.body.clone(),
        };
        if let Some(size) = &styled.size {
            new_size = match size {
                Size::Delta(delta) => (new_size + delta).max(256),
                Size::Points(points) => *points,
                _ => new_size,
            };
        }
        let mut node = self.lay(&body, new_size);
        if let Some(nudge) = &styled.nudge {
            let dx = nudge.dx;
            let dy = nudge.dy;
            if dx != 0 || dy != 0 {
                let pad = self.pad;
                node.l += dx;
                node.r += dx;
                node.left += dx;
                node.right += dx;
                node.adv += dx;
                node.top += dy;
                node.bot += dy;
                node.a = 0;
                node.d = 0;
                node.frame(Laid::ascent(pad, node.top), Laid::descent(pad, node.bot));
            }
        }
        node
    }

    fn size_for(&self, style: mt_core::MathStyle) -> i32 {
        match style {
            mt_core::MathStyle::Script => self.sizes.script,
            mt_core::MathStyle::ScriptScript => self.sizes.sub_script,
            mt_core::MathStyle::Symbol => self.sizes.symbol,
            mt_core::MathStyle::SubSymbol => self.sizes.sub_symbol,
            mt_core::MathStyle::User2 => {
                (11.45 * 32.0 * f64::from(self.sizes.full) / 384.0).round() as i32
            }
            _ => self.sizes.full,
        }
    }
}

fn template_slot(node: &Node) -> bool {
    matches!(
        node,
        Node::Scripts(_) | Node::Frac(_) | Node::Sqrt(_) | Node::Fence(_) | Node::Matrix(_)
    )
}

/// The reference glyph an accent draws over its base.
fn accent_glyph(kind: AccentKind) -> Option<(Face, u32)> {
    Some(match kind {
        AccentKind::Hat | AccentKind::WideHat => (Face::Times, 0x2C6),
        AccentKind::Tilde | AccentKind::WideTilde => (Face::Times, 0x2DC),
        AccentKind::Dot => (Face::Extra, u32::from(b'&')),
        AccentKind::DoubleDot => (Face::Extra, 0x22),
        AccentKind::Check => (Face::Times, 0x2C7),
        AccentKind::Breve => (Face::Times, 0x2D8),
        AccentKind::Acute => (Face::Times, 0xB4),
        AccentKind::Grave => (Face::Times, 0x60),
        AccentKind::Circle => (Face::Times, 0x2DA),
        AccentKind::Vector => (Face::Extra, 0x7E),
        _ => return None,
    })
}

/// The shape family a delimiter is drawn from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DelimKind {
    Paren,
    Bracket,
    Brace,
}

fn delim_name(delim: Delim) -> Option<DelimKind> {
    match delim {
        Delim::Brace => Some(DelimKind::Brace),
        Delim::Bracket | Delim::Floor | Delim::Ceil => Some(DelimKind::Bracket),
        Delim::None => None,
        _ => Some(DelimKind::Paren),
    }
}

/// The geometry of a fence glyph at the default size: the left bearing of the opening glyph, the
/// distance from the opening pen to the content's ink, the distance from the content's end to the
/// closing pen, and the right bearing of the closing glyph.
fn fence_geometry(delim: DelimKind, assembled: bool, ctx: &Ctx, size: i32) -> (i32, i32, i32, i32) {
    let (lsb, reach, lead, rsb) = match (delim, assembled) {
        (DelimKind::Paren, false) => (18, 165, 38, 109),
        (DelimKind::Bracket, false) => (40, 153, 26, 109),
        (DelimKind::Brace, false) => (36, 189, -4, 170),
        (DelimKind::Paren, true) => (18, 206, 56, 132),
        (DelimKind::Bracket, true) => (0, 170, 32, 144),
        (DelimKind::Brace, true) => (6, 206, 32, 168),
    };
    (
        ctx.scaled(lsb, size),
        ctx.scaled(reach, size),
        ctx.scaled(lead, size),
        if assembled {
            ctx.scaled(rsb, size)
        } else {
            ctx.scaled(109, size)
        },
    )
}

/// The node with `font` substituted for the face of every character and text run in every slot,
/// the substitution the MTEF writer folds onto the characters before it writes them, so the
/// frame is measured with the faces MathType reads back. A class override has no record in the
/// stream and is left alone here as well: MathType spaces the characters by their own classes.
fn apply_font(body: &Node, font: Font) -> Node {
    let mut copy = match body {
        Node::Char(character) => Node::Char(Char::new(character.ch, character.class, font)),
        Node::Text(run) => Node::Text(Box::new(mt_core::TextRun {
            text: run.text.clone(),
            font,
        })),
        _ => body.clone(),
    };
    for index in 0..copy.slot_count() {
        if let Some(slot) = copy.slot_mut(index) {
            *slot = apply_font(slot, font);
        }
    }
    copy
}

// ---------------------------------------------------------------------------------------------

/// The frame MathType 7 gives `math` when it typesets the equation at a full size of `points`.
///
/// The frame is the ink bounding box padded by 2 pt on every side, with the width, the ascent and
/// the descent each rounded up to whole points; the height is the ascent plus the descent. The
/// result is in 1/32 pt, the unit of [`ObjectBox`].
///
/// ```
/// use mt_core::{Math, Node};
/// use mt_layout::object_box;
///
/// let math = Math::new(Node::row([Node::variable('x')]));
/// let frame = object_box(&math, 12.0);
/// assert_eq!(frame.width % 32, 0);
/// assert_eq!(frame.height % 32, 0);
/// assert_eq!(frame.depth % 32, 0);
/// ```
pub fn object_box(math: &Math, points: f64) -> ObjectBox {
    let ctx = Ctx::new(points);
    let node = ctx.lay(&math.body, ctx.sizes.full);
    let ascent = ceil32(node.a);
    let descent = ceil32(node.d);
    ObjectBox {
        width: ceil32(128 + node.r - node.l),
        height: ascent + descent,
        depth: descent,
    }
}

#[cfg(test)]
mod tests {
    use super::{ObjectBox, object_box};

    /// The frames MathType 7 gave these equations at the default preferences, measured in 1/32 pt
    /// from the objects it saved: scripts, fractions, radicals, fences, matrices, accents, large
    /// operators, function names and the gaps between atoms.
    const MEASURED: &[(&str, (i32, i32, i32))] = &[
        ("x_0", (416, 576, 192)),
        ("x^2", (448, 512, 96)),
        ("x_0^2", (448, 608, 192)),
        ("P_m", (480, 576, 192)),
        ("C_p", (512, 608, 224)),
        ("x_{\\alpha}", (448, 576, 192)),
        ("x^{\\alpha}", (480, 512, 96)),
        ("x_{\\beta}", (480, 608, 224)),
        ("x_a^b", (448, 608, 192)),
        ("x^{ab} y", (800, 576, 160)),
        ("x^{10}", (544, 512, 96)),
        ("x^{2^3}", (544, 576, 96)),
        ("x_{i_1}", (448, 608, 224)),
        ("(x)_0", (672, 576, 192)),
        ("\\frac{P_m}{2}", (576, 992, 384)),
        ("\\frac{A_0}{2}", (576, 992, 384)),
        ("\\frac{1}{x_0}", (512, 1088, 480)),
        ("\\sqrt{x^2}", (768, 640, 128)),
        ("\\sqrt{x_0}", (736, 672, 224)),
        ("\\sqrt[3]{x}", (608, 672, 128)),
        ("\\sqrt[n]{x}", (608, 672, 128)),
        ("\\sqrt[\\frac{a}{b}]{x}", (704, 1216, 128)),
        ("\\sin^2 x", (832, 704, 96)),
        ("\\prod_{i=1}^n i", (672, 1088, 448)),
        ("\\sum_{i=1}^n i", (608, 1088, 448)),
        ("\\int_0^1 x dx", (928, 832, 288)),
        ("\\lim_{x\\to 0} x", (864, 704, 320)),
        ("\\lim^n x", (864, 704, 96)),
        ("\\lim_{n} x", (864, 704, 320)),
        ("\\overset{a}{b}", (320, 704, 96)),
        ("\\underset{a}{b}", (320, 704, 320)),
        ("\\frac{a}{b}", (384, 992, 384)),
        ("\\frac{1}{2}", (384, 992, 384)),
        ("\\frac{a+b}{c}", (800, 992, 384)),
        ("\\frac{a}{b+c}", (768, 992, 384)),
        ("\\frac{x^2}{y}", (544, 1120, 448)),
        ("\\frac{x}{y^2}", (576, 1056, 448)),
        ("\\frac{\\frac{a}{b}}{c}", (448, 1440, 384)),
        ("\\frac{a}{\\frac{b}{c}}", (416, 1472, 864)),
        ("\\frac{\\frac{a}{b}}{\\frac{c}{d}}", (480, 1920, 864)),
        ("\\frac{a+b+c}{d}", (1216, 992, 384)),
        ("\\frac{a}{b+c+d}", (1216, 992, 384)),
        ("\\frac{1}{2}x", (608, 992, 384)),
        ("x\\frac{a}{b}", (640, 992, 384)),
        ("\\frac{\\sum}{x}", (576, 1088, 384)),
        ("\\frac{\\int}{.}", (352, 1184, 384)),
        ("\\sqrt{x}", (608, 576, 128)),
        ("\\sqrt{a+b}", (1024, 576, 128)),
        ("\\sqrt{a+b+c}", (1440, 576, 128)),
        ("\\sqrt{\\frac{a}{b}}", (672, 1120, 416)),
        ("\\sqrt{x}+1", (960, 576, 128)),
        ("\\sqrt{x^2+1}", (1120, 640, 128)),
        ("\\sqrt[a]{x}", (640, 672, 128)),
        ("\\sqrt[A]{x}", (672, 640, 128)),
        ("\\sqrt[g]{x}", (672, 736, 128)),
        ("\\sqrt[x^2]{x}", (800, 704, 128)),
        ("\\sqrt[3]{x^2}", (768, 672, 128)),
        ("\\sqrt[x]{x}", (608, 672, 128)),
        ("\\left(x\\right)", (608, 640, 224)),
        ("\\left(x^2\\right)", (768, 704, 256)),
        ("\\left(x_0\\right)", (736, 640, 224)),
        ("\\left(x^{x^2}\\right)", (896, 832, 320)),
        ("\\left(\\frac{a}{b}\\right)", (768, 1088, 448)),
        ("\\left(\\frac{x^2}{y}\\right)", (928, 1216, 512)),
        ("\\left[x\\right]", (576, 640, 224)),
        ("\\left[x+1\\right]", (928, 640, 224)),
        (
            "\\left(\\frac{a}{b}+\\frac{c}{d}\\right)",
            (1376, 1088, 448),
        ),
        ("\\binom{a}{b}", (960, 640, 224)),
        ("\\left[\\frac{a}{b}\\right]", (736, 1088, 448)),
        ("\\left\\{\\frac{a}{b}\\right\\}", (768, 1088, 448)),
        ("\\left(x\\right)y", (896, 640, 224)),
        ("x\\left(y\\right)", (896, 640, 224)),
        ("\\begin{matrix}a&b\\\\c&d\\end{matrix}", (928, 1088, 448)),
        (
            "\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}",
            (1280, 1152, 480),
        ),
        ("\\begin{cases}a&b\\\\c&d\\end{cases}", (1120, 1152, 480)),
        ("\\begin{matrix}g&b\\\\c&y\\end{matrix}", (928, 1088, 448)),
        ("\\begin{matrix}a\\\\b\\\\c\\end{matrix}", (320, 1696, 736)),
        ("\\begin{matrix}a&b\\end{matrix}", (864, 544, 160)),
        (
            "\\begin{aligned}a&=b\\\\c&=d\\end{aligned}",
            (768, 1088, 448),
        ),
        (
            "\\left[\\begin{matrix}a&b\\\\c&d\\end{matrix}\\right]",
            (1248, 1152, 480),
        ),
        ("\\hat{x}", (320, 448, 96)),
        ("\\hat{ab}", (512, 864, 96)),
        ("\\hat{x+y}", (736, 1152, 160)),
        ("\\tilde{x}", (320, 448, 96)),
        ("\\dot{x}", (320, 448, 96)),
        ("\\ddot{x}", (320, 448, 96)),
        ("\\bar{x}", (320, 544, 96)),
        ("\\overline{x}", (320, 544, 96)),
        ("\\underline{x}", (320, 544, 160)),
        ("\\overline{a+b}", (736, 544, 96)),
        ("\\overline{x+y}", (736, 608, 160)),
        ("\\hat{x}y", (480, 512, 160)),
        ("\\bar{x}+y", (736, 608, 160)),
        ("a+b", (736, 448, 96)),
        ("a-b", (640, 448, 96)),
        ("a*b", (704, 448, 96)),
        ("a\\times b", (800, 448, 96)),
        ("a\\pm b", (864, 448, 96)),
        ("a\\cdot b", (704, 448, 96)),
        ("a\\le b", (896, 448, 96)),
        ("a\\to b", (1056, 448, 96)),
        ("a=b", (736, 448, 96)),
        ("x+1", (672, 448, 96)),
        ("2x", (512, 448, 96)),
        ("x2", (512, 448, 96)),
        ("\\alpha 2", (576, 448, 96)),
        ("\\alpha x", (576, 352, 96)),
        ("x\\alpha", (576, 352, 96)),
        ("\\alpha+\\beta", (864, 512, 160)),
        ("-x", (448, 352, 96)),
        ("+x", (544, 416, 96)),
        ("-1", (384, 416, 64)),
        ("(x)", (544, 512, 160)),
        ("[a+b]", (960, 512, 160)),
        ("x(y)", (768, 512, 160)),
        ("x,y", (608, 416, 160)),
        ("x!y", (608, 512, 160)),
        ("x.y", (576, 416, 160)),
        ("\\sin x", (736, 448, 96)),
        ("\\sin(x)", (992, 512, 160)),
        ("\\sin 2", (768, 448, 96)),
        ("\\sin + x", (960, 448, 96)),
        ("\\log_a x", (864, 768, 384)),
        ("\\cos x", (800, 352, 96)),
        ("\\ln x", (576, 448, 96)),
        ("x\\sin y", (928, 512, 160)),
        ("\\sum x", (704, 640, 224)),
        ("x\\sum", (736, 640, 224)),
        ("\\int x", (480, 704, 256)),
        ("x\\int y", (704, 704, 256)),
        ("\\text{abc}", (640, 448, 96)),
        ("\\text{ab}+x", (864, 448, 96)),
        ("x\\cdot x", (704, 352, 96)),
        ("a\\in b", (864, 448, 96)),
        ("x^2 1", (608, 512, 96)),
        ("x^2\\alpha", (704, 512, 96)),
        ("x^2\\sin x", (1088, 512, 96)),
        ("x^2\\sqrt{y}", (992, 640, 192)),
        ("x^2\\frac{a}{b}", (800, 992, 384)),
        ("x^2+\\sqrt{y}", (1216, 640, 192)),
        ("\\sqrt{x}y", (800, 608, 160)),
        ("x+\\sqrt{y}", (1056, 640, 192)),
        ("\\sqrt{x}+1", (960, 576, 128)),
        ("\\sqrt{x}\\sqrt{y}", (1120, 640, 192)),
        ("\\frac{a}{b}x", (640, 992, 384)),
        ("\\frac{a}{b}1", (544, 992, 384)),
        ("\\frac{a}{b}+\\frac{c}{d}", (992, 992, 384)),
        ("(\\frac{a}{b})", (736, 992, 384)),
        ("\\sum_i x", (704, 864, 448)),
        ("\\sum_{i=1}^n x", (704, 1088, 448)),
    ];

    fn frame(source: &str, points: f64) -> ObjectBox {
        object_box(&mt_tex::parse(source).unwrap(), points)
    }

    #[test]
    fn the_frame_is_the_one_mathtype_gives_the_equation() {
        for (source, expected) in MEASURED {
            let frame = frame(source, 12.0);
            assert_eq!(
                (frame.width, frame.height, frame.depth),
                *expected,
                "{source}"
            );
        }
    }

    #[test]
    fn the_frame_scales_with_the_full_size() {
        for (source, _) in MEASURED.iter().step_by(7) {
            let small = frame(source, 12.0);
            let large = frame(source, 24.0);
            // Every measured constant doubles with the type sizes; the 2 pt padding does not, so
            // the ink spans double up to the rounding to whole points.
            let span = |value: i32| value - 128;
            assert!(
                (span(large.width) - 2 * span(small.width)).abs() <= 32,
                "{source}: {} at 12 pt, {} at 24 pt",
                small.width,
                large.width
            );
            // A box held at a template minimum doubles exactly; one measured from ink keeps the
            // padding single, so the difference is at most the padding on both sides.
            assert!(
                ((large.height - 128) - 2 * (small.height - 128)).abs() <= 128,
                "{source}: {} at 12 pt, {} at 24 pt",
                small.height,
                large.height
            );
        }
    }

    #[test]
    fn the_frame_is_rounded_up_to_whole_points() {
        for (source, _) in MEASURED {
            let frame = frame(source, 12.0);
            assert_eq!(frame.width % 32, 0, "{source}");
            assert_eq!(frame.height % 32, 0, "{source}");
            assert_eq!(frame.depth % 32, 0, "{source}");
            assert!(frame.depth < frame.height, "{source}");
        }
    }

    #[test]
    fn every_frame_is_rounded_up_to_whole_points_at_other_sizes() {
        for points in [8.0, 10.5, 13.5, 14.4, 18.0, 24.0] {
            for (source, _) in MEASURED {
                let frame = frame(source, points);
                assert_eq!(frame.width % 32, 0, "{source} at {points} pt");
                assert_eq!(frame.height % 32, 0, "{source} at {points} pt");
                assert_eq!(frame.depth % 32, 0, "{source} at {points} pt");
            }
        }
    }
}
