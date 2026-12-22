//! Reader and writer for the equation byte stream a document object embeds.
//!
//! A document stores an equation as an OLE compound file whose `Equation Native` stream holds a
//! small object header followed by the equation itself: a one-byte version, the producer's
//! platform, product and version numbers, the application key, an options byte whose bit 0
//! marks an inline equation ([`mt_core::Math::inline`]), and then a sequence of records. Every
//! record starts with a tag; some tags also carry an options byte, and the record types that
//! describe equation structure — lines, characters, templates, piles and tables — are followed
//! by an object list terminated by an end record.
//!
//! [`parse`] reads such a stream into the [`mt_core`] equation tree, [`write`] turns a tree back
//! into a stream, and [`read_from_ole`]/[`write_into_ole`] take the stream in and out of the
//! compound file around it. [`is_package_wrapped`] reports a compound file that keeps its
//! equation inside a `package` stream instead of at the top level. [`Report`] counts the records a parse consumed and the ones it could
//! not represent, and [`Parsed::header`] reports what the stream says about itself: the
//! application that wrote it, the encodings, the font definitions and the equation preferences.
//!
//! # Records
//!
//! The tags this crate reads are listed below with how each one reaches the tree.
//!
//! | tag | record | mapped to |
//! | --- | --- | --- |
//! | `0x00` | end | ends an object list |
//! | `0x01` | line | a row of the surrounding slot |
//! | `0x02` | character | [`mt_core::Node::Char`], or [`mt_core::Node::Space`] in the spacing style |
//! | `0x03` | template | see the template table below |
//! | `0x04` | pile | [`mt_core::Matrix`] with [`mt_core::MatrixKind::Pile`] |
//! | `0x05` | matrix | [`mt_core::Matrix`], or an array when it draws cell rules |
//! | `0x06` | embellishment | [`mt_core::Node::Accent`] over the character it follows |
//! | `0x07` | ruler | skipped, lost |
//! | `0x08` | font style definition | the face an explicit typeface names |
//! | `0x09`–`0x0E` | sizes | a size class or a recorded size, on the equation or on the material in a slot |
//! | `0x0F`, `0x10` | colour and colour definition | skipped, lost |
//! | `0x11`, `0x13` | font and encoding definitions | [`Header::fonts`], [`Header::encodings`] |
//! | `0x12` | equation preferences | [`Header::preferences`] |
//! | `>= 0x64` | records for later versions | skipped by their own length, lost |
//!
//! A record this crate does not represent is skipped by its own length and counted in
//! [`Report::skipped`]. Records whose contents a save would lose, namely rulers, colours and
//! records for later versions, are also counted in [`Report::lost`]; a tag that is neither
//! defined nor carries a length is the only input that makes a parse fail.
//!
//! # Templates
//!
//! A template record carries a selector, a variation, and the slots of the construct. The
//! selectors this crate maps are:
//!
//! | selectors | template | mapped to |
//! | --- | --- | --- |
//! | 0–9 | fences and intervals | [`mt_core::Fence`] |
//! | 10 | radical | [`mt_core::Sqrt`] |
//! | 11 | fraction | [`mt_core::Frac`], whose `small` slot size is variation 0x0001 |
//! | 12, 13 | underbar and overbar | [`mt_core::Accent`] |
//! | 14 | arrow | [`mt_core::Accent`] without a top or bottom slot, [`mt_core::LabeledArrow`] with one |
//! | 15–22 | large operators | [`mt_core::Big`] |
//! | 23 | limits | [`mt_core::Limits`] |
//! | 24, 25 | horizontal brace and bracket | [`mt_core::Accent`], wrapped in [`mt_core::Limits`] when the small slot carries a label |
//! | 26 | long division | [`mt_core::Matrix`] with [`mt_core::MatrixKind::LongDivision`] |
//! | 27–29 | scripts | [`mt_core::Scripts`], attached to the neighbouring object; variation 0x0001 makes them precede it |
//! | 30 | bra-ket notation | [`mt_core::Fence`] around the slots |
//! | 31–33 | vectors, tildes and hats | [`mt_core::Accent`] |
//! | 34 | arc | [`mt_core::Accent`] |
//! | 35 | joint status | [`mt_core::Accent`] |
//! | 36 | overstrikes | [`mt_core::Accent`], whose variation names the horizontal or diagonal slashes |
//! | 37 | box | [`mt_core::Fence`] drawing no delimiters |
//!
//! # Canonical forms
//!
//! The equation tree can express a few things this format has no record for, and this format can
//! express a few things the tree has no node for. The round trip is exact for everything else —
//! writing a tree, reading it back and writing it again reproduces the first byte stream exactly,
//! which the fidelity corpus in `tests/fidelity.rs` checks — and these are the documented
//! exceptions:
//!
//! * A label on a brace's own side belongs in the horizontal brace template's small slot, so a
//!   [`mt_core::Node::Scripts`] holding a brace accent and a script on that side writes as the
//!   template and reads back as [`mt_core::Limits`] around the accent.
//! * A large operator whose base is a one-character row, the shape the editor's templates build,
//!   writes as the operator template and reads back as the character itself, without the row. The
//!   stream is unchanged when it is written again.
//! * A [`mt_core::LabeledArrow`] with no text slot has no top or bottom slot to set, so it writes
//!   as the arrow accent over an empty base and reads back as an [`mt_core::Accent`].
//! * A style or font override ([`mt_core::Node::Styled`]) has no record of its own. A font
//!   override is written by putting the covered characters in the overridden face, so it reads
//!   back as those characters without the wrapper; a style or class override is dropped, and a
//!   parse never produces one.
//! * The atom class of a character comes from the character itself — the function style forces
//!   [`mt_core::Class::Op`], and every other face recomputes the class from the glyph — so a
//!   class the tree carries but the glyph does not spell is lost.
//! * Operators, relations and large operators outside ASCII are written in a symbol-encoded face
//!   and read back in the text face, which is the face the parsers give them. The face is the
//!   Symbol face when the Adobe Symbol encoding places the character and the extra face at that
//!   encoding's position when it does not, as for `ℓ` and `ℏ`. A character read from the extra
//!   face keeps it. The character record names the code position its face places the character
//!   at, which is how MathType draws both faces.
//! * A symbol both encodings place, such as `∩` or `∪`, is written in the Symbol face. A stream
//!   that saved it in the extra face reads back there and is normalized to the Symbol face on the
//!   next write.
//! * `≔` has no glyph in any face MathType ships. It is written as the colon and the equals sign
//!   the character spells, which is how mathtools builds `\coloneqq`, and reads back as those two
//!   characters. An embellished `≔` is written as the colon carrying the embellishments followed
//!   by the plain equals.
//! * Greek letters are written in the lower- and upper-case Greek styles, which MathType draws
//!   from the Symbol font, so their character records carry the glyph's legacy position and the
//!   stream declares the Symbol definition for both slots. They read back as the italic and
//!   upright characters the parsers give them.
//! * CJK characters are written in the CJK face MathType declares (typeface 12, whose style slot
//!   names the 宋体 font definition) and read back in the text face, which is the face the
//!   parsers give them; writing them again puts them back in the CJK face. A bold or italic CJK
//!   character is written with a style definition of the same font, so its face survives the
//!   round trip.
//! * A character outside the BMP has no 16-bit character code in a character record, so it is
//!   written as [`char::REPLACEMENT_CHARACTER`]. A preview can still draw it from a face that
//!   carries it.
//! * Script, fraktur and double-struck letters are written in the Euclid faces MathType ships,
//!   with the font position carrying the letter. A letterlike symbol Unicode spells in the BMP
//!   is written as that character in the extra face when that face places it, and reads back as
//!   the letter in its face, which is the same construct. A letterlike symbol the extra face has
//!   no position for takes the explicit letter face, like every other letter of the face.
//! * Literal text ([`mt_core::Node::Text`]) is written as its characters and reads back as a row
//!   of characters, and a construct the reader cannot represent ([`mt_core::Node::Error`]) is
//!   written as its text for the same reason.
//! * Explicit spacing ([`mt_core::Node::Space`]) is written as a character in the spacing style,
//!   which carries the width in a private character code: U+EF01 is zero width, U+EF02 is 1/6 em,
//!   U+EF03 the medium space, U+EF04 1/3 em, U+EF05 one em and U+EF06 two em, as
//!   `Translators/Texvc (chars).tdl` defines the virtual spaces. [`mt_core::Space::Sixteenth`] has
//!   no code of its own and reads back as [`mt_core::Space::Thick`], and a negative width and the
//!   point-sized space keep the plain space character and read back as [`mt_core::Space::Thin`],
//!   since MathType's spelling for them is not confirmed.
//! * An alignment point ([`mt_core::Node::Align`]) is written as the marker character MTCode
//!   0xEF00 in typeface 23, which `Translators/Texvc (chars).tdl` spells ` & `, and reads back
//!   as the alignment point. A pile pads every line with alignment points at its end until all
//!   lines carry as many as the widest one, because MathType sizes a column only over the lines
//!   that carry that column's point. Such a stream reads back with the added points.
//! * A delimiter that spells one of the drawn fences ([`mt_core::Delim::Custom`] holding one of
//!   the glyphs a fence template draws) is written with that template and reads back as that
//!   fence's delimiter, and [`mt_core::Delim::Norm`]/[`mt_core::Delim::DoubleBar`] and
//!   [`mt_core::Delim::Arrow`]/[`mt_core::Delim::Angle`] are spellings of the same template. The
//!   double-bar template draws both glyphs from private MTCodes in the fences face, because
//!   neither has a character the faces the stream names draw, and reads them back as the
//!   parallel sign.
//! * Two parallel signs in a row (`U+2225` or `U+2016`) are written as the double-bar fence
//!   MathType saves, with the material between them as its body, and read back as that fence. A
//!   single sign keeps its character record.
//! * A [`mt_core::Fence`] whose body is directly a [`mt_core::Matrix`] reads back as a matrix
//!   carrying those delimiters, which is the same construct spelled the other way round.
//! * A [`mt_core::Matrix`] reads back with an empty column list: the format aligns a whole table
//!   in one step. Each line of a pile reads back in one cell, so the line keeps its items and
//!   their spacing together. A table that draws cell rules reads back as
//!   [`mt_core::MatrixKind::Array`]. A table that carries only a left brace and is left aligned
//!   reads back as [`mt_core::MatrixKind::Cases`]. A one-column
//!   [`mt_core::MatrixKind::Aligned`] that draws no cell rules and centres its cells on the
//!   baseline, with or without delimiters, and an undelimited one-column
//!   [`mt_core::MatrixKind::Matrix`] with the same rules and alignment are written as the pile
//!   MathType uses for gathered material and read back as [`mt_core::MatrixKind::Pile`], except
//!   for that left-brace form. A delimited one-column [`mt_core::MatrixKind::Matrix`] keeps its
//!   table, and any other aligned table reads back as [`mt_core::MatrixKind::Matrix`]. A pile
//!   that draws a partition line or whose cells do not take the baseline alignment is written
//!   as a table record instead, because a pile record can carry neither. A long division
//!   without a quotient row reads back with an empty one.
//! * The vertical alignment fields carry the tree's alignments: a pile's valign is
//!   [`mt_core::Matrix::stack_align`], and a table's valign and v_just are its `stack_align` and
//!   `cell_align`. The v_just field defines the three cell alignments only, so the table's other
//!   two alignments are written as the baseline. All of them read back unchanged.
//! * A table written before partition lines were per-boundary filled every boundary byte with
//!   `0xFF` when it drew lines. The two-bit encoding reads those bytes as dotted, which is what
//!   MathType reads from them, so such a stream now shows dotted lines instead of the solid
//!   lines the old reader assumed.
//! * A large operator template takes a single operator glyph, so a [`mt_core::Big`] whose base
//!   spells more — a function name like `lim` — is written as the limits template with its
//!   scripts as under/over material when it carries any, and as the text it spells when it
//!   carries none; both read back without the operator wrapper.
//! * The alignment of a [`mt_core::Limits`] node has no record and reads back as centred.
//! * A [`mt_core::Limits`] node with neither under nor over material has no limits template:
//!   it writes as its base and reads back as that base rather than as empty limits.
//! * A slot that is drawn but empty — an empty script, limit or root index — is written as an
//!   empty line and reads back as present and empty; a line that is not drawn at all reads back
//!   as an absent slot.
//! * A row holding a single item is written as that item, because the format has no way to tell
//!   a wrapped item from a bare one.
//! * The size class of the equation is written as a size record; the text class has no record of
//!   its own and reads back as the full class.
//! * A [`mt_core::Styled`] that records a class or a size is written as the general size record,
//!   and the material after it returns to the size nesting implies. The reader takes a general
//!   record with a delta or an explicit point size, and the large-delta form, as a recorded size
//!   on the material that follows it in the same line. The shortcut records, and a general record
//!   with no delta, are the sizes the writer derives from nesting: a script slot is set one class
//!   below its surroundings, a limits template sets its limits one class below the base, and a
//!   large operator draws its glyph at the symbol size. Those records return the material to the
//!   size its position implies and record nothing, so a stream MathType wrote reads and writes
//!   back byte-exact.
//! * A character in a user style carries the typeface of that style's slot (9 and 10) rather than
//!   a face. The reader keeps the style on the character and writes the same typeface back, so a
//!   stream with such characters also survives the round trip byte-exact. The face the slot holds
//!   at read time is not recorded on the character.
//!
//! A doubled bar template reads as [`mt_core::AccentKind::Line`] and writes back as one, and a
//! hat, arc or point accent carries the glyph it draws, so the accent kinds this crate cannot
//! spell as a template are written as the nearest one and read back from that glyph.
//! ```
//! use mt_core::{Math, Node};
//! use mt_mtef::{parse_bare, write_bare};
//!
//! let math = Math::new(Node::row([Node::variable('a'), Node::symbol('+', mt_core::Class::Bin)]));
//! let bytes = write_bare(&math).into_value();
//! assert_eq!(parse_bare(&bytes).unwrap(), math);
//! ```

#![forbid(unsafe_code)]

pub mod ole;
mod read;
mod tables;
mod write;

pub use mt_core::Math;
pub use mt_core::report::Report;
pub use ole::{create_ole, is_package_wrapped, read_from_ole, write_into_ole};

use mt_core::Written;
use std::fmt;

// -------------------------------------------------------------------------- stream

/// The equation stream as it sits inside a document object: the object header in front, then
/// the equation data. Both parts are kept so that a stream can be taken apart, understood, and
/// put back together without disturbing the header.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stream {
    /// The object header, whose first four bytes give the offset of the equation data.
    pub preamble: Vec<u8>,
    /// The equation data, starting at the version byte.
    pub body: Vec<u8>,
}

impl Stream {
    /// Split a stream into its header and its equation data.
    ///
    /// The header opens with the offset of the equation data; some writers count that field
    /// itself, others do not, so both readings are tried.
    pub fn split(bytes: &[u8]) -> Result<Self, MtefError> {
        let field: [u8; 4] = bytes
            .get(..4)
            .and_then(|raw| raw.try_into().ok())
            .ok_or(MtefError::Truncated)?;
        let offset = usize::try_from(u32::from_le_bytes(field)).unwrap_or(usize::MAX);
        let start = [offset, offset + 4]
            .into_iter()
            .find(|&start| bytes.get(start) == Some(&VERSION))
            .ok_or(MtefError::Header)?;
        Ok(Self {
            preamble: bytes[..start].to_vec(),
            body: bytes[start..].to_vec(),
        })
    }

    /// The stream as one byte string.
    pub fn into_bytes(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.preamble.len() + self.body.len());
        out.extend_from_slice(&self.preamble);
        out.extend_from_slice(&self.body);
        out
    }

    /// Read the equation data of the stream.
    pub fn parse(&self) -> Result<Math, MtefError> {
        self.read().map(|parsed| parsed.math)
    }

    /// Read the equation and everything the stream says about itself.
    ///
    /// An error that names a position reports it from the start of the whole stream, header
    /// included.
    pub fn read(&self) -> Result<Parsed, MtefError> {
        read_bare(&self.body).map_err(|error| error.shifted(self.preamble.len()))
    }
}

/// The MTEF version this crate reads and writes.
const VERSION: u8 = 5;

// ------------------------------------------------------------------------- reading

/// Read the equation of a complete stream.
pub fn parse(stream: &[u8]) -> Result<Math, MtefError> {
    Ok(read(stream)?.math)
}

/// Read the equation of a bare equation stream, i.e. one starting at the version byte.
pub fn parse_bare(body: &[u8]) -> Result<Math, MtefError> {
    Ok(read_bare(body)?.math)
}

/// Read the equation of a complete stream, with what the stream says about itself and what the
/// reader had to leave out.
pub fn read(stream: &[u8]) -> Result<Parsed, MtefError> {
    Stream::split(stream)?.read()
}

/// Read a bare equation stream, with what the stream says about itself and what the reader had
/// to leave out.
pub fn read_bare(body: &[u8]) -> Result<Parsed, MtefError> {
    read::document(body)
}

/// What a parse recovered besides the tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parsed {
    /// The equation.
    pub math: Math,
    /// What the stream says about itself.
    pub header: Header,
    /// What the reader consumed.
    pub report: Report,
}

impl Parsed {
    /// The preferences this stream declares, when it declares any.
    ///
    /// A stream written before it carried preferences reads back with an empty table, which is
    /// not a preference the author set.
    pub fn declared_preferences(&self) -> Option<Preferences> {
        let preferences = self.header.preferences.clone();
        let declared = !preferences.sizes.is_empty()
            || !preferences.spaces.is_empty()
            || !preferences.styles.is_empty();
        declared.then_some(preferences)
    }
}

/// The clipboard format carrying an equation stream with its preferences.
///
/// The editor, the WPS add-in and the Word add-in all write this format when an equation is
/// copied, and a format-equations baseline reads it back.
pub const CLIPBOARD_FORMAT: &str = "application/x-mathtype-mtef";

/// The stream header and the records that describe the equation rather than build it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Header {
    /// Version of the equation format, always 5 for a stream this crate reads.
    pub version: u8,
    /// Platform the stream was written on: 0 for the Macintosh, 1 for Windows.
    pub platform: u8,
    /// Product that wrote the stream: 0 for MathType, 1 for Equation Editor.
    pub product: u8,
    /// Version of that product.
    pub product_version: u8,
    /// Subversion of that product.
    pub product_subversion: u8,
    /// Application key of the writing application, for example `DSMT6`.
    pub creator: String,
    /// Equation options; bit 0 is set for an inline equation.
    pub options: u8,
    /// Encoding definitions, in the order they were read.
    pub encodings: Vec<String>,
    /// Font definitions, in the order they were read.
    pub fonts: Vec<FontDef>,
    /// The typesizes, spacing and styles the equation was written with.
    pub preferences: Preferences,
}

/// A font name together with the encoding its characters are written in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontDef {
    /// Index of the encoding definition this font is written in.
    pub encoding: usize,
    /// Name of the font.
    pub name: String,
}

/// One character style: the font it is drawn in and its bold and italic bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StyleDef {
    /// Index of the font definition the style is drawn in, or `None` when the style is unused.
    pub font: Option<usize>,
    /// Character style bits: bit 0 is bold, bit 1 is italic.
    pub style: u8,
}

impl StyleDef {
    /// Whether the style is bold.
    pub fn bold(self) -> bool {
        self.style & 0x01 != 0
    }

    /// Whether the style is italic.
    pub fn italic(self) -> bool {
        self.style & 0x02 != 0
    }
}

/// A dimensional value as the equation was authored, kept as text.
///
/// The stream records the value the author typed rather than a rounded number, so it is reported
/// as a string together with the unit it is in. A digit nibble the format does not define is
/// reported as `?`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dimension {
    /// Unit the value is in.
    pub unit: Unit,
    /// The value as written, for example `12` or `0.5`.
    pub value: String,
}

/// A dimensional unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Unit {
    /// Inches.
    Inches,
    /// Centimetres.
    Centimeters,
    /// Points.
    #[default]
    Points,
    /// Picas.
    Picas,
    /// Percent of the size the value is relative to.
    Percent,
    /// A unit the format does not define, reported as the nibble that carried it.
    Other(u8),
}

impl Unit {
    /// The nibble this unit is written as.
    pub(crate) fn code(self) -> u8 {
        match self {
            Unit::Inches => 0,
            Unit::Centimeters => 1,
            Unit::Points => 2,
            Unit::Picas => 3,
            Unit::Percent => 4,
            Unit::Other(code) => code,
        }
    }

    /// The unit a nibble stands for.
    pub(crate) fn from_code(code: u8) -> Self {
        match code {
            0 => Unit::Inches,
            1 => Unit::Centimeters,
            2 => Unit::Points,
            3 => Unit::Picas,
            4 => Unit::Percent,
            other => Unit::Other(other),
        }
    }
}

/// The preferences an equation carries: its typesize table, its spacing table and its styles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preferences {
    /// Typesizes, in the order the stream lists them.
    pub sizes: Vec<Dimension>,
    /// Spacing values, in the order the stream lists them.
    pub spaces: Vec<Dimension>,
    /// One entry per character style, in typeface order.
    pub styles: Vec<StyleDef>,
}

// ------------------------------------------------------------------------- writing

/// Write an equation as a complete stream, object header included.
///
/// The report names what the stream cannot carry, such as a style wrapper's class and size, an
/// error node's markup or a character outside the BMP.
pub fn write(math: &Math) -> Written<Vec<u8>> {
    write::stream(math)
}

/// Write an equation as a bare equation stream, without the object header.
pub fn write_bare(math: &Math) -> Written<Vec<u8>> {
    write::document(math)
}

/// Write an equation as a complete stream, declaring the given equation preferences.
///
/// The preferences are the sizes, spacings and styles the stream lists before the equation, so
/// a stream saved with the preferences a reader captured round-trips unchanged. Three style
/// slots follow the equation instead of the caller: a stream holding a CJK character points slot
/// 12 at the CJK face, and one holding Greek letters in the Greek styles points slots 4 and 5 at
/// the Symbol definition, because those character records carry positions in that face.
pub fn write_with_preferences(math: &Math, preferences: &Preferences) -> Written<Vec<u8>> {
    write::stream_with_preferences(math, preferences)
}

/// Write an equation as a bare equation stream, declaring the given equation preferences.
///
/// The slot rules are those of [`write_with_preferences`].
pub fn write_bare_with_preferences(math: &Math, preferences: &Preferences) -> Written<Vec<u8>> {
    write::document_with_preferences(math, preferences)
}

/// The preferences a stream written without explicit ones declares.
///
/// A style preset layered on top of a stream starts from these values and overrides the entries
/// it models, so the rest of the arrays stay what MathType expects.
pub fn default_preferences() -> Preferences {
    write::default_preferences()
}

/// Number of leading typesize entries that are font sizes: full, sub, subsub, symbol and
/// symbol-script.
const TYPESIZE_FONT_SIZES: usize = 5;

/// The default equation preferences with their font typesizes scaled to a `full` full size.
///
/// The ratios of [`default_preferences`] are kept, so a caller that lays an equation out at a size
/// other than MathType's 12 point default declares the sizes it drew: 7, 5, 18 and 12 points at a
/// 12 point full size scale with it. Entries that are not font sizes stay as they are.
pub fn default_preferences_at(full: f64) -> Preferences {
    preferences_at(&default_preferences(), full)
}

/// `preferences` with their font typesizes scaled to a `full` full size.
///
/// The ratios of the given table are kept, so a document's own typesizes, spacings and styles
/// survive a change of full size. Entries that are not font sizes stay as they are. A table whose
/// first typesize is not a usable point size, and a `full` that is not a usable size, leave the
/// table unchanged.
pub fn preferences_at(preferences: &Preferences, full: f64) -> Preferences {
    let mut scaled = preferences.clone();
    let Some(base) = preferences
        .sizes
        .first()
        .filter(|dimension| dimension.unit == Unit::Points)
        .and_then(|dimension| dimension.value.parse::<f64>().ok())
        .filter(|base| base.is_finite() && *base > 0.0)
    else {
        return scaled;
    };
    // A table already at the requested size is handed back untouched, so loading and saving an
    // object at its own size does not rewrite the entries it declares.
    if (full - base).abs() <= f64::EPSILON {
        return scaled;
    }
    let ratio = full / base;
    if !ratio.is_finite() || ratio <= 0.0 {
        return scaled;
    }
    for dimension in scaled.sizes.iter_mut().take(TYPESIZE_FONT_SIZES) {
        if dimension.unit != Unit::Points {
            continue;
        }
        if let Ok(value) = dimension.value.parse::<f64>() {
            dimension.value = short_number(value * ratio);
        }
    }
    scaled
}

/// `value` rounded to a thousandth, without a trailing `.0` or trailing zeros.
fn short_number(value: f64) -> String {
    let mut text = format!("{}", (value * 1000.0).round() / 1000.0);
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    text
}

// --------------------------------------------------------------------------- errors

/// Why a stream could not be read or written.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MtefError {
    /// The stream ended in the middle of a record.
    Truncated,
    /// The stream header does not open with the version this crate reads.
    Version(u8),
    /// The header does not say where the equation data starts.
    Header,
    /// A record tag that is neither defined nor carries its own length.
    UnknownRecord {
        /// The unrecognized tag.
        tag: u8,
        /// Position of the tag from the start of the stream, or from the start of the bare
        /// equation data when reading a body.
        offset: usize,
        /// Records read before the tag.
        records: usize,
    },
    /// The object lists nest deeper than the reader accepts.
    Nesting,
    /// A compound file holds no equation stream, not even inside a `package` stream.
    NoEquationStream,
    /// The compound file around the equation could not be read or written.
    Ole(String),
}

impl fmt::Display for MtefError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MtefError::Truncated => f.write_str("the stream ends in the middle of a record"),
            MtefError::Version(version) => {
                write!(f, "unsupported equation format version {version}")
            }
            MtefError::Header => {
                f.write_str("the stream header does not give the offset of the equation data")
            }
            MtefError::UnknownRecord {
                tag,
                offset,
                records,
            } => write!(
                f,
                "unknown record tag {tag:#04X} at offset {offset:#06X} after {records} records"
            ),
            MtefError::Nesting => f.write_str("the object lists nest too deeply"),
            MtefError::NoEquationStream => f.write_str(
                "the object holds no equation stream (looked at the top level and inside package streams)",
            ),
            MtefError::Ole(reason) => write!(f, "compound file error: {reason}"),
        }
    }
}

impl MtefError {
    /// Move the position an error names from the equation data into the whole stream.
    fn shifted(self, base: usize) -> Self {
        match self {
            MtefError::UnknownRecord {
                tag,
                offset,
                records,
            } => MtefError::UnknownRecord {
                tag,
                offset: offset.saturating_add(base),
                records,
            },
            other => other,
        }
    }
}

impl std::error::Error for MtefError {}

impl mt_core::ConvertError for MtefError {
    fn kind(&self) -> &'static str {
        match self {
            MtefError::Truncated => "mtef-truncated",
            MtefError::Version(_) => "mtef-version",
            MtefError::Header => "mtef-header",
            MtefError::UnknownRecord { .. } => "mtef-unknown-record",
            MtefError::Nesting => "mtef-nesting",
            MtefError::NoEquationStream => "mtef-no-equation-stream",
            MtefError::Ole(_) => "mtef-ole",
        }
    }

    fn position(&self) -> Option<usize> {
        match self {
            MtefError::UnknownRecord { offset, .. } => Some(*offset),
            _ => None,
        }
    }
}

impl From<std::io::Error> for MtefError {
    fn from(error: std::io::Error) -> Self {
        MtefError::Ole(error.to_string())
    }
}
