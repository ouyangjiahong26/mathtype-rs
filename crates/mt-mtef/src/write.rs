//! Writing the equation tree as an equation byte stream.
//!
//! The writer emits a fixed definition section — two encoding definitions, the five font
//! definitions MathType 7 writes, a definition for each extra face the equation needs, the
//! style definitions of those faces and the equation preferences — then the equation. Only
//! fields whose meaning is established are written, and the reader undoes exactly this
//! encoding.

use mt_core::{
    Char, Class, Delim, Fence, FenceAlign, Font, FracKind, LineStyle, Math, MathStyle, Matrix,
    MatrixKind, Node, Nudge, Path, Report, Scripts, Side, Size, Styled, TextRun, VerticalAlign,
    Written,
};

use crate::tables::*;
use crate::{Dimension, Preferences, StyleDef};

/// The twenty-four bytes an equation object carries in front of the equation data.
///
/// They describe the object's frame rather than the equation. The fourth word holds the length
/// of the equation data, which [`with_preamble`] fills in; the rest is written unchanged so that
/// a stream this crate produces can be embedded wherever an object written by MathType can.
const HOST_HEADER: [u8; 24] = [
    0x02, 0x00, 0x32, 0xC3, 0x00, 0x00, 0x00, 0x00, 0x34, 0x0B, 0xAA, 0x00, 0x00, 0xC7, 0x54, 0x00,
    0x00, 0x00, 0x00, 0x00, 0xF4, 0x0A, 0xAA, 0x00,
];

/// Length of the preamble a written stream opens with: the length field and the host header.
pub(crate) const STREAM_HEADER_LENGTH: u32 = 28;

/// Font definitions the header block declares: Times New Roman, Symbol, Courier New, MT Extra
/// and the CJK face. Extra faces start at the next index.
const FIXED_FONTS: usize = 5;

/// Encoding definitions the header block declares: `WinAllBasicCodePages` and
/// `WinAllCodePages`. MathType numbers encoding definitions in the order they appear, starting
/// at [`ENC_FIRST_DEFINED`], so an extra face's encoding index is its position after these.
const FIXED_ENCODINGS: usize = 2;

/// The equation data behind the preamble, with the object header's length word filled in.
fn with_preamble(body: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + STREAM_HEADER_LENGTH as usize);
    out.extend_from_slice(&STREAM_HEADER_LENGTH.to_le_bytes());
    out.extend_from_slice(&HOST_HEADER);
    out.extend_from_slice(&body);
    let length = u32::try_from(body.len()).unwrap_or(u32::MAX);
    out[8..12].copy_from_slice(&length.to_le_bytes());
    out
}

/// A complete stream: the preamble followed by the equation data.
pub(crate) fn stream(math: &Math) -> Written<Vec<u8>> {
    let written = document(math);
    Written::new(with_preamble(written.value), written.report)
}

/// A bare equation byte stream, without the preamble.
pub(crate) fn document(math: &Math) -> Written<Vec<u8>> {
    document_with_preferences(math, &default_preferences())
}

/// The preferences a stream written without explicit ones declares.
pub(crate) fn default_preferences() -> Preferences {
    Preferences {
        sizes: DEFAULT_SIZES
            .iter()
            .map(|(unit, value)| Dimension {
                unit: *unit,
                value: (*value).to_owned(),
            })
            .collect(),
        spaces: DEFAULT_SPACES
            .iter()
            .map(|(unit, value)| Dimension {
                unit: *unit,
                value: (*value).to_owned(),
            })
            .collect(),
        styles: DEFAULT_STYLES
            .iter()
            .map(|(font, style)| StyleDef {
                font: *font,
                style: *style,
            })
            .collect(),
    }
}

/// A bare equation byte stream, declaring the given equation preferences.
pub(crate) fn document_with_preferences(
    math: &Math,
    preferences: &Preferences,
) -> Written<Vec<u8>> {
    let mut report = Report::new();
    collect_write_losses(&math.body, &Path::root(), &mut report);
    let mut fonts = Vec::new();
    let body = applied_fonts(&math.body);
    let preferences = preferences_with_cjk(preferences, &body);
    let preferences = preferences_with_greek(&preferences, &body);
    collect_fonts(&body, &mut fonts);
    let mut writer = Writer {
        out: Vec::new(),
        fonts,
        prefs: &preferences,
        style: math.style,
        inline: math.inline,
        nudge: None,
    };
    writer.header();
    writer.definitions();
    writer.size(math.style);
    writer.write_line(&Slot::Node(&body));
    writer.out.push(TAG_END);
    Written::new(writer.out, report)
}

/// The font definition the fixed block declares for the CJK face, by one-based index.
const CJK_FONT: usize = 5;

/// The font definition the fixed block declares for the Symbol face, by one-based index.
const SYMBOL_FONT: usize = 2;

/// The preferences a stream declares: the caller's, with the Greek style slots pointing at the
/// Symbol font definition when the equation draws Greek in one of those styles.
///
/// A character record in the lower- or upper-case Greek style names the glyph's position in the
/// Symbol encoding, so the slot it names has to resolve to that face. A style preset fills the
/// Greek slot with the face the preview draws Greek with, which is usually Times New Roman
/// italic; the record would then put a Symbol position on a Latin glyph.
fn preferences_with_greek<'a>(
    preferences: &'a Preferences,
    body: &Node,
) -> std::borrow::Cow<'a, Preferences> {
    let styles = [
        (TF_LCGREEK as usize, STYLE_ITALIC),
        (TF_UCGREEK as usize, 0),
    ];
    let style = |bits: u8| StyleDef {
        font: Some(SYMBOL_FONT),
        style: bits,
    };
    if !uses_greek_face(body)
        || styles
            .iter()
            .all(|&(slot, bits)| preferences.styles.get(slot - 1) == Some(&style(bits)))
    {
        return std::borrow::Cow::Borrowed(preferences);
    }
    let mut owned = preferences.clone();
    if owned.styles.len() < TF_UCGREEK as usize {
        owned
            .styles
            .resize(TF_UCGREEK as usize, StyleDef::default());
    }
    for (slot, bits) in styles {
        owned.styles[slot - 1] = style(bits);
    }
    std::borrow::Cow::Owned(owned)
}

/// Whether the tree draws a character in one of the Greek styles.
fn uses_greek_face(node: &Node) -> bool {
    let mut found = false;
    node.walk(&mut |node| match node {
        Node::Char(ch) => found |= greek_face(ch.ch, ch.font).is_some(),
        Node::Text(text) => {
            found |= text
                .text
                .chars()
                .any(|ch| greek_face(ch, text.font).is_some());
        }
        // An error node is written as its text in the upright face.
        Node::Error(text) => {
            found |= text
                .chars()
                .any(|ch| greek_face(ch, Font::Upright).is_some());
        }
        _ => {}
    });
    found
}

/// The preferences a stream declares: the caller's, with style slot 12 pointing at the CJK font
/// definition when the equation draws a CJK character.
///
/// Every stream's definition block declares 宋体 at font definition 5, so the character records
/// only need a style that resolves to it. A caller that passes a shorter style table would
/// otherwise leave typeface 12 undefined.
fn preferences_with_cjk<'a>(
    preferences: &'a Preferences,
    body: &Node,
) -> std::borrow::Cow<'a, Preferences> {
    let slot = TF_CJK as usize;
    let style = StyleDef {
        font: Some(CJK_FONT),
        style: 0,
    };
    if !uses_cjk(body) || preferences.styles.get(slot - 1) == Some(&style) {
        return std::borrow::Cow::Borrowed(preferences);
    }
    let mut owned = preferences.clone();
    if owned.styles.len() < slot {
        owned.styles.resize(slot, StyleDef::default());
    }
    owned.styles[slot - 1] = style;
    std::borrow::Cow::Owned(owned)
}

/// Whether the tree draws any CJK character.
fn uses_cjk(node: &Node) -> bool {
    let mut found = false;
    node.walk(&mut |node| match node {
        Node::Char(ch) => found |= is_cjk(ch.ch),
        Node::Text(text) => found |= text.text.chars().any(is_cjk),
        // An error node is written as its text, character by character.
        Node::Error(text) => found |= text.chars().any(is_cjk),
        _ => {}
    });
    found
}

/// Number of alignment points the items of a pile line carry.
fn line_alignments(row: &[Node]) -> usize {
    row.iter().map(count_alignments).sum()
}

/// Number of alignment points a node contributes to the line it is written in.
///
/// A row and a style override are written into the surrounding line rather than opening a line
/// of their own, so their alignment points count. A template opens its own lines, and an
/// alignment point inside one does not align the lines of the pile that holds the template.
fn count_alignments(node: &Node) -> usize {
    match node {
        Node::Align => 1,
        Node::Row(items) => items.iter().map(count_alignments).sum(),
        Node::Styled(styled) => count_alignments(&styled.body),
        Node::Scripts(scripts) => count_alignments(&scripts.base),
        _ => 0,
    }
}

/// A complete stream: the preamble followed by the equation data, declaring the given equation
/// preferences.
pub(crate) fn stream_with_preferences(math: &Math, preferences: &Preferences) -> Written<Vec<u8>> {
    let written = document_with_preferences(math, preferences);
    Written::new(with_preamble(written.value), written.report)
}

/// Pack the line styles of `count + 1` boundaries, two bits each, low boundary first.
///
/// A table record names one boundary per row or column plus the two outer edges. Missing entries
/// read as no line; extra entries are ignored.
fn packed_lines(lines: &[LineStyle], count: usize) -> Vec<u8> {
    let mut packed = vec![0_u8; (count + 1).div_ceil(4)];
    for (index, byte) in packed.iter_mut().enumerate() {
        for slot in 0..4 {
            let boundary = index * 4 + slot;
            if boundary > count {
                break;
            }
            let style = lines.get(boundary).copied().unwrap_or_default();
            *byte |= line_value(style) << (2 * slot);
        }
    }
    packed
}

/// One slot of a template: a line, or a line that is not drawn.
enum Slot<'a> {
    /// A line with no object list, i.e. a slot that is not drawn.
    Absent,
    /// A line holding one node.
    Node(&'a Node),
    /// A line holding a row's items.
    Row(&'a [Node]),
    /// A line holding already encoded records, used for a table written inside delimiters.
    Ordered(&'a [u8]),
}

struct Writer<'a> {
    out: Vec<u8>,
    /// Extra faces the tree uses, in first-use order. A face whose name the fixed block already
    /// defines reuses that index; the others take indices from `FIXED_FONTS + 1` upward.
    fonts: Vec<(String, u8)>,
    /// The equation preferences the stream declares.
    prefs: &'a Preferences,
    /// The size preset of the material being written. It starts at the equation's preset and
    /// steps down inside each script slot.
    style: MathStyle,
    /// Whether the equation is placed inline, as the header's equation options record it.
    inline: bool,
    /// Offset the next equation-structure record carries, set while a nudged subtree is written.
    nudge: Option<Nudge>,
}

impl Writer<'_> {
    // ------------------------------------------------------------- sections

    fn header(&mut self) {
        // Version, platform (Windows), product (MathType), product version and subversion,
        // application key, equation options. Bit 0 of the options marks an inline equation.
        self.out.extend_from_slice(&[5, 1, 0, 6, 9]);
        self.out.extend_from_slice(b"DSMT4\0");
        self.out.push(u8::from(self.inline));
    }

    fn definitions(&mut self) {
        // The encoding and font definitions MathType 7 writes: the default encoding, the four
        // standard faces the named styles refer to, a second encoding and the CJK face.
        self.out.extend_from_slice(&[
            0x13, 0x57, 0x69, 0x6e, 0x41, 0x6c, 0x6c, 0x42, 0x61, 0x73, 0x69, 0x63, 0x43, 0x6f,
            0x64, 0x65, 0x50, 0x61, 0x67, 0x65, 0x73, 0x00, 0x11, 0x05, 0x54, 0x69, 0x6d, 0x65,
            0x73, 0x20, 0x4e, 0x65, 0x77, 0x20, 0x52, 0x6f, 0x6d, 0x61, 0x6e, 0x00, 0x11, 0x03,
            0x53, 0x79, 0x6d, 0x62, 0x6f, 0x6c, 0x00, 0x11, 0x05, 0x43, 0x6f, 0x75, 0x72, 0x69,
            0x65, 0x72, 0x20, 0x4e, 0x65, 0x77, 0x00, 0x11, 0x04, 0x4d, 0x54, 0x20, 0x45, 0x78,
            0x74, 0x72, 0x61, 0x00, 0x13, 0x57, 0x69, 0x6e, 0x41, 0x6c, 0x6c, 0x43, 0x6f, 0x64,
            0x65, 0x50, 0x61, 0x67, 0x65, 0x73, 0x00, 0x11, 0x06, 0xcb, 0xce, 0xcc, 0xe5, 0x00,
        ]);
        // The faces the tree needs beyond the standard styles follow the fixed block. A face
        // MathType ships an encoding for gets that encoding definition first, because a font
        // definition names the encoding it is written in; the font definition follows. A face
        // whose glyphs sit at the positions of a legacy encoding the fixed block already names
        // takes that index instead. Their style definitions come next, then the preferences.
        // MathType numbers encoding definitions in stream order from `ENC_FIRST_DEFINED`, so a
        // face's index is its position after the ones the fixed block writes. Recorded MathType
        // 7 streams also show the lazy form, where these records appear further on, at the
        // character that first uses the face; both forms are legal.
        let extras = std::mem::take(&mut self.fonts);
        let mut encodings: Vec<&'static str> = Vec::new();
        for (name, _) in &extras {
            if let Some(index) = explicit_builtin_encoding(name) {
                self.out.push(TAG_FONT_DEF);
                self.unsigned(index);
                self.string(name);
            } else if let Some(encoding) = explicit_encoding(name) {
                if !encodings.contains(&encoding) {
                    self.out.push(TAG_ENCODING_DEF);
                    self.string(encoding);
                    encodings.push(encoding);
                }
                let position = encodings
                    .iter()
                    .position(|seen| *seen == encoding)
                    .unwrap_or_default();
                let index = ENC_FIRST_DEFINED + FIXED_ENCODINGS + position;
                self.out.push(TAG_FONT_DEF);
                self.unsigned(index);
                self.string(name);
            } else if fixed_font_index(name).is_none() {
                self.out.push(TAG_FONT_DEF);
                self.unsigned(ENC_FIRST_DEFINED);
                self.string(name);
            }
        }
        self.fonts = extras;
        self.font_styles();
        self.preferences();
    }

    /// Write the style definitions of the extra faces, at the start of the equation data. A
    /// face the fixed block already defines reuses its font index; the others follow it.
    fn font_styles(&mut self) {
        let extras = std::mem::take(&mut self.fonts);
        let mut next = FIXED_FONTS + 1;
        for (name, style) in &extras {
            let index = fixed_font_index(name).unwrap_or_else(|| {
                let index = next;
                next += 1;
                index
            });
            self.out.push(TAG_FONT_STYLE_DEF);
            self.unsigned(index);
            self.out.push(*style);
        }
        self.fonts = extras;
    }

    fn preferences(&mut self) {
        self.out.push(TAG_EQN_PREFS);
        self.out.push(0);
        self.dimension_array(&self.prefs.sizes);
        self.dimension_array(&self.prefs.spaces);
        self.out.push(self.prefs.styles.len() as u8);
        for style in &self.prefs.styles {
            match style.font {
                Some(index) => {
                    self.unsigned(index);
                    self.out.push(style.style);
                }
                None => self.unsigned(0),
            }
        }
    }

    fn dimension_array(&mut self, dimensions: &[Dimension]) {
        self.out.push(dimensions.len() as u8);
        let mut nibbles = Vec::new();
        for dimension in dimensions {
            nibbles.push(dimension.unit.code());
            for ch in dimension.value.chars() {
                match ch {
                    '0'..='9' => nibbles.push(ch as u8 - b'0'),
                    '.' => nibbles.push(0x0A),
                    '-' => nibbles.push(0x0B),
                    _ => {}
                }
            }
            nibbles.push(0x0F);
        }
        if nibbles.len() % 2 != 0 {
            nibbles.push(0);
        }
        for pair in nibbles.chunks(2) {
            self.out.push((pair[0] << 4) | pair[1]);
        }
    }

    /// Write the size record of the material about to follow, from its size class.
    ///
    /// The shortcut tags name classes with no delta, which is what nesting implies. The user
    /// classes have no shortcut tag, so they take the general record with a zero delta.
    fn size(&mut self, style: MathStyle) {
        match style {
            MathStyle::Full | MathStyle::Text => self.out.push(TAG_TYPESIZE_FIRST),
            MathStyle::Script => self.out.push(TAG_TYPESIZE_FIRST + 1),
            MathStyle::ScriptScript => self.out.push(TAG_TYPESIZE_FIRST + 2),
            MathStyle::Symbol => self.out.push(TAG_TYPESIZE_FIRST + 3),
            MathStyle::SubSymbol => self.out.push(TAG_TYPESIZE_FIRST + 4),
            MathStyle::User1 | MathStyle::User2 => {
                self.out.push(TAG_SIZE);
                self.out.push(typesize_of(style));
                self.out.push(128);
            }
            // A size class a later version adds has no record of its own.
            _ => self.out.push(TAG_TYPESIZE_FIRST),
        }
    }

    /// Write the size a subtree records, in the general record that keeps it apart from the
    /// sizes nesting implies.
    ///
    /// The general record carries a class and a delta in 32nds of a point, or an explicit point
    /// size. A class with a zero delta needs the large-delta form: the plain form with a zero
    /// delta is the record that returns material to its own size, and a reader takes it as such.
    fn explicit_size(&mut self, style: Option<MathStyle>, size: Option<Size>) {
        match size {
            Some(Size::Points(points)) => {
                self.out.push(TAG_SIZE);
                self.out.push(101);
                self.out.push((points & 0xFF) as u8);
                self.out.push(((points >> 8) & 0xFF) as u8);
            }
            Some(Size::Delta(delta)) => self.delta_record(style, delta),
            None => self.delta_record(style, 0),
            // A size form a later version adds writes as a zero delta.
            Some(_) => self.delta_record(style, 0),
        }
    }

    /// Write a class together with a delta in 32nds of a point.
    ///
    /// A zero delta takes the large-delta form: the plain form with a zero delta is the record
    /// that returns material to the size its position implies, and a reader takes it as such.
    fn delta_record(&mut self, style: Option<MathStyle>, delta: i32) {
        let style = style.unwrap_or(self.style);
        if delta != 0 && (-127..128).contains(&delta) {
            self.out.push(TAG_SIZE);
            self.out.push(typesize_of(style));
            self.out.push((delta + 128) as u8);
        } else {
            self.out.push(TAG_SIZE);
            self.out.push(100);
            self.out.push(typesize_of(style));
            let value =
                (delta.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16).to_le_bytes();
            self.out.push(value[0]);
            self.out.push(value[1]);
        }
    }

    // --------------------------------------------------------------- nodes

    fn node(&mut self, node: &Node) {
        match node {
            Node::Row(row) => self.row(row),
            Node::Char(ch) => self.character(
                ch.ch,
                ch.class,
                ch.font,
                ch.style_ref.map(typeface_of_style),
            ),
            Node::Text(text) => self.text(&text.text, text.font),
            // Explicit spacing is a character in the spacing style, which names the width.
            Node::Space(space) => self.character(
                space_char(*space),
                Class::Ord,
                Font::Upright,
                Some(TF_SPACE),
            ),
            // MathType's alignment point is the marker character: `Translators/Texvc (chars).tdl`
            // spells MTCode 0xEF00 as ` & `, and the mark carries no ink of its own.
            Node::Align => {
                self.character(ALIGNMENT_MARK, Class::Ord, Font::Upright, Some(TF_MARKER))
            }
            Node::Frac(frac) => {
                let variation = match frac.kind {
                    FracKind::Bar => 0,
                    FracKind::Slash => 0x0002,
                    FracKind::Linear => 0x0004,
                    FracKind::NoBar => 0x0006,
                } | u32::from(frac.small);
                self.template(
                    11,
                    variation,
                    &[Slot::Node(&frac.num), Slot::Node(&frac.den)],
                    &[],
                );
            }
            Node::Sqrt(sqrt) => {
                let index = match &sqrt.index {
                    Some(index) => Slot::Node(index),
                    None => Slot::Absent,
                };
                self.template(
                    10,
                    u32::from(sqrt.index.is_some()),
                    &[Slot::Node(&sqrt.radicand), index],
                    &[],
                );
            }
            Node::Scripts(scripts) => {
                if !self.labelled_brace(&scripts.base, scripts.sub.as_ref(), scripts.sup.as_ref()) {
                    // A pre-script template precedes the material it decorates in the stream, so
                    // the reader attaches it to the next item.
                    if scripts.precedes {
                        self.scripts(scripts);
                        self.node(&scripts.base);
                    } else {
                        self.node(&scripts.base);
                        self.scripts(scripts);
                    }
                }
            }
            Node::LabeledArrow(arrow) => self.labeled_arrow(arrow),
            Node::Limits(limits) => {
                if !self.labelled_brace(&limits.base, limits.under.as_ref(), limits.over.as_ref()) {
                    self.limits(&limits.base, limits.under.as_ref(), limits.over.as_ref());
                }
            }
            Node::Fence(fence) => self.fenced(fence),
            Node::Matrix(matrix) => self.matrix(matrix),
            Node::Accent(_) => {
                // An accent on a single character is written the way MathType writes it, as an
                // embellishment of that character.
                if let Some((ch, embellishments)) = embellishment_chain(node) {
                    self.embellished_character(ch.ch, ch.class, ch.font, &embellishments);
                    return;
                }
                if let Node::Accent(accent) = node {
                    let (selector, variation, glyph) =
                        template_of_accent(accent.kind, accent.under);
                    // A horizontal brace or bracket owns a small slot beside its main slot, so
                    // the template keeps that line even when no label fills it.
                    let lines: &[Slot<'_>] = if brace_template(accent.kind).is_some() {
                        &[Slot::Node(&accent.base), Slot::Absent]
                    } else {
                        &[Slot::Node(&accent.base)]
                    };
                    self.template(selector, variation, lines, &[glyph]);
                }
            }
            // A large operator template takes a single operator glyph, so an operator spelled
            // with more — a function name like `lim` — has no template of its own: with
            // scripts it is written as the limits template around it, and without them it is
            // written as the text it spells.
            Node::Big(big) => match Self::operator_of(&big.base) {
                Some(operator) => self.big_op(big, operator),
                None if big.sub.is_some() || big.sup.is_some() => {
                    self.limits(&big.base, big.sub.as_ref(), big.sup.as_ref());
                }
                None => self.node(&big.base),
            },
            // A size class or a recorded size is written as the record MathType keeps for it,
            // and the material after the body returns to the size nesting implies. A position
            // offset rides on the record the body is written as instead.
            Node::Styled(styled)
                if styled.style.is_some() || styled.size.is_some() || styled.nudge.is_some() =>
            {
                let outer = self.style;
                let sized = styled.style.is_some() || styled.size.is_some();
                if sized {
                    // The record names the class the material inside steps down from, so an
                    // offset inside it measures from that class rather than from the equation's.
                    self.explicit_size(styled.style, styled.size);
                    self.style = styled.style.unwrap_or(outer);
                }
                let outer_nudge = self.nudge.take();
                let nudge = summed_nudge(outer_nudge, styled.nudge);
                self.write_nudged_body(&styled.body, nudge);
                self.nudge = outer_nudge;
                if sized {
                    self.style = outer;
                    self.size(outer);
                }
            }
            Node::Styled(styled) => self.node(&styled.body),
            // A construct this crate could not represent is written as its text.
            Node::Error(text) => self.text(text, Font::Upright),
            // A node variant a later version adds has no record of its own.
            _ => {}
        }
    }

    /// Write a subtree whose wrapper carries `nudge`.
    ///
    /// A row has no record of its own, so each item takes the offset. A scripted base and its
    /// script template are two records, so the offset goes on both and the whole construct keeps
    /// its position when MathType reads the stream back. A pre-script template precedes the
    /// material it decorates, as in the plain script path.
    fn write_nudged_body(&mut self, body: &Node, nudge: Option<Nudge>) {
        if let Node::Row(row) = body {
            self.row_with_nudge(row, nudge);
            return;
        }
        if let Node::Scripts(scripts) = body {
            self.nudge = nudge;
            if self.labelled_brace(&scripts.base, scripts.sub.as_ref(), scripts.sup.as_ref()) {
                return;
            }
            let stamped = scripts.sub.is_some() || scripts.sup.is_some();
            if scripts.precedes {
                if stamped {
                    self.nudge = nudge;
                    self.scripts(scripts);
                }
                self.write_nudged_body(&scripts.base, nudge);
                return;
            }
            self.write_nudged_body(&scripts.base, nudge);
            if stamped {
                self.nudge = nudge;
                self.scripts(scripts);
            }
            return;
        }
        self.nudge = nudge;
        self.node(body);
    }

    /// Write a limits template. The variation names the slots that are present, which is what
    /// MathType reads; a missing slot still keeps its line so the order stays fixed. A node with
    /// neither slot has no limits template MathType accepts, so it writes as its base alone.
    ///
    /// MathType keeps the base of a limits template at the enclosing size, sets the limits one
    /// preset below it, and returns the list to its own size after the template. The limit size
    /// record follows the base line.
    fn limits(&mut self, base: &Node, under: Option<&Node>, over: Option<&Node>) {
        if under.is_none() && over.is_none() {
            self.node(base);
            return;
        }
        let variation =
            if under.is_some() { 0x0010 } else { 0 } | if over.is_some() { 0x0020 } else { 0 };
        let outer = self.style;
        self.template_header(23, variation);
        self.write_line(&Slot::Node(base));
        self.style = outer.smaller();
        self.size(self.style);
        self.write_line(&optional_slot(under));
        self.write_line(&optional_slot(over));
        self.out.push(TAG_END);
        self.style = outer;
        self.size(outer);
    }

    /// Write an accent carrying a label on its own side as the horizontal brace template.
    ///
    /// MathType draws a horizontal brace or bracket through one template with a small slot, so a
    /// label on the accent's side belongs in that slot. Returns false for every other shape.
    fn labelled_brace(&mut self, base: &Node, under: Option<&Node>, over: Option<&Node>) -> bool {
        let Node::Accent(accent) = base else {
            return false;
        };
        let Some((selector, variation)) = brace_template(accent.kind) else {
            return false;
        };
        let over_side = matches!(
            accent.kind,
            mt_core::AccentKind::OverBrace | mt_core::AccentKind::OverBracket
        );
        let (label, other) = if over_side {
            (over, under)
        } else {
            (under, over)
        };
        let Some(label) = label else {
            return false;
        };
        if other.is_some() || label.is_empty_slot() {
            return false;
        }
        let (_, _, glyph) = template_of_accent(accent.kind, accent.under);
        let outer = self.style;
        self.template_header(selector, variation);
        self.write_line(&Slot::Node(&accent.base));
        self.style = outer.smaller();
        self.size(self.style);
        self.write_line(&Slot::Node(label));
        // MathType returns the list to the size outside the template before it names the
        // decoration glyph, so the glyph keeps the template's size rather than the label's.
        self.style = outer;
        self.size(outer);
        if let Some(ch) = glyph {
            self.character(ch, class_of_char(ch), Font::Upright, Some(TF_EXPAND));
        }
        self.out.push(TAG_END);
        true
    }

    /// Write a fence whose body may be a table that the reader folds the delimiters into.
    fn fenced(&mut self, fence: &Fence) {
        let (open, close) = (fence.open, fence.close);
        if let Node::Matrix(matrix) = &fence.body {
            if matrix.delims.is_none() {
                let records = self.matrix_records(matrix, Some((open, close)));
                self.fence_with_align(open, close, Slot::Ordered(&records), fence.align);
                return;
            }
        }
        self.fence_with_align(open, close, Slot::Node(&fence.body), fence.align);
    }

    /// Write a fence around a slot with the default alignment, as a table's own delimiters do.
    fn fence(&mut self, open: Delim, close: Delim, body: Slot<'_>) {
        self.fence_with_align(open, close, body, FenceAlign::Axis);
    }

    /// Write a fence around a slot. A fence that draws nothing is written as a box.
    fn fence_with_align(&mut self, open: Delim, close: Delim, body: Slot<'_>, align: FenceAlign) {
        if open == Delim::None && close == Delim::None {
            self.template_with_options(37, 0, fence_options(align), &[body], &[]);
            return;
        }
        let left = open != Delim::None;
        let right = close != Delim::None;
        let (selector, variation, glyphs) = fence_template(open, close, left, right);
        self.template_with_options(selector, variation, fence_options(align), &[body], &glyphs);
    }

    fn matrix(&mut self, matrix: &Matrix) {
        let mut records = self.matrix_records(matrix, None);
        match matrix.delims {
            // The table is written inside its delimiters; the reader folds the pair back into
            // the table. The fence template carries any offset, since the wrapper sits outside
            // the table.
            Some((open, close)) => self.fence(open, close, Slot::Ordered(&records)),
            None => {
                if let Some(nudge) = self.nudge.take() {
                    inject_nudge(&mut records, nudge);
                }
                self.out.extend_from_slice(&records);
            }
        }
    }

    /// The records of a table, whatever its kind: a table, a stack or a long division.
    ///
    /// `outer` carries the delimiters of an enclosing fence whose body is this table. The
    /// reader folds them into the table, so they decide whether the table reads back as cases.
    fn matrix_records(&self, matrix: &Matrix, outer: Option<(Delim, Delim)>) -> Vec<u8> {
        if matrix.kind == MatrixKind::LongDivision {
            let dividend = matrix
                .rows
                .first()
                .map_or(Slot::Absent, |row| Slot::Row(row));
            let quotient = matrix
                .rows
                .get(1)
                .map_or(Slot::Absent, |row| Slot::Row(row));
            let variation = u32::from(!matches!(quotient, Slot::Absent));
            let mut writer = self.blank();
            writer.template(26, variation, &[dividend, quotient], &[]);
            return writer.out;
        }
        // MathType writes gathered equations as a pile. Pandoc puts a gathered environment in
        // OMML as a plain one-column m:m, so an undelimited one-column matrix is the input that
        // has to become that pile. The table form only adds rows and columns to a stack that
        // has no columns. This is this crate's canonical form, not a record MathType writes.
        // MathType keeps an undelimited one-column matrix as a matrix, and re-saving such a
        // stream here writes it as a pile. A delimited column vector keeps its table.
        // A left-braced, left-aligned one-column table reads back as cases, whose writer emits
        // a matrix, so it keeps its table record to stay byte round-trippable. The delimiters
        // may sit on the table itself or on a fence around it.
        let delims = matrix.delims.or(outer);
        let cases_like = matrix.align == Side::Left && delims == Some((Delim::Brace, Delim::None));
        // A pile record carries neither partition lines nor a cell alignment, so a table with
        // either keeps a matrix record.
        let baseline_cells = matrix.cell_align == VerticalAlign::Center;
        let stacked = match matrix.kind {
            MatrixKind::Pile => !cases_like && !matrix.has_lines() && baseline_cells,
            MatrixKind::Aligned => {
                matrix.col_count() == 1 && !matrix.has_lines() && !cases_like && baseline_cells
            }
            MatrixKind::Matrix => {
                matrix.col_count() == 1 && delims.is_none() && !matrix.has_lines() && baseline_cells
            }
            _ => false,
        };
        if stacked {
            let mut writer = self.blank();
            writer.out.push(TAG_PILE);
            writer.out.push(0);
            writer.out.push(side_value(matrix.align));
            // The vertical field says how the stack sits on the line that holds it.
            writer.out.push(vertical_value(matrix.stack_align));
            // MathType sizes each alignment column over the lines that carry its alignment
            // point. A line without the point does not take part, so a short line leaves the
            // columns after its last point unsized. Pad every line to the widest line's count;
            // the added points sit at the end of the line and the columns they open are empty.
            let points = matrix
                .rows
                .iter()
                .map(|row| line_alignments(row))
                .max()
                .unwrap_or(0);
            for (r, row) in matrix.rows.iter().enumerate() {
                let padding = points - line_alignments(row);
                writer.write_line_with(&Slot::Row(row), padding, row_spacing(matrix, r));
            }
            writer.out.push(TAG_END);
            return writer.out;
        }
        self.matrix_record(matrix)
    }

    /// A writer that shares this one's font definitions and collects records of its own.
    fn blank(&self) -> Writer<'_> {
        Writer {
            out: Vec::new(),
            fonts: self.fonts.clone(),
            prefs: self.prefs,
            style: self.style,
            inline: self.inline,
            nudge: None,
        }
    }

    /// A table record, whose cell lines carry the writer's font definitions.
    ///
    /// The vertical fields hold the table's alignment on its line and the cell alignment within
    /// each row; the middle field is the column alignment the tree carries.
    fn matrix_record(&self, matrix: &Matrix) -> Vec<u8> {
        let rows = matrix.row_count();
        let columns = matrix.col_count();
        let mut out = vec![
            TAG_MATRIX,
            0,
            vertical_value(matrix.stack_align),
            side_value(matrix.align),
            cell_align_value(matrix.cell_align),
            rows.min(255) as u8,
            columns.min(255) as u8,
        ];
        out.extend(packed_lines(&matrix.row_lines, rows));
        out.extend(packed_lines(&matrix.col_lines, columns));
        let mut cells = self.blank();
        for (r, row) in matrix.rows.iter().enumerate() {
            let spacing = row_spacing(matrix, r);
            for cell in row {
                cells.write_line_with(&Slot::Node(cell), 0, spacing);
            }
            for _ in row.len()..columns {
                cells.write_line_with(&Slot::Absent, 0, spacing);
            }
        }
        out.extend_from_slice(&cells.out);
        out.push(TAG_END);
        out
    }

    /// The operator glyph a large operator's base spells.
    ///
    /// The editor builds the base as a one-character row, while the parsers give the character
    /// itself. Both spell the same template, so both reach the operator path.
    fn operator_of(base: &Node) -> Option<char> {
        Self::base_character(base).map(|ch| ch.ch)
    }

    fn base_character(base: &Node) -> Option<&Char> {
        match base {
            Node::Char(ch) => Some(ch),
            Node::Row(row) => match row.as_slice() {
                [Node::Char(ch)] => Some(ch),
                _ => None,
            },
            _ => None,
        }
    }

    fn big_op(&mut self, big: &mt_core::BigOp, operator: char) {
        let selector = big_selector(operator);
        let mut variation = 0;
        if big.limits {
            variation |= 0x0040;
        }
        if big.sub.is_some() {
            variation |= 0x0010;
        }
        if big.sup.is_some() {
            variation |= 0x0020;
        }
        if selector == 15 {
            // The integral variations combine the number of signs with the loop shape: 0x0001 to
            // 0x0003 count the signs, 0x0004 is a plain loop, 0x0008 and 0x000C are the clockwise
            // and counter-clockwise loops. The area and volume integrals are the double and
            // triple signs with the plain loop.
            variation |= match operator {
                '\u{222C}' => 0x0002,
                '\u{222D}' => 0x0003,
                '\u{222E}' => 0x0004,
                '\u{222F}' => 0x0006,
                '\u{2230}' => 0x0007,
                '\u{2232}' => 0x0008,
                '\u{2233}' => 0x000C,
                _ => 0x0001,
            };
        }
        let under = optional_slot(big.sub.as_ref());
        let over = optional_slot(big.sup.as_ref());
        // The operand of an operator with limits is a sibling in the equation tree, so the main
        // slot is written empty. MathType writes that slot at the enclosing size, sets the limits
        // one preset below it, and draws the operator glyph at the symbol size. The record that
        // returns the list to its own size follows the template.
        let outer = self.style;
        self.template_header(selector, variation);
        self.write_line(&Slot::Absent);
        self.style = outer.smaller();
        self.size(self.style);
        self.write_line(&under);
        self.write_line(&over);
        self.symbol_size();
        if let Some(ch) = Self::base_character(&big.base) {
            self.character(operator, ch.class, ch.font, None);
        }
        self.out.push(TAG_END);
        self.style = outer;
        self.size(outer);
    }

    // -------------------------------------------------------------- records

    /// Write a template record: its subobject lines and its decorative characters.
    fn template(
        &mut self,
        selector: u8,
        variation: u32,
        lines: &[Slot<'_>],
        glyphs: &[Option<char>],
    ) {
        self.template_with_options(selector, variation, 0, lines, glyphs);
    }

    /// Write a template record whose template-specific options byte carries `options`.
    fn template_with_options(
        &mut self,
        selector: u8,
        variation: u32,
        options: u8,
        lines: &[Slot<'_>],
        glyphs: &[Option<char>],
    ) {
        self.template_sized(selector, variation, options, lines, glyphs, None);
    }

    /// Write a template record header: its tag, selector, variation and template options.
    fn template_header(&mut self, selector: u8, variation: u32) {
        self.template_header_with_options(selector, variation, 0);
    }

    fn template_header_with_options(&mut self, selector: u8, variation: u32, options: u8) {
        self.out.push(TAG_TMPL);
        let nudge = self.nudge.take();
        self.out.push(if nudge.is_some() { OPT_NUDGE } else { 0 });
        if let Some(nudge) = nudge {
            self.out.extend_from_slice(&encode_nudge(nudge));
        }
        self.out.push(selector);
        self.push_variation(variation);
        self.out.push(options);
    }

    /// Write the symbol size record (`szSYM`, lsize 3), which MathType sets a large operator's
    /// glyph at.
    fn symbol_size(&mut self) {
        self.out.push(TAG_TYPESIZE_FIRST + 3);
    }

    /// Write a template record whose slots are set at `size`.
    ///
    /// MathType writes the type size of a template's slots after the template header and before
    /// the first line, where it applies to the material inside them.
    fn template_sized(
        &mut self,
        selector: u8,
        variation: u32,
        options: u8,
        lines: &[Slot<'_>],
        glyphs: &[Option<char>],
        size: Option<MathStyle>,
    ) {
        self.template_header_with_options(selector, variation, options);
        if let Some(size) = size {
            self.size(size);
        }
        for slot in lines {
            self.write_line(slot);
        }
        for ch in glyphs.iter().flatten() {
            self.character(*ch, class_of_char(*ch), Font::Upright, Some(TF_EXPAND));
        }
        self.out.push(TAG_END);
    }

    /// Write a script template. Its slots are set one preset below the surrounding material, and
    /// a size record after the template returns the surrounding list to its own preset.
    fn script_template(&mut self, selector: u8, variation: u32, lines: &[Slot<'_>]) {
        let outer = self.style;
        self.style = outer.smaller();
        self.template_sized(selector, variation, 0, lines, &[], Some(self.style));
        self.style = outer;
        self.size(outer);
    }

    /// Write a run of text.
    ///
    /// A run whose characters spell a matched pair of parallel signs is written through the row
    /// path so the pair becomes the double-bar fence MathType saves, the same as two characters
    /// in a row.
    fn text(&mut self, text: &str, font: Font) {
        let nudge = self.nudge.take();
        if text.chars().filter(|ch| spells_parallel(*ch)).count() < 2 {
            for ch in text.chars() {
                self.nudge = nudge;
                self.character(ch, class_of_char(ch), font, None);
            }
            self.nudge = None;
            return;
        }
        let nodes: Vec<Node> = text
            .chars()
            .map(|ch| Node::Char(Char::new(ch, class_of_char(ch), font)))
            .collect();
        self.row_with_nudge(&nodes, nudge);
        self.nudge = None;
    }

    /// Write the script templates attached to the material just written.
    fn scripts(&mut self, scripts: &Scripts) {
        let variation = u32::from(scripts.precedes);
        match (&scripts.sub, &scripts.sup) {
            (None, None) => {}
            (Some(sub), None) => {
                self.script_template(27, variation, &[Slot::Node(sub), Slot::Absent]);
            }
            (None, Some(sup)) => {
                self.script_template(28, variation, &[Slot::Absent, Slot::Node(sup)]);
            }
            (Some(sub), Some(sup)) => {
                self.script_template(29, variation, &[Slot::Node(sub), Slot::Node(sup)]);
            }
        }
    }

    /// Write a labeled arrow as MathType's arrow template.
    ///
    /// The template draws the arrow itself, so the stream carries only the text slots. The
    /// variation names the arrow shape and which slots are present. A double-headed arrow has no
    /// variation bit of its own, so it is written with the single-arrow bits and a decorative
    /// glyph naming its shape.
    fn labeled_arrow(&mut self, arrow: &mt_core::LabeledArrow) {
        use mt_core::ArrowKind;
        let mut variation = match arrow.arrow {
            ArrowKind::Left => 0x0010,
            ArrowKind::Right => 0x0020,
            ArrowKind::DoubleHeaded => 0,
            ArrowKind::Double => 0x0001,
            ArrowKind::LargeOverSmall => 0x0001 | 0x0010,
            ArrowKind::SmallOverLarge => 0x0001 | 0x0020,
            ArrowKind::Harpoons => 0x0002,
            ArrowKind::LargeOverSmallHarpoons => 0x0002 | 0x0010,
            ArrowKind::SmallOverLargeHarpoons => 0x0002 | 0x0020,
            // An arrow shape a later version adds writes as the plain right arrow.
            _ => 0x0020,
        };
        if arrow.over.is_some() {
            variation |= 0x0004;
        }
        if arrow.under.is_some() {
            variation |= 0x0008;
        }
        let mut lines: Vec<Slot<'_>> = Vec::new();
        if let Some(over) = &arrow.over {
            lines.push(Slot::Node(over));
        }
        if let Some(under) = &arrow.under {
            lines.push(Slot::Node(under));
        }
        let glyph = if arrow.arrow == ArrowKind::DoubleHeaded {
            Some('\u{2194}')
        } else {
            None
        };
        self.template(14, variation, &lines, &[glyph]);
    }

    /// Write the items of a row.
    ///
    /// MathType's editor reads two parallel signs as the delimiters of a double-bar fence and
    /// saves them as one template. A character record for the sign has no glyph in the faces the
    /// stream names, so MathType draws a missing-character box. Writing each pair as the fence
    /// keeps the stream in the form MathType saves, and the enclosed items become its body. A
    /// closing sign that carries scripts draws the fence and then their templates, the way an
    /// exponent follows the fence in MathType's own streams.
    fn row(&mut self, items: &[Node]) {
        self.row_with_nudge(items, None);
    }

    /// Write a row whose items each carry `nudge`.
    ///
    /// A row has no record of its own, so an offset on the row reaches every item.
    fn row_with_nudge(&mut self, items: &[Node], nudge: Option<Nudge>) {
        let mut start = 0;
        let mut index = 0;
        while index < items.len() {
            if is_parallel_sign(&items[index]) {
                let close = items[index + 1..]
                    .iter()
                    .position(closes_double_bar)
                    .map(|offset| index + 1 + offset);
                if let Some(close) = close {
                    for item in &items[start..index] {
                        self.nudge = nudge;
                        self.node(item);
                    }
                    self.nudge = nudge;
                    self.fence(
                        Delim::DoubleBar,
                        Delim::DoubleBar,
                        Slot::Row(&items[index + 1..close]),
                    );
                    if let Node::Scripts(scripts) = &items[close] {
                        self.nudge = nudge;
                        self.scripts(scripts);
                    }
                    start = close + 1;
                    index = start;
                    continue;
                }
            }
            index += 1;
        }
        for item in &items[start..] {
            self.nudge = nudge;
            self.node(item);
        }
    }

    /// Write a line record. [`Slot::Absent`] writes a line that is not drawn.
    fn write_line(&mut self, contents: &Slot<'_>) {
        self.write_line_with(contents, 0, None);
    }

    /// Write a line record followed by `padding` alignment points.
    ///
    /// The points are written at the end of the line, so they open empty columns after the
    /// line's own material. A line that is not drawn carries none of them. `spacing` is the
    /// baseline-to-baseline distance the line records, in points.
    fn write_line_with(&mut self, contents: &Slot<'_>, padding: usize, spacing: Option<f64>) {
        self.out.push(TAG_LINE);
        let encoded = spacing.map(encode_spacing);
        let mut options = if encoded.is_some() {
            OPT_LINE_LSPACE
        } else {
            0
        };
        let absent = matches!(contents, Slot::Absent);
        if absent {
            options |= OPT_LINE_NULL;
        }
        self.out.push(options);
        if let Some(value) = encoded {
            self.out.extend_from_slice(&value.to_le_bytes());
        }
        if absent {
            return;
        }
        match contents {
            Slot::Absent => unreachable!("an absent line returned above"),
            Slot::Node(node) => self.node(node),
            Slot::Row(row) => self.row(row),
            Slot::Ordered(records) => self.out.extend_from_slice(records),
        }
        for _ in 0..padding {
            self.node(&Node::Align);
        }
        self.out.push(TAG_END);
    }

    fn character(&mut self, ch: char, class: Class, font: Font, typeface: Option<i32>) {
        // MathType has no glyph for `≔` in any of its faces. The character spells a colon and
        // an equals sign, which is how mathtools builds `\coloneqq`, and MathType draws both
        // glyphs. Text runs reach this path too, so the two records cover them as well.
        if ch == '\u{2254}' && typeface.is_none() {
            // Both records stand for the one character, so both carry its offset.
            let nudge = self.nudge;
            self.character(':', class, font, None);
            self.nudge = nudge;
            self.character('=', class, font, None);
            return;
        }
        self.out.push(TAG_CHAR);
        let (ch, typeface, private) = match typeface {
            Some(typeface) => (ch, typeface, None),
            None => self.encoded_character(ch, class, font),
        };
        let nudge = self.nudge.take();
        let options = if nudge.is_some() { OPT_NUDGE } else { 0 };
        match private {
            Some((mtcode, position)) => {
                self.out.push(options | OPT_CHAR_8BIT);
                if let Some(nudge) = nudge {
                    self.out.extend_from_slice(&encode_nudge(nudge));
                }
                self.signed(typeface);
                self.u16(mtcode);
                self.out.push(position);
            }
            None => {
                self.out.push(options);
                if let Some(nudge) = nudge {
                    self.out.extend_from_slice(&encode_nudge(nudge));
                }
                self.signed(typeface);
                self.u16(u16::try_from(ch as u32).unwrap_or(0xFFFD));
            }
        }
    }

    /// Write a character followed by its embellishment list, which decorates it. An embellished
    /// `≔` is written as the colon carrying the embellishments followed by the plain equals, since
    /// there is no single glyph for the accent to decorate.
    fn embellished_character(&mut self, ch: char, class: Class, font: Font, embellishments: &[u8]) {
        if ch == '\u{2254}' {
            let nudge = self.nudge;
            self.embellished_character(':', class, font, embellishments);
            self.nudge = nudge;
            self.character('=', class, font, None);
            return;
        }
        self.out.push(TAG_CHAR);
        let (ch, typeface, private) = self.encoded_character(ch, class, font);
        let mut options = OPT_CHAR_EMBELL;
        if private.is_some() {
            options |= OPT_CHAR_8BIT;
        }
        let nudge = self.nudge.take();
        if nudge.is_some() {
            options |= OPT_NUDGE;
        }
        self.out.push(options);
        if let Some(nudge) = nudge {
            self.out.extend_from_slice(&encode_nudge(nudge));
        }
        self.signed(typeface);
        match private {
            Some((mtcode, position)) => {
                self.u16(mtcode);
                self.out.push(position);
            }
            None => self.u16(u16::try_from(ch as u32).unwrap_or(0xFFFD)),
        }
        for embellishment in embellishments {
            self.out.push(TAG_EMBELL);
            self.out.push(0);
            self.out.push(*embellishment);
        }
        self.out.push(TAG_END);
    }

    fn string(&mut self, text: &str) {
        for ch in text.chars() {
            self.out.push(u8::try_from(ch as u32).unwrap_or(b'?'));
        }
        self.out.push(0);
    }

    fn push_variation(&mut self, variation: u32) {
        if variation & 0x7F80 == 0 {
            self.out.push(variation as u8);
        } else {
            self.out.push((variation as u8 & 0x7F) | 0x80);
            self.out.push((variation >> 8) as u8);
        }
    }

    fn unsigned(&mut self, value: usize) {
        match u8::try_from(value) {
            Ok(byte) if byte < 0xFF => self.out.push(byte),
            _ => {
                self.out.push(0xFF);
                self.u16(u16::try_from(value).unwrap_or(0xFFFF));
            }
        }
    }

    fn signed(&mut self, value: i32) {
        if (-128..127).contains(&value) {
            self.out.push((value + 128) as u8);
        } else {
            self.out.push(0xFF);
            self.u16((value + 32768) as u16);
        }
    }

    fn u16(&mut self, value: u16) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }

    /// The character and typeface a tree character is written as.
    ///
    /// A letterlike symbol that Unicode spells in the BMP is saved as that character in the extra
    /// face when that face places it, which is what MathType writes for `ℝ` and the other
    /// letterlike symbols there. The extra face draws by position, so a symbol it does not place
    /// takes the explicit letter face instead, with the private-use code and font position that
    /// face names.
    ///
    /// A character record carries the code position its face places the character at, which is
    /// how MathType draws the Symbol and extra faces. The position is the same for every record
    /// of a character, so [`code_position`] supplies it from the face the record names.
    fn encoded_character(
        &self,
        ch: char,
        class: Class,
        font: Font,
    ) -> (char, i32, Option<(u16, u8)>) {
        if let Some((typeface, position)) = greek_face(ch, font) {
            return (ch, typeface, Some((ch as u16, position)));
        }
        if let Some(position) = euclid_math_two_position(ch) {
            let typeface = self.explicit_typeface(Font::DoubleStruck);
            return (ch, typeface, Some((ch as u16, position)));
        }
        if let Some(mapped) = extra_letterlike(font, ch) {
            return (mapped, TF_MTEXTRA, code_position(mapped, TF_MTEXTRA));
        }
        if let Some((code, _)) = math_alphabet(font, ch) {
            let typeface = self.typeface(ch, font, class);
            if typeface < 0 {
                return (ch, typeface, Some((code, ch as u8)));
            }
        }
        let typeface = self.typeface(ch, font, class);
        (ch, typeface, code_position(ch, typeface))
    }

    /// The typeface a character is written with. A CJK character takes the CJK face MathType
    /// declares, which the fixed definition block names and style slot 12 points at; a bold or
    /// italic CJK character takes a style definition of the same font, written as a negative
    /// typeface. Operators, relations and large operators outside ASCII use a symbol-encoded
    /// face, which is the face MathType draws them from: the Symbol face when the Adobe Symbol
    /// encoding places the character, and the extra face at that encoding's position when it does
    /// not, as for `ℓ` and `ℏ`. A digit in the upright face uses the Number style, as MathType
    /// writes it. Every other face maps to its standard typeface, or to an explicit font
    /// definition for faces without one.
    fn typeface(&self, ch: char, font: Font, class: Class) -> i32 {
        if is_cjk(ch) {
            let bits = style_bits(font);
            if bits != 0 {
                if let Some(position) = self
                    .fonts
                    .iter()
                    .position(|(name, seen_bits)| name == CJK_NAME && *seen_bits == bits)
                {
                    return -((position + 1) as i32);
                }
            }
            return TF_CJK;
        }
        if ch.is_ascii_digit() && font == Font::Upright {
            return TF_NUMBER;
        }
        // Operators and relations, like the large operator glyphs, are drawn from a
        // symbol-encoded face; the text face has no glyph for most of them.
        if is_symbol_face(ch) {
            return match symbol_position(ch) {
                Some((Font::Extra, _)) => TF_MTEXTRA,
                _ => TF_SYMBOL,
            };
        }
        standard_typeface(font, class).unwrap_or_else(|| self.explicit_typeface(font))
    }

    /// The negative typeface of the explicit font definition a face outside the standard
    /// styles needs. The definition list was collected before the equation was written.
    fn explicit_typeface(&self, font: Font) -> i32 {
        let (name, bits) = explicit_font(font);
        let index = self
            .fonts
            .iter()
            .position(|(seen, seen_bits)| *seen == name && *seen_bits == bits)
            .map_or(1, |position| position + 1);
        -(index as i32)
    }
}

/// The Greek style and legacy position a Greek character is written with.
///
/// MathType keeps Greek letters in the lower- and upper-case Greek styles, whose faces hold the
/// Symbol font's glyphs at its legacy positions, so a character record for those faces names the
/// position the face draws the glyph at. The upper-case style is upright, so a Greek capital takes
/// it only in the upright face, and the lower-case style is italic.
fn greek_face(ch: char, font: Font) -> Option<(i32, u8)> {
    let code = ch as u32;
    let uppercase = (0x0391..=0x03A9).contains(&code);
    let lowercase = (0x03B1..=0x03C9).contains(&code) || matches!(code, 0x03D1 | 0x03D5 | 0x03D6);
    let typeface = match (uppercase, lowercase, font) {
        (true, _, Font::Upright) => TF_UCGREEK,
        (false, true, Font::Italic) => TF_LCGREEK,
        _ => return None,
    };
    symbol_code(ch).map(|position| (typeface, position))
}

/// The BMP letterlike character a styled letter is written as, when the extra face places it.
///
/// `math_alphabet` gives the letterlike character Unicode has for the letter. The extra face
/// draws by position, so a character it does not place takes the explicit letter face instead,
/// with the private-use code. The writer and the font collection ask this one rule.
fn extra_letterlike(font: Font, ch: char) -> Option<char> {
    math_alphabet(font, ch)
        .and_then(|(_, bmp)| bmp)
        .filter(|&mapped| extra_code(mapped).is_some())
}

/// The code position a character record names, when the face it carries places the character.
fn code_position(ch: char, typeface: i32) -> Option<(u16, u8)> {
    let code = match typeface {
        TF_SYMBOL => symbol_code(ch),
        TF_MTEXTRA => extra_code(ch),
        _ => None,
    };
    let mtcode = u16::try_from(ch as u32).ok()?;
    code.map(|position| (mtcode, position))
}

/// The font index of a name the fixed definition block already declares.
fn fixed_font_index(name: &str) -> Option<usize> {
    match name {
        "Times New Roman" => Some(1),
        "Symbol" => Some(2),
        "Courier New" => Some(3),
        "MT Extra" => Some(4),
        CJK_NAME => Some(5),
        _ => None,
    }
}

/// The character an accent chain decorates, with the embellishments that decorate it, innermost
/// first — the order the reader applies them in.
fn embellishment_chain(node: &Node) -> Option<(&mt_core::Char, Vec<u8>)> {
    let mut embellishments = Vec::new();
    let mut current = node;
    loop {
        match current {
            Node::Accent(accent) => {
                embellishments.push(embellishment_of_accent(accent.kind, accent.under)?);
                current = &accent.base;
            }
            Node::Char(ch) => {
                embellishments.reverse();
                return Some((ch, embellishments));
            }
            _ => return None,
        }
    }
}

/// The template-specific options byte of a fence alignment.
fn fence_options(align: FenceAlign) -> u8 {
    match align {
        FenceAlign::Axis => 0,
        FenceAlign::Contents => 1,
        FenceAlign::Centered => 2,
        // An alignment a later version adds writes as the axis alignment.
        _ => 0,
    }
}

/// The line-spacing field of a matrix row, in 1/32-point units.
fn encode_spacing(points: f64) -> u16 {
    (points * 32.0).round().clamp(0.0, f64::from(u16::MAX)) as u16
}

/// The explicit line spacing of row `row`, if it has one.
fn row_spacing(matrix: &Matrix, row: usize) -> Option<f64> {
    matrix.line_spacings.get(row).copied().flatten()
}

/// The template selector, variation and decorative characters of a fence. A side only uses its
/// family's template when it draws that family's own glyph on that side, so a custom delimiter
/// pointing the wrong way falls through to the interval template.
fn fence_template(
    open: Delim,
    close: Delim,
    left: bool,
    right: bool,
) -> (u8, u32, [Option<char>; 2]) {
    match (family_of(open), family_of(close)) {
        (Some(open_family), Some(close_family))
            if left
                && right
                && open_family.0 == close_family.0
                && natural_side(open, open_family, true)
                && natural_side(close, close_family, false) =>
        {
            (
                open_family.0,
                0x0003,
                [
                    Some(decoration_glyph(open_family.1, true)),
                    Some(decoration_glyph(close_family.2, false)),
                ],
            )
        }
        (Some(family), _) if !right && natural_side(open, family, true) => (
            family.0,
            0x0001,
            [Some(decoration_glyph(family.1, true)), None],
        ),
        (_, Some(family)) if !left && natural_side(close, family, false) => (
            family.0,
            0x0002,
            [Some(decoration_glyph(family.2, false)), None],
        ),
        // A matched pair of custom glyphs is drawn by the parenthesis template with both
        // glyphs; MathType refines the drawing by them.
        _ if left && right && matches!((open, close), (Delim::Custom(_), Delim::Custom(_))) => (
            1,
            0x0003,
            [
                delimiter_char(open, true).map(|ch| decoration_glyph(ch, true)),
                delimiter_char(close, false).map(|ch| decoration_glyph(ch, false)),
            ],
        ),
        _ => {
            let variation =
                interval_code(open, true).unwrap_or(0) | interval_code(close, false).unwrap_or(0);
            (
                9,
                variation,
                [
                    delimiter_char(open, true).map(|ch| decoration_glyph(ch, true)),
                    delimiter_char(close, false).map(|ch| decoration_glyph(ch, false)),
                ],
            )
        }
    }
}

/// Whether `node` draws a parallel sign, which MathType pairs into a double-bar fence.
fn is_parallel_sign(node: &Node) -> bool {
    matches!(node, Node::Char(ch) if spells_parallel(ch.ch))
}

/// Whether `node` closes a double-bar fence: a parallel sign, or one carrying scripts.
///
/// A subscript or exponent on the closing sign belongs to the fence in MathType's model, so the
/// sign still closes the pair and its scripts follow the template.
fn closes_double_bar(node: &Node) -> bool {
    match node {
        Node::Char(ch) => spells_parallel(ch.ch),
        Node::Scripts(scripts) => is_parallel_sign(&scripts.base),
        _ => false,
    }
}

/// Whether `ch` spells a parallel sign.
fn spells_parallel(ch: char) -> bool {
    ch == '\u{2016}' || ch == '\u{2225}'
}

/// The character a delimiter is drawn with on one side.
fn delimiter_char(delim: Delim, opening: bool) -> Option<char> {
    match delim {
        Delim::None => None,
        Delim::Custom(ch) => Some(ch),
        delim => {
            if opening {
                delim.open()
            } else {
                delim.close()
            }
        }
    }
}

/// A line that holds a node, or nothing.
fn optional_slot(node: Option<&Node>) -> Slot<'_> {
    match node {
        Some(node) => Slot::Node(node),
        None => Slot::Absent,
    }
}

/// The template selector of a large operator.
pub(crate) fn big_selector(ch: char) -> u8 {
    match ch {
        '\u{222B}' | '\u{222C}' | '\u{222D}' | '\u{222E}' | '\u{222F}' | '\u{2230}'
        | '\u{2232}' | '\u{2233}' => 15,
        '\u{2211}' => 16,
        '\u{220F}' => 17,
        '\u{2210}' => 18,
        '\u{22C3}' => 19,
        '\u{22C2}' => 20,
        _ => 22,
    }
}

/// Collect the faces a tree needs font definitions for, in first-use order.
///
/// A CJK character normally needs no definition, because the fixed block declares the CJK face
/// and typeface 12 names it. A bold or italic CJK character needs a style definition of that
/// fixed font with the matching bits, which is written as a negative typeface.
fn collect_fonts(node: &Node, fonts: &mut Vec<(String, u8)>) {
    node.walk(&mut |node| match node {
        // A symbol-face character is written in the Symbol face whatever font the tree gives
        // it, so it needs no definition of its own. Neither does an upright CJK character,
        // which is written in the CJK face, or a letterlike symbol the extra face places, which
        // is written as that character. A letterlike symbol the extra face does not place takes
        // the explicit letter face, so its definition is recorded.
        Node::Char(ch) if is_cjk(ch.ch) => {
            let bits = style_bits(ch.font);
            if bits != 0 {
                push_font(fonts, CJK_NAME, bits);
            }
        }
        Node::Char(ch) if ch.ch == '\u{2254}' => {
            // The character is written as a colon and an equals sign in the same face, so a
            // face without a standard typeface needs its definition collected here.
            collect_explicit_face(fonts, ch.font);
        }
        Node::Char(ch) if euclid_math_two_position(ch.ch).is_some() => {
            collect_explicit_face(fonts, Font::DoubleStruck);
        }
        Node::Char(ch) if !is_symbol_face(ch.ch) => {
            if extra_letterlike(ch.font, ch.ch).is_none() {
                collect_explicit_face(fonts, ch.font);
            }
        }
        Node::Char(_) => {}
        Node::Text(text) => {
            // Register in character order: reading the stream turns the run into characters, and
            // writing those again must allocate the same negative typefaces in the same order.
            for ch in text.text.chars() {
                if is_cjk(ch) {
                    let bits = style_bits(text.font);
                    if bits != 0 {
                        push_font(fonts, CJK_NAME, bits);
                    }
                } else if ch == '\u{2254}' {
                    collect_explicit_face(fonts, text.font);
                } else if euclid_math_two_position(ch).is_some() {
                    collect_explicit_face(fonts, Font::DoubleStruck);
                } else if !is_symbol_face(ch) && extra_letterlike(text.font, ch).is_none() {
                    collect_explicit_face(fonts, text.font);
                }
            }
        }
        Node::Space(_) => collect_explicit_face(fonts, Font::Upright),
        _ => {}
    });
}

/// The bold and italic bits a face is defined with.
fn style_bits(font: Font) -> u8 {
    u8::from(font.is_bold()) | u8::from(font.is_italic()) << 1
}

/// Record the explicit definition a face outside the standard styles needs, once.
fn collect_explicit_face(fonts: &mut Vec<(String, u8)>, font: Font) {
    if standard_typeface(font, Class::Ord).is_none() {
        let (name, bits) = explicit_font(font);
        push_font(fonts, name, bits);
    }
}

/// Add one font definition to the list unless the same name and bits are already there.
fn push_font(fonts: &mut Vec<(String, u8)>, name: &str, bits: u8) {
    if !fonts
        .iter()
        .any(|(seen, seen_bits)| seen == name && *seen_bits == bits)
    {
        fonts.push((name.to_owned(), bits));
    }
}

/// Record what the stream cannot carry, before the tree is rewritten for writing.
///
/// A font override is folded onto the characters it covers, so the wrapper and everything else
/// it holds are lost. A style wrapper's class is never written, an error node becomes plain text,
/// and a character outside the BMP has no 16-bit character code.
fn collect_write_losses(node: &Node, path: &Path, report: &mut Report) {
    match node {
        Node::Row(row) => {
            for (index, item) in row.iter().enumerate() {
                collect_write_losses(item, &path.child(index), report);
            }
        }
        Node::Styled(styled) => {
            let at = path.to_string();
            if styled.font.is_some() {
                report.lose(
                    &at,
                    "Styled.font",
                    "a font override is written on the characters it covers, not as a wrapper",
                );
                if styled.class.is_some() {
                    report.lose(
                        &at,
                        "Styled.class",
                        "the class of a wrapper whose font is folded away has no record",
                    );
                }
                if styled.size.is_some() {
                    report.lose(
                        &at,
                        "Styled.size",
                        "the size of a wrapper whose font is folded away has no record",
                    );
                }
                if styled.style.is_some() {
                    report.lose(
                        &at,
                        "Styled.style",
                        "the style of a wrapper whose font is folded away has no record",
                    );
                }
            } else if styled.class.is_some() {
                report.lose(
                    &at,
                    "Styled.class",
                    "the format has no record for an atom class override",
                );
            }
            if styled.nudge.is_some_and(|nudge| nudge.is_zero()) {
                report.lose(
                    &at,
                    "Styled.nudge",
                    "a zero positional offset is omitted from the stream",
                );
            }
            collect_write_losses(&styled.body, &path.child(0), report);
        }
        Node::Sqrt(sqrt) => {
            if let Some(index) = &sqrt.index {
                collect_write_losses(index, &path.child(0), report);
                collect_write_losses(&sqrt.radicand, &path.child(1), report);
            } else {
                collect_write_losses(&sqrt.radicand, &path.child(0), report);
            }
        }
        Node::Frac(frac) => {
            collect_write_losses(&frac.num, &path.child(0), report);
            collect_write_losses(&frac.den, &path.child(1), report);
        }
        Node::Scripts(scripts) => {
            collect_write_losses(&scripts.base, &path.child(0), report);
            if let Some(sub) = &scripts.sub {
                collect_write_losses(sub, &path.child(1), report);
            }
            if let Some(sup) = &scripts.sup {
                collect_write_losses(sup, &path.child(2), report);
            }
        }
        Node::Limits(limits) => {
            collect_write_losses(&limits.base, &path.child(0), report);
            if let Some(under) = &limits.under {
                collect_write_losses(under, &path.child(1), report);
            }
            if let Some(over) = &limits.over {
                collect_write_losses(over, &path.child(2), report);
            }
        }
        Node::Fence(fence) => {
            collect_delim_loss(&fence.open, path, "Fence.open", report);
            collect_delim_loss(&fence.close, path, "Fence.close", report);
            collect_write_losses(&fence.body, &path.child(0), report);
        }
        Node::Matrix(matrix) => {
            if let Some((open, close)) = &matrix.delims {
                collect_delim_loss(open, path, "Matrix.open", report);
                collect_delim_loss(close, path, "Matrix.close", report);
            }
            let mut slot = 0;
            for row in &matrix.rows {
                for cell in row {
                    collect_write_losses(cell, &path.child(slot), report);
                    slot += 1;
                }
            }
        }
        Node::Accent(accent) => collect_write_losses(&accent.base, &path.child(0), report),
        Node::LabeledArrow(arrow) => {
            let over_path = path.child(0);
            let under_path = if arrow.over.is_some() {
                path.child(1)
            } else {
                path.child(0)
            };
            if let Some(over) = &arrow.over {
                collect_write_losses(over, &over_path, report);
            }
            if let Some(under) = &arrow.under {
                collect_write_losses(under, &under_path, report);
            }
        }
        Node::Big(big) => {
            collect_write_losses(&big.base, &path.child(0), report);
            if let Some(sub) = &big.sub {
                collect_write_losses(sub, &path.child(1), report);
            }
            if let Some(sup) = &big.sup {
                collect_write_losses(sup, &path.child(2), report);
            }
        }
        Node::Char(ch) if ch.ch as u32 > 0xFFFF => {
            report.lose(
                path.to_string(),
                "Char.ch",
                format!(
                    "the character U+{:04X} has no 16-bit code and is written as U+FFFD",
                    ch.ch as u32
                ),
            );
        }
        Node::Text(text) => {
            for ch in text.text.chars().filter(|ch| *ch as u32 > 0xFFFF) {
                report.lose(
                    path.to_string(),
                    "TextRun.text",
                    format!(
                        "the character U+{:04X} has no 16-bit code and is written as U+FFFD",
                        ch as u32
                    ),
                );
            }
        }
        Node::Error(_) => {
            report.lose(
                path.to_string(),
                "Node.Error",
                "the format has no error record, so the markup is written as plain text",
            );
        }
        Node::Char(_) | Node::Space(_) | Node::Align => {}
        _ => report.lose(
            path.to_string(),
            "node",
            "a node variant this version does not know has no MTEF record and is left out",
        ),
    }
}

/// Record a custom delimiter whose character has no UTF-16 code unit. The writer replaces it
/// with U+FFFD, so the report has to say the character changed.
fn collect_delim_loss(delim: &Delim, path: &Path, field: &'static str, report: &mut Report) {
    if let Delim::Custom(ch) = delim {
        if *ch as u32 > 0xFFFF {
            report.lose(
                path.to_string(),
                field,
                format!(
                    "character U+{:04X} does not fit a UTF-16 code unit",
                    *ch as u32
                ),
            );
        }
    }
}

/// The tree with every font override applied to the characters and text runs it covers.
///
/// The format has no record for a style that covers a range of material, so a font override is
/// spelled by writing the covered characters in the overridden face; borrowing the tree keeps
/// the common case — no overrides at all — free of copying.
fn applied_fonts(node: &Node) -> std::borrow::Cow<'_, Node> {
    if !overrides_font(node) {
        return std::borrow::Cow::Borrowed(node);
    }
    std::borrow::Cow::Owned(apply_font(node, None))
}

/// Whether the tree carries a font override anywhere.
fn overrides_font(node: &Node) -> bool {
    let mut found = false;
    node.walk(&mut |node| {
        found |= matches!(node, Node::Styled(styled) if styled.font.is_some());
    });
    found
}

/// The node with `font` substituted for the face of every character and text run it covers.
fn apply_font(node: &Node, font: Option<Font>) -> Node {
    let apply = |node: &Node| apply_font(node, font);
    match node {
        Node::Row(row) => Node::Row(row.iter().map(apply).collect()),
        Node::Char(ch) => {
            let mut character = Char::new(ch.ch, ch.class, font.unwrap_or(ch.font));
            // The face this override covers replaces the user style; a character the override
            // does not reach keeps its style.
            character.style_ref = if font.is_some() { None } else { ch.style_ref };
            Node::Char(character)
        }
        Node::Text(text) => Node::Text(Box::new(TextRun {
            text: text.text.clone(),
            font: font.unwrap_or(text.font),
        })),
        Node::Space(_) | Node::Align | Node::Error(_) => node.clone(),
        Node::Frac(frac) => Node::Frac(Box::new(mt_core::Frac {
            num: apply(&frac.num),
            den: apply(&frac.den),
            kind: frac.kind,
            small: frac.small,
        })),
        Node::Sqrt(sqrt) => Node::Sqrt(Box::new(mt_core::Sqrt {
            index: sqrt.index.as_ref().map(apply),
            radicand: apply(&sqrt.radicand),
        })),
        Node::Scripts(scripts) => Node::Scripts(Box::new(mt_core::Scripts {
            base: apply(&scripts.base),
            sub: scripts.sub.as_ref().map(apply),
            sup: scripts.sup.as_ref().map(apply),
            precedes: scripts.precedes,
        })),
        Node::Limits(limits) => Node::Limits(Box::new(mt_core::Limits {
            base: apply(&limits.base),
            under: limits.under.as_ref().map(apply),
            over: limits.over.as_ref().map(apply),
            align: limits.align,
        })),
        Node::Fence(fence) => Node::Fence(Box::new(mt_core::Fence {
            open: fence.open,
            close: fence.close,
            body: apply(&fence.body),
            align: fence.align,
        })),
        Node::Matrix(matrix) => Node::Matrix(Box::new(mt_core::Matrix {
            rows: matrix
                .rows
                .iter()
                .map(|row| row.iter().map(apply).collect())
                .collect(),
            line_spacings: matrix.line_spacings.clone(),
            delims: matrix.delims,
            kind: matrix.kind,
            align: matrix.align,
            columns: matrix.columns.clone(),
            stack_align: matrix.stack_align,
            cell_align: matrix.cell_align,
            row_lines: matrix.row_lines.clone(),
            col_lines: matrix.col_lines.clone(),
        })),
        Node::Accent(accent) => Node::Accent(Box::new(mt_core::Accent {
            kind: accent.kind,
            base: apply(&accent.base),
            under: accent.under,
        })),
        Node::LabeledArrow(arrow) => Node::LabeledArrow(Box::new(mt_core::LabeledArrow {
            arrow: arrow.arrow,
            over: arrow.over.as_ref().map(apply),
            under: arrow.under.as_ref().map(apply),
        })),
        Node::Big(big) => Node::Big(Box::new(mt_core::BigOp {
            base: apply(&big.base),
            sub: big.sub.as_ref().map(apply),
            sup: big.sup.as_ref().map(apply),
            limits: big.limits,
        })),
        // A style override that names a font is applied by the substitution above; one that
        // only names a style or a class has no record and keeps its wrapper. A position offset
        // stays on a wrapper of its own when the font wrapper is folded away.
        Node::Styled(styled) => match styled.font {
            Some(override_font) => {
                let body = apply_font(&styled.body, Some(override_font));
                match styled.nudge.filter(|nudge| !nudge.is_zero()) {
                    Some(nudge) => Node::Styled(Box::new(Styled::new(body).with_nudge(nudge))),
                    None => body,
                }
            }
            None => {
                let mut wrapper = Styled::new(apply(&styled.body));
                wrapper.nudge = styled.nudge;
                wrapper.size = styled.size;
                wrapper.style = styled.style;
                wrapper.class = styled.class;
                Node::Styled(Box::new(wrapper))
            }
        },
        // A node variant a later version adds is kept as it is.
        _ => node.clone(),
    }
}

/// The offset one record carries when wrappers nest, or `None` when nothing is left.
fn summed_nudge(outer: Option<Nudge>, inner: Option<Nudge>) -> Option<Nudge> {
    let sum = match (outer, inner) {
        (Some(outer), Some(inner)) => Nudge {
            dx: outer.dx.saturating_add(inner.dx),
            dy: outer.dy.saturating_add(inner.dy),
        },
        (Some(nudge), None) | (None, Some(nudge)) => nudge,
        (None, None) => return None,
    };
    (!sum.is_zero()).then_some(sum)
}

/// The bytes of a nudge offset: two biased bytes, or the extended form for a large component.
fn encode_nudge(nudge: Nudge) -> Vec<u8> {
    if (-128..128).contains(&nudge.dx) && (-128..128).contains(&nudge.dy) {
        vec![
            u8::try_from(nudge.dx + 128).unwrap_or(128),
            u8::try_from(nudge.dy + 128).unwrap_or(128),
        ]
    } else {
        let mut out = vec![128, 128];
        for component in [nudge.dx, nudge.dy] {
            let biased = component.saturating_add(32768).clamp(0, 65535);
            out.extend_from_slice(&(biased as u16).to_le_bytes());
        }
        out
    }
}

/// Put an offset on the first record of `records`, whose options byte follows its tag.
fn inject_nudge(records: &mut Vec<u8>, nudge: Nudge) {
    if let Some(options) = records.get_mut(1) {
        *options |= OPT_NUDGE;
        records.splice(2..2, encode_nudge(nudge));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use super::*;
    use crate::Unit;

    fn writer() -> Writer<'static> {
        Writer {
            out: Vec::new(),
            fonts: Vec::new(),
            prefs: &DEFAULT_PREFERENCES,
            style: MathStyle::Full,
            inline: false,
            nudge: None,
        }
    }

    static DEFAULT_PREFERENCES: LazyLock<Preferences> = LazyLock::new(default_preferences);

    #[test]
    fn values_are_written_in_their_short_or_long_form() {
        let mut writer = writer();
        writer.signed(3);
        writer.signed(-3);
        writer.signed(200);
        writer.signed(-400);
        writer.unsigned(4);
        writer.unsigned(300);
        // Biased by 128 in one byte; `0xFF`, a low byte and a high byte when it does not fit.
        assert_eq!(
            writer.out,
            vec![
                131, 125, 0xFF, 0xC8, 0x80, 0xFF, 0x70, 0x7E, 4, 0xFF, 0x2C, 0x01
            ]
        );
    }

    #[test]
    fn a_wide_variation_takes_two_bytes() {
        let mut writer = writer();
        writer.push_variation(0x70);
        assert_eq!(
            writer.out,
            vec![0x70],
            "the variations in use fit in one byte"
        );

        writer.out.clear();
        writer.push_variation(0x0123);
        assert_eq!(writer.out, vec![0xA3, 0x01]);
    }

    #[test]
    fn dimensions_are_packed_two_to_a_byte() {
        let mut writer = writer();
        writer.dimension_array(&[
            Dimension {
                unit: Unit::Points,
                value: "12".to_owned(),
            },
            Dimension {
                unit: Unit::Percent,
                value: "0.5".to_owned(),
            },
        ]);
        // A unit nibble, the digits of the value, a terminator nibble, and a padding nibble to
        // fill the last byte out.
        assert_eq!(writer.out, vec![2, 0x21, 0x2F, 0x40, 0xA5, 0xF0]);
    }

    #[test]
    fn math_alphabet_faces_use_the_font_position() {
        for (font, letter) in [
            (Font::Script, 'A'),
            (Font::Fraktur, 'g'),
            (Font::DoubleStruck, 'A'),
        ] {
            let math = Math::new(Node::row([Node::Char(Char::new(letter, Class::Ord, font))]));
            let bytes = stream(&math).into_value();
            let (code, _) = math_alphabet(font, letter).expect("a math alphabet letter");
            let expected = [
                0x02,
                0x04,
                0x7f,
                (code & 0xFF) as u8,
                (code >> 8) as u8,
                letter as u8,
            ];
            assert!(
                bytes.windows(6).any(|window| window == expected),
                "{font:?} writes the private-use code and font position"
            );
            let read = crate::parse(&bytes).expect("the written stream is readable");
            assert_eq!(
                crate::write(&read).into_value(),
                bytes,
                "{font:?} round trips"
            );
        }
    }

    #[test]
    fn greek_letters_use_the_greek_faces_and_positions() {
        // The lower- and upper-case Greek styles draw from the Symbol font, so the record names
        // the glyph's legacy position. The two phis name the position the face draws their
        // shapes at, the straight phi at 0x66 and the loopy phi at 0x6A.
        for (ch, font, record) in [
            (
                '\u{03D5}',
                Font::Italic,
                [0x02, 0x04, 0x84, 0xD5, 0x03, 0x66],
            ),
            (
                '\u{03C6}',
                Font::Italic,
                [0x02, 0x04, 0x84, 0xC6, 0x03, 0x6A],
            ),
            (
                '\u{0393}',
                Font::Upright,
                [0x02, 0x04, 0x85, 0x93, 0x03, 0x47],
            ),
        ] {
            let math = Math::new(Node::row([Node::Char(Char::new(ch, Class::Ord, font))]));
            let bytes = stream(&math).into_value();
            assert!(
                bytes.windows(record.len()).any(|window| window == record),
                "{ch:?} in {font:?} is not written as the Greek face record: {bytes:02x?}"
            );
            let read = crate::parse(&bytes).expect("the written stream is readable");
            assert_eq!(
                crate::write(&read).into_value(),
                bytes,
                "{ch:?} in {font:?} does not round trip"
            );
            let Node::Row(row) = &read.body else {
                panic!("expected a row, got {:?}", read.body);
            };
            match row.first() {
                Some(Node::Char(read)) => {
                    assert_eq!(read.ch, ch, "{ch:?} reads back as another character");
                    assert_eq!(read.font, font, "{ch:?} reads back in another face");
                }
                other => panic!("expected a character, got {other:?}"),
            }
        }

        // The hook upsilon is a Greek symbol rather than a lower-case letter, so it keeps the
        // face the tree names instead of the lower-case Greek style.
        let hooked = Math::new(Node::row([Node::Char(Char::new(
            '\u{03D2}',
            Class::Ord,
            Font::Italic,
        ))]));
        let bytes = stream(&hooked).into_value();
        assert!(
            bytes
                .windows(5)
                .any(|window| window == [0x02, 0x00, 0x83, 0xD2, 0x03]),
            "the hook upsilon keeps the variable face: {bytes:02x?}"
        );
    }

    #[test]
    fn the_greek_styles_name_the_symbol_face_under_a_preset() {
        // A style preset fills the Greek slot with the face the preview draws Greek with, which
        // is Times New Roman italic. The recorded position belongs to the Symbol face, so the
        // stream has to declare that face for both Greek slots.
        let mut preferences = default_preferences();
        preferences.styles[3] = StyleDef {
            font: Some(1),
            style: STYLE_ITALIC,
        };
        preferences.styles[4] = StyleDef {
            font: Some(1),
            style: 0,
        };
        let math = Math::new(Node::row([Node::Char(Char::new(
            '\u{03D5}',
            Class::Ord,
            Font::Italic,
        ))]));
        let bytes = crate::write_with_preferences(&math, &preferences).into_value();
        let read = crate::read(&bytes).expect("the written stream is readable");
        assert_eq!(
            read.header.preferences.styles[3],
            StyleDef {
                font: Some(2),
                style: STYLE_ITALIC
            },
            "the lower-case Greek slot names the Symbol definition"
        );
        assert_eq!(
            read.header.preferences.styles[4],
            StyleDef {
                font: Some(2),
                style: 0
            },
            "the upper-case Greek slot names the Symbol definition"
        );
    }

    #[test]
    fn an_equation_without_greek_keeps_the_callers_style_table() {
        // Only a stream that draws Greek may redirect the Greek slots. An equation without
        // Greek leaves the caller's table alone, as the CJK slot does.
        let mut preferences = default_preferences();
        preferences.styles[3] = StyleDef {
            font: Some(1),
            style: STYLE_ITALIC,
        };
        preferences.styles[4] = StyleDef {
            font: Some(1),
            style: 0,
        };
        let math = Math::new(Node::row([Node::variable('x')]));
        let bytes = crate::write_with_preferences(&math, &preferences).into_value();
        let read = crate::read(&bytes).expect("the written stream is readable");
        assert_eq!(read.header.preferences.styles[3], preferences.styles[3]);
        assert_eq!(read.header.preferences.styles[4], preferences.styles[4]);
    }

    #[test]
    fn digits_use_the_number_style() {
        let math = Math::new(Node::row([Node::Char(Char::new(
            '1',
            Class::Ord,
            Font::Upright,
        ))]));
        let bytes = stream(&math).into_value();
        assert!(
            bytes
                .windows(4)
                .any(|window| window == [0x02, 0x00, 0x88, 0x31]),
            "a digit is written with typeface 8"
        );
        let read = crate::parse(&bytes).expect("the written stream is readable");
        assert_eq!(
            crate::write(&read).into_value(),
            bytes,
            "the read-back writes the same bytes"
        );
        match &read.body {
            Node::Row(row) => match row.first() {
                Some(Node::Char(ch)) => {
                    assert_eq!(ch.ch, '1');
                    assert_eq!(ch.font, Font::Upright);
                }
                other => panic!("expected a character, got {other:?}"),
            },
            other => panic!("expected a row, got {other:?}"),
        }
    }
}
