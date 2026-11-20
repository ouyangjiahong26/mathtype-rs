//! Glyph measurements and the faces previews draw with.
//!
//! Layout asks for advances and extents in em units, so the font's design units are divided by
//! its units-per-em. The math axis comes from the main font's OpenType MATH table when present,
//! which is what makes fractions and delimiters sit the way the font designer intended.
//!
//! Latin Modern Math is the fallback for every glyph and the source of the math constants. A
//! preview also uses the faces MathType writes with: Times New Roman for text, Arial for
//! sans-serif, Courier New for monospace, Symbol for the symbol face, MT Extra for the extra
//! face, and MathType's Euclid fonts for script, double-struck and fraktur. The text, sans, mono,
//! symbol and extra faces are read from the directory [`FONT_DIR_ENV`] names or from the machine.
//! The Euclid letter faces are read from that directory alone, since they are not installed with
//! anything. Latin Modern Math is the only face compiled in, because it is the only one of them
//! the package may ship.
//!
//! The three face families resolve a character differently. Euclid letter faces carry no cmap
//! entry for the Mathematical Alphanumeric Symbols block, so a letter is found by its PostScript
//! glyph name after the variant codepoint is mapped back to the plain letter. Text faces look the
//! plain letter up in their own cmap. Symbol and MT Extra place their characters at legacy code
//! positions, so the character is translated before lookup.

use std::path::Path;
use std::sync::{Arc, LazyLock};

use mt_core::Font;
use mt_layout::{FontMetrics, math_base, math_variant};
use ttf_parser::{Face, GlyphId, PlatformId};

/// Bundled open-licensed math font, the same face the editor draws with.
pub const MATH_FONT: &[u8] = include_bytes!("../assets/fonts/latinmodern-math.otf");

/// Environment variable naming a directory that supplies the preview faces: the MathType Euclid
/// letters and the text faces named by the file tables below.
pub const FONT_DIR_ENV: &str = "MATHTYPE_RS_FONT_DIR";

/// The file names under [`FONT_DIR_ENV`] for the four styles of each text family, upright,
/// italic, bold and bold italic.
const TEXT_FILES: [&str; 4] = ["times.ttf", "timesi.ttf", "timesbd.ttf", "timesbi.ttf"];
const SANS_FILES: [&str; 4] = ["arial.ttf", "ariali.ttf", "arialbd.ttf", "arialbi.ttf"];
const MONO_FILE: &str = "cour.ttf";
const SYMBOL_FILE: &str = "symbol.ttf";
const EXTRA_FILE: &str = "mtextra.ttf";

/// A face slot a preview can fill independently of the others.
#[derive(Clone, Copy)]
enum Slot {
    Text(usize),
    Sans(usize),
    Mono,
    Symbol,
    Extra,
    Script,
    BoldScript,
    DoubleStruck,
    Fraktur,
    BoldFraktur,
}

/// The faces a preview is drawn with: the main math face, the optional text faces and the
/// optional MathType letter faces.
///
/// Every glyph is resolved through [`Faces::glyph`], which looks in the face named by the
/// [`Font`] first and falls back to the main face. Metrics go through the same lookup, so a
/// laid-out box and the picture drawn from it always use the same glyph.
pub struct Faces {
    main: Face<'static>,
    text: [Option<Face<'static>>; 4],
    sans: [Option<Face<'static>>; 4],
    mono: Option<Face<'static>>,
    symbol: Option<Face<'static>>,
    extra: Option<Face<'static>>,
    script: Option<Face<'static>>,
    bold_script: Option<Face<'static>>,
    double_struck: Option<Face<'static>>,
    fraktur: Option<Face<'static>>,
    bold_fraktur: Option<Face<'static>>,
}

impl Faces {
    /// A face set with `face` as the only face.
    fn from_main(face: Face<'static>) -> Self {
        Self {
            main: face,
            text: [None, None, None, None],
            sans: [None, None, None, None],
            mono: None,
            symbol: None,
            extra: None,
            script: None,
            bold_script: None,
            double_struck: None,
            fraktur: None,
            bold_fraktur: None,
        }
    }

    /// Latin Modern Math alone, i.e. the shape previews have without any face from a directory or
    /// from the machine.
    pub fn latin_modern() -> Option<Self> {
        Some(Self::from_main(parse_face(MATH_FONT)?))
    }

    /// Load the optional faces from `dir`, keeping the compiled-in Latin Modern Math as main face.
    ///
    /// The directory may hold any subset of `eumat1.ttf`, `eumat1b.ttf`, `eumat2.ttf`,
    /// `eufrak.ttf`, `eufrakb.ttf` and the text faces named by [`TEXT_FILES`], [`SANS_FILES`],
    /// [`MONO_FILE`], [`SYMBOL_FILE`] and [`EXTRA_FILE`]. Names are matched case-insensitively.
    /// A file that is absent or unreadable leaves its slot empty, so the main face covers it. The
    /// bytes are leaked because a [`Face`] borrows its data for as long
    /// as it lives. [`Faces::load`] caches the result, so the configured directory is read once
    /// per process. Calling `from_dir` directly loads and leaks a set per call.
    pub fn from_dir(dir: &Path) -> Option<Self> {
        let mut faces = Self::latin_modern()?;
        faces.load_dir(dir);
        Some(faces)
    }

    /// Fill every slot `dir` has a file for.
    fn load_dir(&mut self, dir: &Path) {
        for (slot, name) in [
            (Slot::Script, "eumat1.ttf"),
            (Slot::BoldScript, "eumat1b.ttf"),
            (Slot::DoubleStruck, "eumat2.ttf"),
            (Slot::Fraktur, "eufrak.ttf"),
            (Slot::BoldFraktur, "eufrakb.ttf"),
            (Slot::Mono, MONO_FILE),
            (Slot::Symbol, SYMBOL_FILE),
            (Slot::Extra, EXTRA_FILE),
        ] {
            if let Some(face) = read_face(dir, name) {
                self.set_slot(slot, face);
            }
        }
        for (index, name) in TEXT_FILES.iter().enumerate() {
            if let Some(face) = read_face(dir, name) {
                self.set_slot(Slot::Text(index), face);
            }
        }
        for (index, name) in SANS_FILES.iter().enumerate() {
            if let Some(face) = read_face(dir, name) {
                self.set_slot(Slot::Sans(index), face);
            }
        }
    }

    /// Fill the empty text slots from the machine's installed fonts.
    fn load_system(&mut self) {
        for (slot, family) in [
            (Slot::Text(0), "Times New Roman"),
            (Slot::Text(1), "Times New Roman"),
            (Slot::Text(2), "Times New Roman"),
            (Slot::Text(3), "Times New Roman"),
            (Slot::Sans(0), "Arial"),
            (Slot::Sans(1), "Arial"),
            (Slot::Sans(2), "Arial"),
            (Slot::Sans(3), "Arial"),
            (Slot::Mono, "Courier New"),
            (Slot::Symbol, "Symbol"),
            (Slot::Extra, "MT Extra"),
        ] {
            if self.slot(slot).is_some() {
                continue;
            }
            let style = match slot {
                Slot::Text(index) | Slot::Sans(index) => Some(style_of(index)),
                _ => None,
            };
            if let Some(face) = system_face(family, style) {
                self.set_slot(slot, face);
            }
        }
    }

    fn slot(&self, slot: Slot) -> Option<&Face<'static>> {
        match slot {
            Slot::Text(index) => self.text[index].as_ref(),
            Slot::Sans(index) => self.sans[index].as_ref(),
            Slot::Mono => self.mono.as_ref(),
            Slot::Symbol => self.symbol.as_ref(),
            Slot::Extra => self.extra.as_ref(),
            Slot::Script => self.script.as_ref(),
            Slot::BoldScript => self.bold_script.as_ref(),
            Slot::DoubleStruck => self.double_struck.as_ref(),
            Slot::Fraktur => self.fraktur.as_ref(),
            Slot::BoldFraktur => self.bold_fraktur.as_ref(),
        }
    }

    fn set_slot(&mut self, slot: Slot, face: Face<'static>) {
        let target = match slot {
            Slot::Text(index) => &mut self.text[index],
            Slot::Sans(index) => &mut self.sans[index],
            Slot::Mono => &mut self.mono,
            Slot::Symbol => &mut self.symbol,
            Slot::Extra => &mut self.extra,
            Slot::Script => &mut self.script,
            Slot::BoldScript => &mut self.bold_script,
            Slot::DoubleStruck => &mut self.double_struck,
            Slot::Fraktur => &mut self.fraktur,
            Slot::BoldFraktur => &mut self.bold_fraktur,
        };
        *target = Some(face);
    }

    /// The faces the process should draw with, loaded once and shared afterwards.
    ///
    /// Latin Modern Math comes first, a configured [`FONT_DIR_ENV`] directory fills the slots it
    /// holds files for, and the machine's installed fonts fill the text, sans, mono, symbol and
    /// extra slots that are still empty. The letter faces have no installed counterpart, so a
    /// missing one stays on the main face. Rendering never fails for want of a font.
    pub fn load() -> Arc<Self> {
        static SHARED: LazyLock<Arc<Faces>> = LazyLock::new(|| Arc::new(Faces::load_owned()));
        Arc::clone(&SHARED)
    }

    /// Read the configured and installed faces without consulting the process cache.
    fn load_owned() -> Self {
        let mut faces = Self::latin_modern().expect("the bundled Latin Modern Math font parses");
        if let Some(dir) = std::env::var_os(FONT_DIR_ENV) {
            faces.load_dir(Path::new(&dir));
        }
        faces.load_system();
        faces
    }

    /// The main face, which every glyph not covered by another face is taken from.
    pub fn main(&self) -> &Face<'static> {
        &self.main
    }

    /// The letter face `font` selects, or `None` when the font is drawn from the main face.
    pub fn letter_face(&self, font: Font) -> Option<&Face<'static>> {
        match font {
            Font::Script => self.script.as_ref(),
            Font::BoldScript => self.bold_script.as_ref(),
            Font::DoubleStruck => self.double_struck.as_ref(),
            Font::Fraktur => self.fraktur.as_ref(),
            Font::BoldFraktur => self.bold_fraktur.as_ref(),
            _ => None,
        }
    }

    /// The text face `font` selects: Times New Roman, Arial or Courier New.
    ///
    /// `None` when the face is missing, or when `font` is not a text face.
    pub fn text_face(&self, font: Font) -> Option<&Face<'static>> {
        match font {
            Font::Upright => self.text[0].as_ref(),
            Font::Italic => self.text[1].as_ref(),
            Font::Bold => self.text[2].as_ref(),
            Font::BoldItalic => self.text[3].as_ref(),
            Font::SansSerif => self.sans[0].as_ref(),
            Font::SansSerifItalic => self.sans[1].as_ref(),
            Font::SansSerifBold => self.sans[2].as_ref(),
            Font::SansSerifBoldItalic => self.sans[3].as_ref(),
            Font::Monospace => self.mono.as_ref(),
            _ => None,
        }
    }

    /// The face and glyph `ch` is drawn with, or `None` when no face has ink for it.
    ///
    /// A letter face is consulted only for an ASCII letter. The box carries the mathematical
    /// alphanumeric variant codepoint, so the variant is mapped back to the plain letter, named
    /// `A`, `a` and so on in the Euclid fonts. A text face looks the plain letter up directly.
    /// Symbol and MT Extra place their characters at legacy code positions, so `ch` is
    /// translated before lookup. Whatever the selected face lacks falls back to the main face.
    pub fn glyph(&self, ch: char, font: Font) -> Option<(&Face<'static>, GlyphId)> {
        if let Some(face) = self.letter_face(font) {
            let base = math_base(ch).unwrap_or(ch);
            if base.is_ascii_alphabetic() {
                let mut buffer = [0_u8; 4];
                if let Some(glyph) = face.glyph_index_by_name(base.encode_utf8(&mut buffer)) {
                    return Some((face, glyph));
                }
            }
        }
        if font == Font::Symbol {
            if let Some(face) = &self.symbol {
                if let Some(glyph) = symbol_glyph(face, ch) {
                    return Some((face, glyph));
                }
            }
        } else if font == Font::Extra {
            if let Some(face) = &self.extra {
                if let Some(glyph) = extra_glyph(face, ch) {
                    return Some((face, glyph));
                }
            }
        } else if let Some(face) = self.text_face(font) {
            if let Some(glyph) = face.glyph_index(text_base(ch, font)) {
                return Some((face, glyph));
            }
        }
        self.main.glyph_index(ch).map(|glyph| (&self.main, glyph))
    }
}

/// The plain character behind a styled variant in a text face.
///
/// Only a character the face itself would spell as the variant is mapped back. Letterlike
/// symbols such as ℝ or ℂ keep their own codepoint even though [`math_base`] also knows them,
/// because a text face draws them as those characters rather than as their plain letters.
fn text_base(ch: char, font: Font) -> char {
    math_base(ch)
        .filter(|&base| math_variant(base, font) == ch)
        .unwrap_or(ch)
}

/// The bold and italic flags a style slot carries, from its index in the file tables.
fn style_of(index: usize) -> (bool, bool) {
    match index {
        1 => (false, true),
        2 => (true, false),
        3 => (true, true),
        _ => (false, false),
    }
}

/// Unicode character and its code position in the Symbol font's legacy encoding.
///
/// Derived from the Adobe Symbol encoding: the code-to-name table of
/// `StandardSymbolsPS.afm`, whose names the Adobe Glyph List maps to Unicode.
/// Characters outside the table keep their plain codepoint, if the face has one.
const SYMBOL_CODES: &[(char, u8)] = &[
    ('\u{00AC}', 0xD8),
    ('\u{00B0}', 0xB0),
    ('\u{00B1}', 0xB1),
    ('\u{00B5}', 0x6D),
    ('\u{00D7}', 0xB4),
    ('\u{00F7}', 0xB8),
    ('\u{0192}', 0xA6),
    ('\u{0391}', 0x41),
    ('\u{0392}', 0x42),
    ('\u{0393}', 0x47),
    ('\u{0394}', 0x44),
    ('\u{0395}', 0x45),
    ('\u{0396}', 0x5A),
    ('\u{0397}', 0x48),
    ('\u{0398}', 0x51),
    ('\u{0399}', 0x49),
    ('\u{039A}', 0x4B),
    ('\u{039B}', 0x4C),
    ('\u{039C}', 0x4D),
    ('\u{039D}', 0x4E),
    ('\u{039E}', 0x58),
    ('\u{039F}', 0x4F),
    ('\u{03A0}', 0x50),
    ('\u{03A1}', 0x52),
    ('\u{03A3}', 0x53),
    ('\u{03A4}', 0x54),
    ('\u{03A5}', 0x55),
    ('\u{03A6}', 0x46),
    ('\u{03A7}', 0x43),
    ('\u{03A8}', 0x59),
    ('\u{03A9}', 0x57),
    ('\u{03B1}', 0x61),
    ('\u{03B2}', 0x62),
    ('\u{03B3}', 0x67),
    ('\u{03B4}', 0x64),
    ('\u{03B5}', 0x65),
    ('\u{03B6}', 0x7A),
    ('\u{03B7}', 0x68),
    ('\u{03B8}', 0x71),
    ('\u{03B9}', 0x69),
    ('\u{03BA}', 0x6B),
    ('\u{03BB}', 0x6C),
    ('\u{03BC}', 0x6D),
    ('\u{03BD}', 0x6E),
    ('\u{03BE}', 0x78),
    ('\u{03BF}', 0x6F),
    ('\u{03C0}', 0x70),
    ('\u{03C1}', 0x72),
    ('\u{03C2}', 0x56),
    ('\u{03C3}', 0x73),
    ('\u{03C4}', 0x74),
    ('\u{03C5}', 0x75),
    ('\u{03C6}', 0x66),
    ('\u{03C7}', 0x63),
    ('\u{03C8}', 0x79),
    ('\u{03C9}', 0x77),
    ('\u{03D1}', 0x4A),
    ('\u{03D2}', 0xA1),
    ('\u{03D5}', 0x6A),
    ('\u{03D6}', 0x76),
    ('\u{2022}', 0xB7),
    ('\u{2026}', 0xBC),
    ('\u{2032}', 0xA2),
    ('\u{2033}', 0xB2),
    ('\u{2044}', 0xA4),
    ('\u{20AC}', 0xA0),
    ('\u{2111}', 0xC1),
    ('\u{2118}', 0xC3),
    ('\u{211C}', 0xC2),
    ('\u{2126}', 0x57),
    ('\u{2135}', 0xC0),
    ('\u{2190}', 0xAC),
    ('\u{2191}', 0xAD),
    ('\u{2192}', 0xAE),
    ('\u{2193}', 0xAF),
    ('\u{2194}', 0xAB),
    ('\u{21B5}', 0xBF),
    ('\u{21D0}', 0xDC),
    ('\u{21D1}', 0xDD),
    ('\u{21D2}', 0xDE),
    ('\u{21D3}', 0xDF),
    ('\u{21D4}', 0xDB),
    ('\u{2200}', 0x22),
    ('\u{2202}', 0xB6),
    ('\u{2203}', 0x24),
    ('\u{2205}', 0xC6),
    ('\u{2206}', 0x44),
    ('\u{2207}', 0xD1),
    ('\u{2208}', 0xCE),
    ('\u{2209}', 0xCF),
    ('\u{220B}', 0x27),
    ('\u{220F}', 0xD5),
    ('\u{2211}', 0xE5),
    ('\u{2212}', 0x2D),
    ('\u{2217}', 0x2A),
    ('\u{221A}', 0xD6),
    ('\u{221D}', 0xB5),
    ('\u{221E}', 0xA5),
    ('\u{2220}', 0xD0),
    ('\u{2227}', 0xD9),
    ('\u{2228}', 0xDA),
    ('\u{2229}', 0xC7),
    ('\u{222A}', 0xC8),
    ('\u{222B}', 0xF2),
    ('\u{2234}', 0x5C),
    ('\u{223C}', 0x7E),
    ('\u{2245}', 0x40),
    ('\u{2248}', 0xBB),
    ('\u{2260}', 0xB9),
    ('\u{2261}', 0xBA),
    ('\u{2264}', 0xA3),
    ('\u{2265}', 0xB3),
    ('\u{2282}', 0xCC),
    ('\u{2283}', 0xC9),
    ('\u{2284}', 0xCB),
    ('\u{2286}', 0xCD),
    ('\u{2287}', 0xCA),
    ('\u{2295}', 0xC5),
    ('\u{2297}', 0xC4),
    ('\u{22A5}', 0x5E),
    ('\u{22C5}', 0xD7),
    ('\u{2320}', 0xF3),
    ('\u{2321}', 0xF5),
    ('\u{2329}', 0xE1),
    ('\u{232A}', 0xF1),
    ('\u{25CA}', 0xE0),
    ('\u{2660}', 0xAA),
    ('\u{2663}', 0xA7),
    ('\u{2665}', 0xA9),
    ('\u{2666}', 0xA8),
];

/// The glyph `ch` takes in the Symbol face, whose characters sit at legacy code positions.
fn symbol_glyph(face: &Face<'_>, ch: char) -> Option<GlyphId> {
    symbol_code(ch)
        .and_then(|code| legacy_glyph(face, code))
        .or_else(|| face.glyph_index(ch))
}

/// The code position `ch` takes in the Symbol font's legacy encoding.
fn symbol_code(ch: char) -> Option<u8> {
    if ch.is_ascii() {
        return Some(ch as u8);
    }
    SYMBOL_CODES
        .binary_search_by_key(&ch, |(character, _)| *character)
        .ok()
        .map(|index| SYMBOL_CODES[index].1)
}

/// Unicode character and its code position in MT Extra's legacy encoding.
///
/// MT Extra holds the marks MathType's other faces lack, at the positions of the MathType
/// Extra encoding recorded in Mozilla's MathML font notes:
/// <https://www-archive.mozilla.org/projects/mathml/fonts/encoding/mtextra.html>.
/// Characters outside the table keep their plain codepoint, if the face has one.
const MT_EXTRA_CODES: &[(char, u8)] = &[
    ('\u{019B}', 0x44),
    ('\u{0300}', 0x23),
    ('\u{0302}', 0x24),
    ('\u{0303}', 0x25),
    ('\u{0307}', 0x26),
    ('\u{2026}', 0x4B),
    ('\u{2035}', 0x60),
    ('\u{20D0}', 0x77),
    ('\u{20D1}', 0x76),
    ('\u{20D6}', 0x73),
    ('\u{20D7}', 0x72),
    ('\u{20E1}', 0x74),
    ('\u{210F}', 0x68),
    ('\u{2113}', 0x6C),
    ('\u{2195}', 0x62),
    ('\u{21A6}', 0x61),
    ('\u{21D5}', 0x63),
    ('\u{2210}', 0x43),
    ('\u{2213}', 0x6D),
    ('\u{2218}', 0x6F),
    ('\u{2229}', 0x49),
    ('\u{222A}', 0x55),
    ('\u{2235}', 0x51),
    ('\u{227A}', 0x70),
    ('\u{227B}', 0x66),
    ('\u{22EE}', 0x4D),
    ('\u{22EF}', 0x4C),
    ('\u{22F0}', 0x4E),
    ('\u{22F1}', 0x4F),
    ('\u{25B9}', 0x3E),
    ('\u{25C3}', 0x3C),
    ('\u{FE36}', 0x7B),
    ('\u{FE38}', 0x7D),
];

/// The glyph `ch` takes in MT Extra, which places its marks at legacy code positions.
fn extra_glyph(face: &Face<'_>, ch: char) -> Option<GlyphId> {
    extra_code(ch)
        .and_then(|code| legacy_glyph(face, code))
        .or_else(|| face.glyph_index(ch))
}

/// The code position `ch` takes in MT Extra's legacy encoding.
fn extra_code(ch: char) -> Option<u8> {
    MT_EXTRA_CODES
        .binary_search_by_key(&ch, |(character, _)| *character)
        .ok()
        .map(|index| MT_EXTRA_CODES[index].1)
}

/// The glyph at `code` in a face whose cmap uses the platform's legacy symbol encoding.
///
/// A symbol font carries no Unicode cmap. Its Windows subtable maps `0xF000 + code`, and its
/// Macintosh subtable maps the code itself.
fn legacy_glyph(face: &Face<'_>, code: u8) -> Option<GlyphId> {
    let cmap = face.tables().cmap.as_ref()?;
    let mut macintosh = None;
    for subtable in cmap.subtables {
        if subtable.platform_id == PlatformId::Windows && subtable.encoding_id == 0 {
            if let Some(glyph) = subtable.glyph_index(0xF000 + u32::from(code)) {
                return Some(glyph);
            }
        } else if subtable.platform_id == PlatformId::Macintosh && subtable.encoding_id == 0 {
            macintosh = subtable.glyph_index(u32::from(code)).or(macintosh);
        }
    }
    macintosh
}

/// Parse `data` as a face, rejecting data that reports no units per em.
fn parse_face(data: &'static [u8]) -> Option<Face<'static>> {
    let face = Face::parse(data, 0).ok()?;
    (face.units_per_em() > 0).then_some(face)
}

/// The path of `name` in `dir`, matched case-insensitively when the exact name is absent.
fn face_path(dir: &Path, name: &str) -> Option<std::path::PathBuf> {
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let matches = entry
            .file_name()
            .to_str()
            .is_some_and(|candidate| candidate.eq_ignore_ascii_case(name));
        if matches {
            return Some(entry.path());
        }
    }
    None
}

/// Read and parse one face from `dir`, matching `name` case-insensitively.
fn read_face(dir: &Path, name: &str) -> Option<Face<'static>> {
    parse_leaked(std::fs::read(face_path(dir, name)?).ok()?)
}

/// Read `path` when it carries `family` and the requested style, leaking only an accepted face.
///
/// A rejected candidate is parsed against borrowed bytes, so a metric-compatible face that
/// `fc-match` offers for a missing family does not stay in memory for the process lifetime.
#[cfg(any(unix, windows))]
fn read_matching_face(
    path: &Path,
    family: &str,
    style: Option<(bool, bool)>,
) -> Option<Face<'static>> {
    let bytes = std::fs::read(path).ok()?;
    let face = Face::parse(&bytes, 0).ok()?;
    if face.units_per_em() == 0 || !matches_face(&face, family, style) {
        return None;
    }
    parse_leaked(bytes)
}

/// Parse `bytes` as a face, leaking them for the face's lifetime.
fn parse_leaked(bytes: Vec<u8>) -> Option<Face<'static>> {
    let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    parse_face(bytes)
}

/// A face installed on this machine, or `None` when it is absent or has the wrong style.
///
/// `style` is the bold and italic flags to require; `None` accepts the family's only face.
#[cfg(unix)]
fn system_face(family: &str, style: Option<(bool, bool)>) -> Option<Face<'static>> {
    fc_match_face(family, style).or_else(|| platform_face(family, style))
}

/// The face fontconfig names for `family` and `style`.
#[cfg(unix)]
fn fc_match_face(family: &str, style: Option<(bool, bool)>) -> Option<Face<'static>> {
    let pattern = match style {
        Some((false, false)) => format!("{family}:style=Regular"),
        Some((false, true)) => format!("{family}:style=Italic"),
        Some((true, false)) => format!("{family}:style=Bold"),
        Some((true, true)) => format!("{family}:style=Bold Italic"),
        None => family.to_owned(),
    };
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", &pattern])
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    read_matching_face(Path::new(&path), family, style)
}

/// The face the platform's font directories hold for `family` and `style`.
#[cfg(target_os = "macos")]
fn platform_face(family: &str, style: Option<(bool, bool)>) -> Option<Face<'static>> {
    let names = mac_face_names(family, style)?;
    for directory in [
        "/System/Library/Fonts/Supplemental",
        "/Library/Fonts/Microsoft",
        "/Library/Fonts",
        "/System/Library/Fonts",
    ] {
        for name in names {
            if let Some(path) = face_path(Path::new(directory), name) {
                if let Some(face) = read_matching_face(&path, family, style) {
                    return Some(face);
                }
            }
        }
    }
    None
}

/// The file names macOS gives the face for `family` and `style`.
///
/// The table stays compiled on every platform so the Linux test run type-checks and covers it.
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
fn mac_face_names(family: &str, style: Option<(bool, bool)>) -> Option<&'static [&'static str]> {
    Some(match (family, style) {
        ("Times New Roman", Some((false, false))) => &["Times New Roman.ttf"],
        ("Times New Roman", Some((false, true))) => &["Times New Roman Italic.ttf"],
        ("Times New Roman", Some((true, false))) => &["Times New Roman Bold.ttf"],
        ("Times New Roman", Some((true, true))) => &["Times New Roman Bold Italic.ttf"],
        ("Arial", Some((false, false))) => &["Arial.ttf"],
        ("Arial", Some((false, true))) => &["Arial Italic.ttf"],
        ("Arial", Some((true, false))) => &["Arial Bold.ttf"],
        ("Arial", Some((true, true))) => &["Arial Bold Italic.ttf"],
        ("Courier New", None) => &["Courier New.ttf"],
        ("Symbol", None) => &["Symbol.ttf"],
        ("MT Extra", None) => &["MTEXTRA.TTF"],
        _ => return None,
    })
}

/// Font directories are only consulted on macOS.
#[cfg(all(unix, not(target_os = "macos")))]
fn platform_face(_family: &str, _style: Option<(bool, bool)>) -> Option<Face<'static>> {
    None
}

/// A face installed in the Windows font directory.
#[cfg(windows)]
fn system_face(family: &str, style: Option<(bool, bool)>) -> Option<Face<'static>> {
    let directory = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        .join("Fonts");
    let names: &[&str] = match family {
        "Times New Roman" => &TEXT_FILES,
        "Arial" => &SANS_FILES,
        "Courier New" => &[MONO_FILE],
        "Symbol" => &[SYMBOL_FILE],
        _ => &[EXTRA_FILE],
    };
    let index = match style {
        None => 0,
        Some((bold, italic)) => match (bold, italic) {
            (false, false) => 0,
            (false, true) => 1,
            (true, false) => 2,
            (true, true) => 3,
        },
    };
    let name = names.get(index)?;
    let path = face_path(&directory, name)?;
    read_matching_face(&path, family, style)
}

/// Other platforms have no font lookup this crate can rely on.
#[cfg(not(any(unix, windows)))]
fn system_face(_family: &str, _style: Option<(bool, bool)>) -> Option<Face<'static>> {
    None
}

/// Whether `face` carries `family` and, when required, the requested bold and italic style.
fn matches_face(face: &Face<'_>, family: &str, style: Option<(bool, bool)>) -> bool {
    let named = face.names().into_iter().any(|name| {
        matches!(name.name_id, 1 | 16)
            && name
                .to_string()
                .is_some_and(|value| value.eq_ignore_ascii_case(family))
    });
    named && style.is_none_or(|(bold, italic)| face.is_bold() == bold && face.is_italic() == italic)
}

/// Metrics read from the faces a preview is drawn with.
pub struct FaceMetrics {
    faces: Arc<Faces>,
    axis_height: f64,
    math_leading: f64,
}

impl FaceMetrics {
    /// Parse `data` as the only face, with no other face.
    ///
    /// This is the Latin Modern path: every glyph is taken from `data`.
    pub fn parse(data: &'static [u8], index: u32) -> Option<Self> {
        let face = Face::parse(data, index).ok()?;
        if face.units_per_em() == 0 {
            return None;
        }
        Some(Self::from_faces(Faces::from_main(face)))
    }

    /// Metrics from [`Faces::load`], sharing the process-wide face set and never failing.
    pub fn load() -> Self {
        Self::from_shared(Faces::load())
    }

    /// Metrics for an already built face set.
    pub fn from_faces(faces: Faces) -> Self {
        Self::from_shared(Arc::new(faces))
    }

    fn from_shared(faces: Arc<Faces>) -> Self {
        let units_per_em = f64::from(faces.main().units_per_em());
        let constants = faces.main().tables().math.and_then(|math| math.constants);
        let axis_height = constants
            .map(|constants| f64::from(constants.axis_height().value) / units_per_em)
            .unwrap_or(0.25);
        let math_leading = constants
            .map(|constants| f64::from(constants.math_leading().value) / units_per_em)
            .unwrap_or(0.05);
        Self {
            faces,
            axis_height,
            math_leading,
        }
    }

    /// The face set every measurement and drawing goes through.
    pub fn faces(&self) -> &Faces {
        &self.faces
    }

    /// Distance from the top of the line box down to the baseline, in em units.
    ///
    /// Drawing positions glyphs from the baseline, while the text layer positions them from the
    /// top of the line box, so this is the conversion between the two.
    pub fn ascender(&self) -> f64 {
        let main = self.faces.main();
        f64::from(main.ascender()) / f64::from(main.units_per_em())
    }

    fn glyph(&self, ch: char, font: Font) -> Option<(&Face<'static>, GlyphId)> {
        // Layout still measures a glyph neither face has: it falls back to the main face's `?`,
        // as it did before the letter faces were added. Drawing resolves through
        // `Faces::glyph` directly, so a missing glyph leaves no ink instead of a question mark.
        self.faces.glyph(ch, font).or_else(|| {
            let main = self.faces.main();
            main.glyph_index('?').map(|glyph| (main, glyph))
        })
    }
}

impl FontMetrics for FaceMetrics {
    fn advance(&self, ch: char, font: Font) -> f64 {
        self.glyph(ch, font)
            .and_then(|(face, glyph)| {
                face.glyph_hor_advance(glyph)
                    .map(|advance| f64::from(advance) / f64::from(face.units_per_em()))
            })
            .unwrap_or(0.5)
    }

    fn ink_bounds(&self, ch: char, font: Font) -> (f64, f64) {
        let Some((face, glyph)) = self.glyph(ch, font) else {
            return (0.0, 0.6);
        };
        let Some(bounds) = face.glyph_bounding_box(glyph) else {
            return (0.0, 0.0);
        };
        let units = f64::from(face.units_per_em());
        (
            f64::from(bounds.y_min) / units,
            f64::from(bounds.y_max) / units,
        )
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        self.ink_bounds(ch, font).1.max(0.0)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        (-self.ink_bounds(ch, font).0).max(0.0)
    }

    fn axis_height(&self) -> f64 {
        self.axis_height
    }

    fn math_leading(&self) -> f64 {
        self.math_leading
    }
}

#[cfg(test)]
mod tests {
    use super::{FaceMetrics, Faces};
    use mt_core::Font;
    use mt_layout::{FontMetrics, math_variant};
    use std::path::{Path, PathBuf};

    /// The MathType letter faces checked into this repository, or `None` when it has none.
    ///
    /// The fonts are development storage, not part of the published package, so a checkout of the
    /// package legitimately has no such directory. Tests that need them skip and say why.
    fn committed_letter_faces() -> Option<PathBuf> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/mathtype");
        dir.is_dir().then_some(dir)
    }

    /// The directory the committed letter faces are in, or a skipped test when there is none.
    macro_rules! committed_letter_faces {
        () => {
            match committed_letter_faces() {
                Some(dir) => dir,
                None => {
                    eprintln!("skipping: this checkout has no assets/fonts/mathtype directory");
                    return;
                }
            }
        };
    }

    #[test]
    fn latin_modern_measures_like_a_math_font() {
        let metrics = FaceMetrics::parse(super::MATH_FONT, 0).expect("Latin Modern parses");
        let advance = metrics.advance('x', Font::Italic);
        assert!((0.3..0.8).contains(&advance), "x advance was {advance}");
        assert!((0.1..0.5).contains(&metrics.axis_height()));
        // The ascender sits above the baseline, as the text layer expects.
        assert!(metrics.ascender() > 0.0);
    }

    #[test]
    fn letter_faces_resolve_their_glyphs_by_name() {
        let dir = committed_letter_faces!();
        let faces = Faces::from_dir(&dir).expect("the committed fonts load");
        for (font, letter) in [
            (Font::Script, "A"),
            (Font::BoldScript, "A"),
            (Font::DoubleStruck, "A"),
            (Font::DoubleStruck, "R"),
            (Font::Fraktur, "g"),
            (Font::BoldFraktur, "g"),
        ] {
            let ch = math_variant(letter.chars().next().unwrap(), font);
            let selected = faces.letter_face(font).expect("the face is configured");
            let expected = selected
                .glyph_index_by_name(letter)
                .unwrap_or_else(|| panic!("{letter} is named in the face"));
            let (face, glyph) = faces.glyph(ch, font).expect("the glyph resolves");
            assert!(std::ptr::eq(face, selected), "{letter} took another face");
            assert_eq!(glyph, expected, "{letter} took another glyph");
        }
    }

    #[test]
    fn letter_faces_supply_the_advance_layout_measures() {
        let dir = committed_letter_faces!();
        let metrics = FaceMetrics::from_faces(Faces::from_dir(&dir).expect("the fonts load"));
        let face = metrics
            .faces()
            .letter_face(Font::Script)
            .expect("the script face is configured");
        let glyph = face.glyph_index_by_name("A").expect("A is named");
        let expected = f64::from(face.glyph_hor_advance(glyph).expect("A has an advance"))
            / f64::from(face.units_per_em());
        let measured = metrics.advance(math_variant('A', Font::Script), Font::Script);
        assert_eq!(measured, expected);
    }

    #[test]
    fn without_letter_faces_a_variant_letter_uses_the_main_face() {
        let metrics = FaceMetrics::parse(super::MATH_FONT, 0).expect("Latin Modern parses");
        let ch = math_variant('A', Font::Script);
        let expected = metrics
            .faces()
            .main()
            .glyph_index(ch)
            .expect("Latin Modern carries the variant");
        let (face, glyph) = metrics
            .faces()
            .glyph(ch, Font::Script)
            .expect("the glyph resolves");
        assert!(std::ptr::eq(face, metrics.faces().main()));
        assert_eq!(glyph, expected);
        assert!(metrics.advance(ch, Font::Script) > 0.0);
    }

    #[test]
    fn a_missing_directory_leaves_every_optional_slot_empty() {
        let faces = Faces::from_dir(Path::new("mathtype-fonts-that-do-not-exist"))
            .expect("the main face still loads");
        for font in [
            Font::Script,
            Font::BoldScript,
            Font::DoubleStruck,
            Font::Fraktur,
            Font::BoldFraktur,
        ] {
            assert!(
                faces.letter_face(font).is_none(),
                "{font:?} came from nowhere"
            );
        }
        assert!(faces.text_face(Font::Italic).is_none());
        assert!(faces.main().units_per_em() > 0);
    }

    #[test]
    fn a_directory_fills_only_the_slots_it_holds() {
        let committed = committed_letter_faces!();
        let script: &'static [u8] = Box::leak(
            std::fs::read(committed.join("eumat1.ttf"))
                .expect("the committed script face is readable")
                .into_boxed_slice(),
        );
        let dir = fixture(&[("eumat1.ttf", script)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        assert!(
            faces.letter_face(Font::Script).is_some(),
            "the one file the directory holds was not used"
        );
        assert!(
            faces.letter_face(Font::Fraktur).is_none(),
            "a missing file filled a slot"
        );
        let ch = math_variant('A', Font::Fraktur);
        let expected = faces
            .main()
            .glyph_index(ch)
            .expect("Latin Modern has the variant");
        let (face, glyph) = faces.glyph(ch, Font::Fraktur).expect("the glyph resolves");
        assert!(
            std::ptr::eq(face, faces.main()),
            "the letter took another face"
        );
        assert_eq!(glyph, expected);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_text_face_resolves_the_plain_letter_behind_the_variant() {
        let dir = fixture(&[
            ("times.ttf", super::MATH_FONT),
            ("timesi.ttf", super::MATH_FONT),
        ]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let italic = faces
            .text_face(Font::Italic)
            .expect("the italic face loads");
        let expected = italic.glyph_index('x').expect("the face carries x");
        let (face, glyph) = faces
            .glyph(math_variant('x', Font::Italic), Font::Italic)
            .expect("the glyph resolves");
        assert!(std::ptr::eq(face, italic), "x took another face");
        assert_eq!(glyph, expected, "x took the variant glyph");
        assert!(
            faces.main().glyph_index(math_variant('x', Font::Italic)) != Some(glyph),
            "the fixture face did not take over from the math variant"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_font_file_name_is_matched_without_case() {
        let dir = fixture(&[("TIMESI.TTF", super::MATH_FONT)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        assert!(
            faces.text_face(Font::Italic).is_some(),
            "the upper-case italic name did not fill the slot"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_text_face_leaves_the_variant_to_the_main_face() {
        let dir = fixture(&[("times.ttf", super::MATH_FONT)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let ch = math_variant('x', Font::Italic);
        let expected = faces.main().glyph_index(ch).expect("Latin Modern has x");
        let (face, glyph) = faces.glyph(ch, Font::Italic).expect("the glyph resolves");
        assert!(std::ptr::eq(face, faces.main()), "x took another face");
        assert_eq!(glyph, expected);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn every_text_slot_routes_to_its_own_face() {
        let dir = fixture(&[
            ("times.ttf", super::MATH_FONT),
            ("timesi.ttf", super::MATH_FONT),
            ("timesbd.ttf", super::MATH_FONT),
            ("timesbi.ttf", super::MATH_FONT),
            ("arial.ttf", super::MATH_FONT),
            ("ariali.ttf", super::MATH_FONT),
            ("arialbd.ttf", super::MATH_FONT),
            ("arialbi.ttf", super::MATH_FONT),
            ("cour.ttf", super::MATH_FONT),
        ]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        for font in [
            Font::Upright,
            Font::Italic,
            Font::Bold,
            Font::BoldItalic,
            Font::SansSerif,
            Font::SansSerifItalic,
            Font::SansSerifBold,
            Font::SansSerifBoldItalic,
            Font::Monospace,
        ] {
            let face = faces.text_face(font).expect("the slot is filled");
            let (selected, glyph) = faces.glyph('x', font).expect("x resolves");
            assert!(std::ptr::eq(selected, face), "{font:?} took another face");
            assert_eq!(glyph, face.glyph_index('x').expect("x is carried"));
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_letterlike_symbol_keeps_its_own_codepoint() {
        let dir = fixture(&[("times.ttf", super::MATH_FONT)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let face = faces
            .text_face(Font::Upright)
            .expect("the upright face loads");
        let double_struck = face.glyph_index('\u{211D}').expect("ℝ is carried");
        let plain = face.glyph_index('R').expect("R is carried");
        assert_ne!(double_struck, plain, "the fixture distinguishes the two");
        let (selected, glyph) = faces
            .glyph('\u{211D}', Font::Upright)
            .expect("the double-struck capital resolves");
        assert!(std::ptr::eq(selected, face), "ℝ took another face");
        assert_eq!(glyph, double_struck, "ℝ was spelled as its plain letter");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_symbol_face_resolves_the_symbol_code_position() {
        let committed = committed_letter_faces!();
        // The Windows symbol subtable this test needs is the one Euclid Math Two carries. Latin
        // Modern has none, so the face comes from the repository.
        let symbol_face: &'static [u8] = Box::leak(
            std::fs::read(committed.join("eumat2.ttf"))
                .expect("the committed symbol face is readable")
                .into_boxed_slice(),
        );
        let dir = fixture(&[("symbol.ttf", symbol_face)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let symbol = faces
            .slot(super::Slot::Symbol)
            .expect("the symbol face loads");
        // Read the expected glyph from the Windows symbol subtable itself, so the test fails when
        // the fixture stops carrying one. This font's Macintosh subtable maps the same codes to
        // the same glyphs, so the assertion locks the code position, not which of the two
        // subtables answered the lookup.
        let windows = symbol
            .tables()
            .cmap
            .expect("the fixture has a cmap")
            .subtables
            .into_iter()
            .find(|subtable| {
                subtable.platform_id == ttf_parser::PlatformId::Windows && subtable.encoding_id == 0
            })
            .expect("the fixture carries the Windows symbol subtable");
        let expected = windows
            .glyph_index(0xF000 + 0x41)
            .expect("the code position maps a glyph");
        let (face, glyph) = faces
            .glyph('\u{0391}', Font::Symbol)
            .expect("Alpha resolves");
        assert!(std::ptr::eq(face, symbol), "Alpha took another face");
        assert_eq!(glyph, expected, "Alpha did not take the 0xF041 position");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_macos_table_covers_the_mono_and_extra_slots() {
        assert_eq!(
            super::mac_face_names("Courier New", None),
            Some(&["Courier New.ttf"][..])
        );
        assert_eq!(
            super::mac_face_names("MT Extra", None),
            Some(&["MTEXTRA.TTF"][..])
        );
        assert_eq!(
            super::mac_face_names("Times New Roman", Some((true, true))),
            Some(&["Times New Roman Bold Italic.ttf"][..])
        );
        assert_eq!(super::mac_face_names("Arial", None), None);
    }

    #[test]
    fn the_symbol_table_names_the_legacy_positions() {
        assert_eq!(super::symbol_code('A'), Some(0x41));
        assert_eq!(super::symbol_code('\u{03B1}'), Some(0x61));
        assert_eq!(super::symbol_code('\u{0394}'), Some(0x44));
        assert_eq!(super::symbol_code('\u{03BC}'), Some(0x6D));
        assert_eq!(super::symbol_code('\u{03A9}'), Some(0x57));
        assert_eq!(super::symbol_code('\u{03C2}'), Some(0x56));
        assert_eq!(super::symbol_code('\u{2211}'), Some(0xE5));
        assert_eq!(super::symbol_code('\u{222B}'), Some(0xF2));
        assert_eq!(super::symbol_code('\u{2264}'), Some(0xA3));
        assert_eq!(super::symbol_code('\u{1D465}'), None);
    }

    #[test]
    fn the_extra_table_names_the_math_type_positions() {
        assert_eq!(super::extra_code('\u{019B}'), Some(0x44));
        assert_eq!(super::extra_code('\u{2113}'), Some(0x6C));
        assert_eq!(super::extra_code('\u{210F}'), Some(0x68));
        assert_eq!(super::extra_code('\u{2213}'), Some(0x6D));
        assert_eq!(super::extra_code('\u{20D7}'), Some(0x72));
        assert_eq!(super::extra_code('\u{1D465}'), None);
    }

    #[test]
    fn the_extra_face_takes_its_marks_from_the_extra_slot() {
        let dir = fixture(&[("mtextra.ttf", super::MATH_FONT)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let extra = faces
            .slot(super::Slot::Extra)
            .expect("the extra face loads");
        let (face, glyph) = faces
            .glyph('\u{2113}', Font::Extra)
            .expect("the script small l resolves");
        assert!(std::ptr::eq(face, extra), "the mark took another face");
        assert_eq!(
            glyph,
            extra
                .glyph_index('l')
                .expect("the legacy code position is carried")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_face_of_the_wrong_family_or_style_is_not_used() {
        let face = super::parse_face(super::MATH_FONT).expect("the bundled face parses");
        assert!(super::matches_face(
            &face,
            "Latin Modern Math",
            Some((false, false))
        ));
        assert!(!super::matches_face(&face, "Times New Roman", None));
        assert!(!super::matches_face(
            &face,
            "Latin Modern Math",
            Some((true, false))
        ));
    }

    /// A directory holding the named faces, for a test that needs its own font set.
    fn fixture(files: &[(&str, &'static [u8])]) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "mt-render-faces-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("the fixture directory is created");
        for (name, bytes) in files {
            std::fs::write(dir.join(name), bytes).expect("the fixture face is written");
        }
        dir
    }

    #[test]
    fn load_shares_one_face_set() {
        let first = FaceMetrics::load();
        let second = FaceMetrics::load();
        assert!(std::ptr::eq(first.faces(), second.faces()));
    }
}
