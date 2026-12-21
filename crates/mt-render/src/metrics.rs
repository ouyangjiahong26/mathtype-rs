//! Glyph measurements and the faces previews draw with.
//!
//! Layout asks for advances and extents in em units, so the font's design units are divided by
//! its units-per-em. The math axis comes from the main font's OpenType MATH table when present,
//! which is what makes fractions and delimiters sit the way the font designer intended.
//!
//! Latin Modern Math is the fallback for every glyph and the source of the math constants. A
//! preview also uses the faces MathType writes with: Times New Roman for text, Arial for
//! sans-serif, Courier New for monospace, Symbol for the symbol face, MT Extra for the extra
//! face, 宋体 for CJK characters, Fences for the characters decorating a template, MathType's
//! Euclid fonts for script, double-struck and fraktur, and the Euclid, Euclid Symbol and Euclid
//! Extra faces an equation stream names in a font definition of its own. Every face but the
//! compiled-in Latin Modern Math is read from the directory [`FONT_DIR_ENV`] names or from the
//! machine. Latin Modern Math is the only face compiled in, because it is the only one of them the
//! package may ship.
//!
//! The three face families resolve a character differently. Euclid letter faces carry no cmap
//! entry for the Mathematical Alphanumeric Symbols block, so a letter is found by its PostScript
//! glyph name after the variant codepoint is mapped back to the plain letter. Text faces and the
//! Euclid face look the character up in their own cmap. Symbol, Euclid Symbol, MT Extra, Euclid
//! Extra and Fences place their characters at legacy code positions, so the character is
//! translated before lookup.
//!
//! Which face draws a character is MathType's call rather than the equation tree's: a character
//! the MTEF writer puts in the Symbol face is drawn from the Symbol face here too, whatever font
//! the tree carries, so a preview and the embedded object carry the same glyph shapes. A symbol
//! that takes a symbol-encoded face and that the Symbol encoding does not place is saved in the
//! extra face, so it is drawn from the extra face here too. The same holds for the letterlike
//! symbols MathType saves in the extra face and for the characters it writes in typeface 22.

use std::path::Path;
use std::sync::{Arc, LazyLock};

use mt_core::faces::{
    euclid_math_two_position, extra_code, extra_symbol, symbol_code, symbol_position,
    symbol_private_use_code,
};
use mt_core::{Font, is_cjk, is_extra_face, is_symbol_face};
use mt_layout::{FontMetrics, GlyphVariant, PieceFace, math_base, math_variant};
use ttf_parser::{Face, GlyphId, PlatformId};

/// Bundled open-licensed math font, the same face the editor draws with.
pub const MATH_FONT: &[u8] = include_bytes!("../assets/fonts/latinmodern-math.otf");

/// Environment variable naming a directory that supplies the preview faces: every slot the
/// report lists, each by the file name [`SPECS`] gives it.
pub const FONT_DIR_ENV: &str = "MATHTYPE_RS_FONT_DIR";

/// ViewPlus's higher-resolution replacements for the Symbol, MT Extra and template fence glyphs.
///
/// MathType ships them as an option rather than a default, so a preview fills the slot only when
/// the configured directory holds the file. The machine's installed fonts are not asked for them.
const TIGER_SYMBOL_FILE: &str = "Symbol Tiger.ttf";
const TIGER_EXTRA_FILE: &str = "Mt Extra Tiger.ttf";
const TIGER_FENCE_FILE: &str = "Tiger.ttf";

/// One family that can supply the CJK face, with the files and collection indices that carry it.
struct CjkSource {
    family: &'static str,
    files: &'static [(&'static str, u32)],
}

/// The families and files that can supply the CJK face, best first. MathType draws CJK
/// characters with 宋体, so SimSun comes first; the open Noto CJK collections stand in where
/// SimSun is not installed, and their face at index 2 is the Simplified Chinese one. The same
/// table drives the configured directory, fontconfig, the Windows font directory and macOS.
const CJK_SOURCES: [CjkSource; 7] = [
    CjkSource {
        family: "SimSun",
        files: &[("simsun.ttc", 0), ("simsun.ttf", 0)],
    },
    CjkSource {
        family: "宋体",
        files: &[("simsun.ttc", 0), ("simsun.ttf", 0)],
    },
    CjkSource {
        family: "Noto Serif CJK SC",
        files: &[("NotoSerifCJK-Regular.ttc", 2)],
    },
    CjkSource {
        family: "Source Han Serif SC",
        files: &[("SourceHanSerifSC-Regular.otf", 0)],
    },
    CjkSource {
        family: "PingFang SC",
        files: &[
            ("PingFang.ttc", 0),
            ("PingFang.ttc", 1),
            ("PingFang.ttc", 2),
        ],
    },
    CjkSource {
        family: "Songti SC",
        files: &[("Songti.ttc", 0)],
    },
    CjkSource {
        family: "Noto Sans CJK SC",
        files: &[("NotoSansCJK-Regular.ttc", 2)],
    },
];

/// A face slot a preview can fill independently of the others.
#[derive(Clone, Copy)]
enum Slot {
    Text(usize),
    Sans(usize),
    Mono,
    Symbol,
    Extra,
    Cjk,
    Script,
    BoldScript,
    DoubleStruck,
    Fraktur,
    BoldFraktur,
    Fences,
    Euclid(usize),
    EuclidSymbol(usize),
    EuclidExtra(usize),
}

/// How a face names the glyph of a character.
#[derive(Clone, Copy)]
enum Lookup {
    /// By its Unicode codepoint.
    Character,
    /// By its code position in the Adobe Symbol encoding.
    Symbol,
    /// By its code position in the MT Extra encoding.
    Extra,
    /// By its code position in the Euclid Math Two encoding.
    EuclidMathTwo,
    /// By the code position of a fence piece.
    Fence,
}

/// The slot a face MathType names only in an equation stream fills, how that face names its
/// glyphs, and the face a preview drew the character from before the slot existed.
fn slot_of(font: Font) -> Option<(Slot, Lookup, Font)> {
    Some(match font {
        Font::Fences => (Slot::Fences, Lookup::Fence, Font::Upright),
        Font::Euclid => (Slot::Euclid(0), Lookup::Character, Font::Upright),
        Font::EuclidItalic => (Slot::Euclid(1), Lookup::Character, Font::Italic),
        Font::EuclidBold => (Slot::Euclid(2), Lookup::Character, Font::Bold),
        Font::EuclidBoldItalic => (Slot::Euclid(3), Lookup::Character, Font::BoldItalic),
        Font::EuclidSymbol => (Slot::EuclidSymbol(0), Lookup::Symbol, Font::Symbol),
        Font::EuclidSymbolItalic => (Slot::EuclidSymbol(1), Lookup::Symbol, Font::Symbol),
        Font::EuclidSymbolBold => (Slot::EuclidSymbol(2), Lookup::Symbol, Font::Symbol),
        Font::EuclidSymbolBoldItalic => (Slot::EuclidSymbol(3), Lookup::Symbol, Font::Symbol),
        Font::EuclidExtra => (Slot::EuclidExtra(0), Lookup::Extra, Font::Extra),
        Font::EuclidExtraBold => (Slot::EuclidExtra(1), Lookup::Extra, Font::Extra),
        _ => return None,
    })
}

/// One preview slot: the face MathType draws it with, and whether the machine can supply it.
struct Spec {
    slot: Slot,
    /// The file name that supplies the slot, in the configured directory and on the machine.
    file: &'static str,
    /// The slot's name in the font report.
    label: &'static str,
    /// The family the slot needs.
    family: &'static str,
    /// The bold and italic flags the slot needs, or `None` for a family with a single face.
    style: Option<(bool, bool)>,
    /// The PostScript name of the face MathType draws the slot with.
    postscript: &'static str,
    /// The units per em of the face MathType draws the slot with.
    units_per_em: u16,
    /// Whether the machine's installed fonts can fill the slot.
    installed: bool,
}

/// Every slot a preview fills, in the order the report lists them.
static SPECS: [Spec; 28] = [
    Spec {
        slot: Slot::Text(0),
        file: "times.ttf",
        label: "Times New Roman Regular",
        family: "Times New Roman",
        style: Some((false, false)),
        postscript: "TimesNewRomanPSMT",
        units_per_em: 2048,
        installed: true,
    },
    Spec {
        slot: Slot::Text(1),
        file: "timesi.ttf",
        label: "Times New Roman Italic",
        family: "Times New Roman",
        style: Some((false, true)),
        postscript: "TimesNewRomanPS-ItalicMT",
        units_per_em: 2048,
        installed: true,
    },
    Spec {
        slot: Slot::Text(2),
        file: "timesbd.ttf",
        label: "Times New Roman Bold",
        family: "Times New Roman",
        style: Some((true, false)),
        postscript: "TimesNewRomanPS-BoldMT",
        units_per_em: 2048,
        installed: true,
    },
    Spec {
        slot: Slot::Text(3),
        file: "timesbi.ttf",
        label: "Times New Roman Bold Italic",
        family: "Times New Roman",
        style: Some((true, true)),
        postscript: "TimesNewRomanPS-BoldItalicMT",
        units_per_em: 2048,
        installed: true,
    },
    Spec {
        slot: Slot::Sans(0),
        file: "arial.ttf",
        label: "Arial Regular",
        family: "Arial",
        style: Some((false, false)),
        postscript: "ArialMT",
        units_per_em: 2048,
        installed: true,
    },
    Spec {
        slot: Slot::Sans(1),
        file: "ariali.ttf",
        label: "Arial Italic",
        family: "Arial",
        style: Some((false, true)),
        postscript: "Arial-ItalicMT",
        units_per_em: 2048,
        installed: true,
    },
    Spec {
        slot: Slot::Sans(2),
        file: "arialbd.ttf",
        label: "Arial Bold",
        family: "Arial",
        style: Some((true, false)),
        postscript: "Arial-BoldMT",
        units_per_em: 2048,
        installed: true,
    },
    Spec {
        slot: Slot::Sans(3),
        file: "arialbi.ttf",
        label: "Arial Bold Italic",
        family: "Arial",
        style: Some((true, true)),
        postscript: "Arial-BoldItalicMT",
        units_per_em: 2048,
        installed: true,
    },
    Spec {
        slot: Slot::Mono,
        file: "cour.ttf",
        label: "Courier New",
        family: "Courier New",
        style: None,
        postscript: "CourierNewPSMT",
        units_per_em: 2048,
        installed: true,
    },
    Spec {
        slot: Slot::Symbol,
        file: "symbol.ttf",
        label: "Symbol",
        family: "Symbol",
        style: None,
        postscript: "SymbolMT",
        units_per_em: 2048,
        installed: true,
    },
    Spec {
        slot: Slot::Extra,
        file: "mtextra.ttf",
        label: "MT Extra",
        family: "MT Extra",
        style: None,
        postscript: "MT-Extra",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::Cjk,
        file: "simsun.ttc",
        label: "SimSun",
        family: "SimSun",
        style: Some((false, false)),
        postscript: "SimSun",
        // SimSun's head table records 256 units per em in the versions Windows and Office ship;
        // the em is part of what identifies the genuine face in the report.
        units_per_em: 256,
        installed: true,
    },
    Spec {
        slot: Slot::Script,
        file: "eumat1.ttf",
        label: "Euclid Math One",
        family: "Euclid Math One",
        style: Some((false, false)),
        postscript: "EuclidMathOne",
        units_per_em: 1000,
        installed: false,
    },
    Spec {
        slot: Slot::BoldScript,
        file: "eumat1b.ttf",
        label: "Euclid Math One Bold",
        family: "Euclid Math One",
        style: Some((true, false)),
        postscript: "EuclidMathOne-Bold",
        units_per_em: 1000,
        installed: false,
    },
    Spec {
        slot: Slot::DoubleStruck,
        file: "eumat2.ttf",
        label: "Euclid Math Two",
        family: "Euclid Math Two",
        style: Some((false, false)),
        postscript: "EuclidMathTwo",
        units_per_em: 1000,
        installed: false,
    },
    Spec {
        slot: Slot::Fraktur,
        file: "eufrak.ttf",
        label: "Euclid Fraktur",
        family: "Euclid Fraktur",
        style: Some((false, false)),
        postscript: "EuclidFraktur",
        units_per_em: 1000,
        installed: false,
    },
    Spec {
        slot: Slot::BoldFraktur,
        file: "eufrakb.ttf",
        label: "Euclid Fraktur Bold",
        family: "Euclid Fraktur",
        style: Some((true, false)),
        postscript: "EuclidFraktur-Bold",
        units_per_em: 1000,
        installed: false,
    },
    Spec {
        slot: Slot::Fences,
        file: "fences.ttf",
        label: "Fences",
        family: "Fences",
        style: None,
        postscript: "Fences Plain",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::Euclid(0),
        file: "euclid.ttf",
        label: "Euclid",
        family: "Euclid",
        style: Some((false, false)),
        postscript: "Euclid",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::Euclid(1),
        file: "euclidi.ttf",
        label: "Euclid Italic",
        family: "Euclid",
        style: Some((false, true)),
        postscript: "Euclid-Italic",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::Euclid(2),
        file: "euclidb.ttf",
        label: "Euclid Bold",
        family: "Euclid",
        style: Some((true, false)),
        postscript: "Euclid-Bold",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::Euclid(3),
        file: "euclidbi.ttf",
        label: "Euclid Bold Italic",
        family: "Euclid",
        style: Some((true, true)),
        postscript: "Euclid-BoldItalic",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::EuclidSymbol(0),
        file: "eucsym.ttf",
        label: "Euclid Symbol",
        family: "Euclid Symbol",
        style: Some((false, false)),
        postscript: "EuclidSymbol",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::EuclidSymbol(1),
        file: "eucsymi.ttf",
        label: "Euclid Symbol Italic",
        family: "Euclid Symbol",
        style: Some((false, true)),
        postscript: "EuclidSymbol-Italic",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::EuclidSymbol(2),
        file: "eucsymb.ttf",
        label: "Euclid Symbol Bold",
        family: "Euclid Symbol",
        style: Some((true, false)),
        postscript: "EuclidSymbol-Bold",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::EuclidSymbol(3),
        file: "eucsymbi.ttf",
        label: "Euclid Symbol Bold Italic",
        family: "Euclid Symbol",
        style: Some((true, true)),
        postscript: "EuclidSymbol-BoldItalic",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::EuclidExtra(0),
        file: "euextra.ttf",
        label: "Euclid Extra",
        family: "Euclid Extra",
        style: Some((false, false)),
        postscript: "EuclidExtra",
        units_per_em: 1000,
        installed: true,
    },
    Spec {
        slot: Slot::EuclidExtra(1),
        file: "euextrab.ttf",
        label: "Euclid Extra Bold",
        family: "Euclid Extra",
        style: Some((true, false)),
        postscript: "EuclidExtra-Bold",
        units_per_em: 1000,
        installed: true,
    },
];

/// The spec of a slot, found by the slot name the report prints.
fn spec_of(label: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|spec| spec.label == label)
}

/// Where a preview face came from.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FaceSource {
    /// A file under the directory [`FONT_DIR_ENV`] names.
    Directory(std::path::PathBuf),
    /// A file the machine's font lookup returned.
    System(std::path::PathBuf),
    /// Bytes compiled into the executable by the `euclid-fonts` feature.
    Embedded,
}

/// The five Euclid letter faces, compiled into the executable when the `euclid-fonts`
/// feature is on. The files are not in the repository; a release build puts them under
/// `assets/fonts/mathtype/` before enabling the feature.
#[cfg(feature = "euclid-fonts")]
mod embedded {
    pub const EUCLID_MATH_ONE: &[u8] = include_bytes!("../assets/fonts/mathtype/eumat1.ttf");
    pub const EUCLID_MATH_ONE_BOLD: &[u8] = include_bytes!("../assets/fonts/mathtype/eumat1b.ttf");
    pub const EUCLID_MATH_TWO: &[u8] = include_bytes!("../assets/fonts/mathtype/eumat2.ttf");
    pub const EUCLID_FRAKTUR: &[u8] = include_bytes!("../assets/fonts/mathtype/eufrak.ttf");
    pub const EUCLID_FRAKTUR_BOLD: &[u8] = include_bytes!("../assets/fonts/mathtype/eufrakb.ttf");
}

/// The identity a font file records about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FaceIdentity {
    /// Family name, name ID 1.
    pub family: String,
    /// Subfamily name, name ID 2.
    pub subfamily: String,
    /// Version string, name ID 5.
    pub version: String,
    /// PostScript name, name ID 6.
    pub postscript: String,
    /// Design units per em.
    pub units_per_em: u16,
}

impl FaceIdentity {
    /// The identity `family`, `subfamily`, `version` and `postscript` name, at
    /// `units_per_em` design units per em.
    pub fn new(
        family: impl Into<String>,
        subfamily: impl Into<String>,
        version: impl Into<String>,
        postscript: impl Into<String>,
        units_per_em: u16,
    ) -> Self {
        Self {
            family: family.into(),
            subfamily: subfamily.into(),
            version: version.into(),
            postscript: postscript.into(),
            units_per_em,
        }
    }
}

/// What one preview slot resolved to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FaceEntry {
    slot: &'static str,
    source: Option<FaceSource>,
    identity: Option<FaceIdentity>,
    genuine: bool,
}

impl FaceEntry {
    /// The slot's name, e.g. `Times New Roman Italic`.
    pub fn slot(&self) -> &'static str {
        self.slot
    }

    /// The file the face was read from, or `None` when nothing filled the slot.
    pub fn source(&self) -> Option<&FaceSource> {
        self.source.as_ref()
    }

    /// The identity the face records, when a face filled the slot.
    pub fn identity(&self) -> Option<&FaceIdentity> {
        self.identity.as_ref()
    }

    /// Whether the face is the one MathType draws the slot with.
    pub fn genuine(&self) -> bool {
        self.genuine
    }
}

/// What every preview slot resolved to, for checking a machine's fonts.
#[non_exhaustive]
pub struct FaceReport {
    directory: Option<std::path::PathBuf>,
    entries: Vec<FaceEntry>,
}

impl FaceReport {
    /// The directory [`FONT_DIR_ENV`] named, when it named one.
    pub fn directory(&self) -> Option<&std::path::Path> {
        self.directory.as_deref()
    }

    /// One entry per slot, in the order `--font-report` prints them.
    pub fn entries(&self) -> &[FaceEntry] {
        &self.entries
    }

    /// How many slots no face filled.
    pub fn missing(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.source.is_none())
            .count()
    }

    /// How many slots a face filled that is not the one MathType draws with.
    pub fn substitutes(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.identity.is_some() && !entry.genuine)
            .count()
    }
}

impl std::fmt::Display for FaceReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "mathtype-rs preview font report")?;
        match &self.directory {
            Some(directory) => writeln!(f, "  {}: {}", FONT_DIR_ENV, directory.display())?,
            None => writeln!(f, "  {}: not set", FONT_DIR_ENV)?,
        }
        for entry in &self.entries {
            writeln!(f, "{}", entry.slot)?;
            let (Some(source), Some(identity)) = (entry.source.as_ref(), entry.identity.as_ref())
            else {
                writeln!(
                    f,
                    "  no file found, MathType's glyph shapes for this slot are unavailable"
                )?;
                continue;
            };
            match source {
                FaceSource::Directory(path) => {
                    writeln!(f, "  source: directory {}", path.display())?;
                }
                FaceSource::System(path) => {
                    writeln!(f, "  source: system {}", path.display())?;
                }
                FaceSource::Embedded => {
                    writeln!(f, "  source: embedded in the executable")?;
                }
            }
            writeln!(f, "  family: {} / {}", identity.family, identity.subfamily)?;
            writeln!(f, "  version: {}", identity.version)?;
            writeln!(f, "  postscript: {}", identity.postscript)?;
            writeln!(f, "  units per em: {}", identity.units_per_em)?;
            if entry.genuine {
                writeln!(f, "  status: the face MathType draws this slot with")?;
            } else if let Some(spec) = spec_of(entry.slot) {
                writeln!(
                    f,
                    "  status: substitute, MathType draws this slot with {} at {} units per em",
                    spec.postscript, spec.units_per_em
                )?;
            } else {
                writeln!(f, "  status: not the face MathType draws this slot with")?;
            }
        }
        writeln!(
            f,
            "{} of {} slots are missing, {} use a substitute face",
            self.missing(),
            self.entries.len(),
            self.substitutes()
        )
    }
}

/// A face read from a file, with where it came from.
struct Loaded {
    face: Face<'static>,
    source: FaceSource,
}

/// The faces a preview is drawn with: the main math face, the optional text faces, the CJK face
/// and the optional MathType letter faces.
///
/// Every glyph is resolved through [`Faces::glyph`], which looks in the face named by the
/// [`Font`] first and falls back to the main face. A CJK character is drawn from the CJK face.
/// Metrics go through the same lookup, so a laid-out box and the picture drawn from it always use
/// the same glyph.
#[non_exhaustive]
pub struct Faces {
    main: Face<'static>,
    text: [Option<Loaded>; 4],
    sans: [Option<Loaded>; 4],
    mono: Option<Loaded>,
    symbol: Option<Loaded>,
    extra: Option<Loaded>,
    cjk: Option<Loaded>,
    script: Option<Loaded>,
    bold_script: Option<Loaded>,
    double_struck: Option<Loaded>,
    fraktur: Option<Loaded>,
    bold_fraktur: Option<Loaded>,
    fences: Option<Loaded>,
    euclid: [Option<Loaded>; 4],
    euclid_symbol: [Option<Loaded>; 4],
    euclid_extra: [Option<Loaded>; 2],
    directory: Option<std::path::PathBuf>,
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
            cjk: None,
            script: None,
            bold_script: None,
            double_struck: None,
            fraktur: None,
            bold_fraktur: None,
            fences: None,
            euclid: [None, None, None, None],
            euclid_symbol: [None, None, None, None],
            euclid_extra: [None, None],
            directory: None,
        }
    }

    /// Latin Modern Math alone, i.e. the shape previews have without any face from a directory or
    /// from the machine.
    pub fn latin_modern() -> Option<Self> {
        Some(Self::from_main(parse_face(MATH_FONT)?))
    }

    /// Load the optional faces from `dir`, keeping the compiled-in Latin Modern Math as main face.
    ///
    /// The directory may hold any subset of the faces the slots name in [`SPECS`], by the
    /// file name each slot carries, plus the ViewPlus faces `Tiger.ttf`, `Symbol Tiger.ttf`
    /// and `Mt Extra Tiger.ttf`. The CJK face is read from the files [`CJK_SOURCES`] names,
    /// because its face can sit at an index inside a font collection. Names are matched
    /// case-insensitively. A file that is absent or unreadable leaves its slot empty, so the
    /// main face covers it. The bytes are leaked because a [`Face`] borrows its data for as
    /// long as it lives. [`Faces::load`] caches the result, so the configured directory is read
    /// once per process. Calling `from_dir` directly loads and leaks a set per call.
    pub fn from_dir(dir: &Path) -> Option<Self> {
        let mut faces = Self::latin_modern()?;
        faces.directory = Some(dir.to_path_buf());
        faces.load_dir(dir);
        Some(faces)
    }

    /// Fill the letter slots from the bytes compiled into the executable.
    #[cfg(feature = "euclid-fonts")]
    fn load_embedded(&mut self) {
        for (slot, data) in [
            (Slot::Script, embedded::EUCLID_MATH_ONE),
            (Slot::BoldScript, embedded::EUCLID_MATH_ONE_BOLD),
            (Slot::DoubleStruck, embedded::EUCLID_MATH_TWO),
            (Slot::Fraktur, embedded::EUCLID_FRAKTUR),
            (Slot::BoldFraktur, embedded::EUCLID_FRAKTUR_BOLD),
        ] {
            if let Some(face) = parse_face(data) {
                self.set_slot(
                    slot,
                    Loaded {
                        face,
                        source: FaceSource::Embedded,
                    },
                );
            }
        }
    }

    /// No-op when the `euclid-fonts` feature is off.
    #[cfg(not(feature = "euclid-fonts"))]
    fn load_embedded(&mut self) {}

    /// Fill every slot `dir` has a file for.
    fn load_dir(&mut self, dir: &Path) {
        for spec in SPECS.iter() {
            if let Slot::Cjk = spec.slot {
                continue;
            }
            if let Some(face) = read_face(dir, spec.file, 0) {
                self.set_slot(spec.slot, face);
            }
        }
        for source in &CJK_SOURCES {
            let mut loaded = false;
            for (name, index) in source.files {
                if let Some(face) = read_face(dir, name, *index) {
                    self.set_slot(Slot::Cjk, face);
                    loaded = true;
                    break;
                }
            }
            if loaded {
                break;
            }
        }
        // The ViewPlus faces MathType offers for the symbol, extra and fence glyphs are an
        // option rather than a default, so they replace the slot the standard file filled. They
        // are never asked of the machine.
        for (slot, name) in [
            (Slot::Symbol, TIGER_SYMBOL_FILE),
            (Slot::Extra, TIGER_EXTRA_FILE),
            (Slot::Fences, TIGER_FENCE_FILE),
        ] {
            if let Some(face) = read_face(dir, name, 0) {
                self.set_slot(slot, face);
            }
        }
    }

    /// Fill the empty slots from the machine's installed fonts.
    fn load_system(&mut self) {
        for spec in SPECS.iter().filter(|spec| spec.installed) {
            if self.slot(spec.slot).is_some() {
                continue;
            }
            if let Slot::Cjk = spec.slot {
                for source in &CJK_SOURCES {
                    if let Some(loaded) = family_face(source.family, None) {
                        self.set_slot(Slot::Cjk, loaded);
                        break;
                    }
                }
                continue;
            }
            if let Some(loaded) = system_face(spec) {
                self.set_slot(spec.slot, loaded);
            }
        }
    }

    /// The face loaded into `slot`, with where it came from.
    fn loaded(&self, slot: Slot) -> Option<&Loaded> {
        match slot {
            Slot::Text(index) => self.text[index].as_ref(),
            Slot::Sans(index) => self.sans[index].as_ref(),
            Slot::Mono => self.mono.as_ref(),
            Slot::Symbol => self.symbol.as_ref(),
            Slot::Extra => self.extra.as_ref(),
            Slot::Cjk => self.cjk.as_ref(),
            Slot::Script => self.script.as_ref(),
            Slot::BoldScript => self.bold_script.as_ref(),
            Slot::DoubleStruck => self.double_struck.as_ref(),
            Slot::Fraktur => self.fraktur.as_ref(),
            Slot::BoldFraktur => self.bold_fraktur.as_ref(),
            Slot::Fences => self.fences.as_ref(),
            Slot::Euclid(index) => self.euclid[index].as_ref(),
            Slot::EuclidSymbol(index) => self.euclid_symbol[index].as_ref(),
            Slot::EuclidExtra(index) => self.euclid_extra[index].as_ref(),
        }
    }

    fn slot(&self, slot: Slot) -> Option<&Face<'static>> {
        self.loaded(slot).map(|loaded| &loaded.face)
    }

    fn set_slot(&mut self, slot: Slot, loaded: Loaded) {
        let target = match slot {
            Slot::Text(index) => &mut self.text[index],
            Slot::Sans(index) => &mut self.sans[index],
            Slot::Mono => &mut self.mono,
            Slot::Symbol => &mut self.symbol,
            Slot::Extra => &mut self.extra,
            Slot::Cjk => &mut self.cjk,
            Slot::Script => &mut self.script,
            Slot::BoldScript => &mut self.bold_script,
            Slot::DoubleStruck => &mut self.double_struck,
            Slot::Fraktur => &mut self.fraktur,
            Slot::BoldFraktur => &mut self.bold_fraktur,
            Slot::Fences => &mut self.fences,
            Slot::Euclid(index) => &mut self.euclid[index],
            Slot::EuclidSymbol(index) => &mut self.euclid_symbol[index],
            Slot::EuclidExtra(index) => &mut self.euclid_extra[index],
        };
        *target = Some(loaded);
    }

    /// What every slot resolved to, for checking a machine's fonts.
    pub fn report(&self) -> FaceReport {
        FaceReport {
            directory: self.directory.clone(),
            entries: SPECS
                .iter()
                .map(|spec| {
                    let Some(loaded) = self.loaded(spec.slot) else {
                        return FaceEntry {
                            slot: spec.label,
                            source: None,
                            identity: None,
                            genuine: false,
                        };
                    };
                    let identity = identity(&loaded.face);
                    FaceEntry {
                        slot: spec.label,
                        source: Some(loaded.source.clone()),
                        genuine: is_genuine(spec, &loaded.face, &identity),
                        identity: Some(identity),
                    }
                })
                .collect(),
        }
    }

    /// The faces the process should draw with, loaded once and shared afterwards.
    ///
    /// Latin Modern Math comes first, a configured [`FONT_DIR_ENV`] directory fills every slot it
    /// holds a file for, and the machine fills the slots [`SPECS`] marks as installed that are
    /// still empty. A character whose own slot is empty is drawn from the face it came from before
    /// that slot existed. Rendering never fails for want of a font.
    pub fn load() -> Arc<Self> {
        static SHARED: LazyLock<Arc<Faces>> = LazyLock::new(|| Arc::new(Faces::load_owned()));
        Arc::clone(&SHARED)
    }

    /// Read the configured and installed faces without consulting the process cache.
    fn load_owned() -> Self {
        let mut faces = Self::latin_modern().expect("the bundled Latin Modern Math font parses");
        faces.load_embedded();
        if let Some(dir) = std::env::var_os(FONT_DIR_ENV) {
            let dir = std::path::PathBuf::from(dir);
            faces.directory = Some(dir.clone());
            faces.load_dir(&dir);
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
            Font::Script => self.slot(Slot::Script),
            Font::BoldScript => self.slot(Slot::BoldScript),
            Font::DoubleStruck => self.slot(Slot::DoubleStruck),
            Font::Fraktur => self.slot(Slot::Fraktur),
            Font::BoldFraktur => self.slot(Slot::BoldFraktur),
            _ => None,
        }
    }

    /// The text face `font` selects: Times New Roman, Arial or Courier New.
    ///
    /// `None` when the face is missing, or when `font` is not a text face.
    pub fn text_face(&self, font: Font) -> Option<&Face<'static>> {
        match font {
            Font::Upright => self.slot(Slot::Text(0)),
            Font::Italic => self.slot(Slot::Text(1)),
            Font::Bold => self.slot(Slot::Text(2)),
            Font::BoldItalic => self.slot(Slot::Text(3)),
            Font::SansSerif => self.slot(Slot::Sans(0)),
            Font::SansSerifItalic => self.slot(Slot::Sans(1)),
            Font::SansSerifBold => self.slot(Slot::Sans(2)),
            Font::SansSerifBoldItalic => self.slot(Slot::Sans(3)),
            Font::Monospace => self.slot(Slot::Mono),
            _ => None,
        }
    }

    /// The CJK face, or `None` when the machine and the configured directory have none.
    pub fn cjk_face(&self) -> Option<&Face<'static>> {
        self.slot(Slot::Cjk)
    }

    /// The face `font` names, or `None` when neither the configured directory nor the machine has
    /// it, so the main face covers the font.
    fn face_of(&self, font: Font) -> Option<&Face<'static>> {
        if let Some((slot, _, _)) = slot_of(font) {
            return self.slot(slot);
        }
        match font {
            Font::Symbol => self.slot(Slot::Symbol),
            Font::Extra => self.slot(Slot::Extra),
            _ => self.text_face(font).or_else(|| self.letter_face(font)),
        }
    }

    /// The characters `font` can draw, in code point order.
    ///
    /// A text or definition face offers the code points its own character map places. A letter
    /// face names its letters rather than placing them, so it offers the letters it draws. The
    /// symbol-encoded faces place their glyphs at legacy code positions, so they offer the
    /// characters of the MathType encodings the face carries a glyph for. A font whose face this
    /// machine lacks offers what the main face draws, which is where the preview falls back to.
    pub fn characters(&self, font: Font) -> Vec<char> {
        let Some(face) = self.face_of(font) else {
            // 这台机器没有这个名字的字体文件时，画布仍从主字面取字形，列出的也就是主字面能画的字符。
            return code_points(&self.main);
        };
        let mut chars = if matches!(
            font,
            Font::Symbol
                | Font::EuclidSymbol
                | Font::EuclidSymbolItalic
                | Font::EuclidSymbolBold
                | Font::EuclidSymbolBoldItalic
        ) {
            let mut placed: Vec<char> = mt_core::faces::symbol_positions()
                .iter()
                .map(|(ch, _)| *ch)
                .filter(|ch| symbol_glyph(face, *ch).is_some())
                .collect();
            placed.sort_unstable();
            placed
        } else if matches!(
            font,
            Font::Extra | Font::EuclidExtra | Font::EuclidExtraBold
        ) {
            let mut placed: Vec<char> = mt_core::faces::extra_positions()
                .iter()
                .map(|(ch, _)| *ch)
                .filter(|ch| extra_glyph(face, *ch).is_some())
                .collect();
            placed.sort_unstable();
            placed
        } else {
            code_points(face)
        };
        if self.letter_face(font).is_some() {
            chars.extend(letters(face));
        }
        chars.sort_unstable();
        chars.dedup();
        chars
    }

    /// The face and glyph `ch` is drawn with, or `None` when no face has ink for it.
    ///
    /// A CJK character is drawn from the CJK face, which MathType draws it with; that face
    /// carries one weight, so a bold or italic CJK character is drawn upright. A letter face is
    /// consulted only for an ASCII letter. The box carries the mathematical alphanumeric variant
    /// codepoint, so the variant is mapped back to the plain letter, named `A`, `a` and so on in
    /// the Euclid fonts. A text face looks the plain letter up directly. Symbol, MT Extra and
    /// Fences place their characters at legacy code positions, so `ch` is translated before
    /// lookup. A character MathType writes in the Symbol face is drawn from that face whatever
    /// font the tree gives it, so the preview and the embedded object agree. Whatever the
    /// selected face lacks falls back to the main face.
    ///
    /// The faces MathType names only in an equation stream come next: Fences, which draws the
    /// characters decorating a template, and the Euclid, Euclid Symbol and Euclid Extra
    /// definitions. A slot one of them names but the machine cannot fill keeps the routing the
    /// character had before those slots existed, so a preview without them is unchanged.
    pub fn glyph(&self, ch: char, font: Font) -> Option<(&Face<'static>, GlyphId)> {
        if is_cjk(ch) {
            if let Some(face) = self.slot(Slot::Cjk) {
                if let Some(glyph) = face.glyph_index(ch) {
                    return Some((face, glyph));
                }
            }
        }
        if let Some((slot, lookup, fallback)) = slot_of(font) {
            if let Some(selected) = self.in_slot(slot, lookup, ch) {
                return Some(selected);
            }
            return self.glyph(ch, fallback);
        }
        // A letterlike symbol MathType saved in the extra face is drawn from it, whether the
        // tree spells the saved character or the plain letter of the face it stands for. The
        // face holds only a few of them, and the ones it lacks keep the letter face the tree
        // names.
        let saved = if is_extra_face(ch) {
            Some(ch)
        } else {
            let base = math_base(ch).unwrap_or(ch);
            if base.is_ascii_alphabetic() {
                extra_symbol(base, font)
            } else {
                None
            }
        };
        if let Some(saved) = saved {
            if let Some(selected) = self.in_slot(Slot::Extra, Lookup::Extra, saved) {
                return Some(selected);
            }
        }
        if let Some(face) = self.letter_face(font) {
            let base = math_base(ch).unwrap_or(ch);
            if base.is_ascii_alphabetic() {
                let mut buffer = [0_u8; 4];
                if let Some(glyph) = face.glyph_index_by_name(base.encode_utf8(&mut buffer)) {
                    return Some((face, glyph));
                }
            }
        }
        // Euclid Math Two carries the relations the symbol encodings do not place, at positions
        // of its own encoding. MathType writes them in that face, so the preview draws them
        // there too, whatever font the tree gives them. The position decides whether the face
        // is asked at all, so an ordinary character keeps its own face.
        if euclid_math_two_position(ch).is_some() {
            if let Some(selected) = self.in_slot(Slot::DoubleStruck, Lookup::EuclidMathTwo, ch) {
                return Some(selected);
            }
        }
        // A symbol the Symbol encoding does not place is written in the extra face when MT
        // Extra holds it at a position, so the preview draws it there too, whatever font the
        // tree gives it. Both sides ask symbol_position for the face, so a character outside
        // the symbol faces stays in the face its font names.
        if is_symbol_face(ch) && matches!(symbol_position(ch), Some((Font::Extra, _))) {
            if let Some(face) = self.slot(Slot::Extra) {
                if let Some(glyph) = extra_glyph(face, ch) {
                    return Some((face, glyph));
                }
            }
        }
        // MathType writes operators, relations and the symbols the text face lacks in a
        // symbol-encoded face, so the preview draws them there too. This covers the Symbol face
        // for the characters its encoding places; the block above covers the ones it does not.
        if font == Font::Symbol || is_symbol_face(ch) {
            if let Some(selected) = self.symbol_face_glyph(ch) {
                return Some(selected);
            }
            if font == Font::Symbol {
                return self.main.glyph_index(ch).map(|glyph| (&self.main, glyph));
            }
        }
        if font == Font::Extra {
            if let Some(face) = self.slot(Slot::Extra) {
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

    /// The face and glyph of `ch` in `slot`, looked up the way that face names its glyphs.
    fn in_slot(&self, slot: Slot, lookup: Lookup, ch: char) -> Option<(&Face<'static>, GlyphId)> {
        let face = self.slot(slot)?;
        let glyph = match lookup {
            Lookup::Character => face.glyph_index(ch),
            Lookup::Symbol => symbol_glyph(face, ch),
            Lookup::Extra => extra_glyph(face, ch),
            Lookup::EuclidMathTwo => euclid_math_two_glyph(face, ch),
            Lookup::Fence => fence_glyph(face, ch),
        }?;
        Some((face, glyph))
    }

    /// The face and glyph `ch` is drawn with at size variant `level`.
    ///
    /// `level` 0 is the base shape. Other levels index the prepared shapes of the face's OpenType
    /// MATH table along the axis the glyph grows: the vertical constructions of a delimiter or
    /// radical that grows taller, or the horizontal constructions of a horizontal brace that
    /// grows wider. A face without those tables, or an unknown level, draws the base shape.
    pub fn glyph_variant(
        &self,
        ch: char,
        font: Font,
        level: u16,
    ) -> Option<(&Face<'static>, GlyphId)> {
        let (face, base) = self.glyph(ch, font)?;
        if level == 0 {
            return Some((face, base));
        }
        let construction =
            vertical_construction(face, base).or_else(|| horizontal_construction(face, base));
        let Some(construction) = construction else {
            return Some((face, base));
        };
        match construction.variants.get(level - 1) {
            Some(variant) => Some((face, variant.variant_glyph)),
            None => Some((face, base)),
        }
    }

    /// The glyph `ch` takes in the Symbol face, when that face is filled and carries the character.
    fn symbol_face_glyph(&self, ch: char) -> Option<(&Face<'static>, GlyphId)> {
        let face = self.slot(Slot::Symbol)?;
        symbol_glyph(face, ch).map(|glyph| (face, glyph))
    }

    /// The face and glyph of the tall piece `ch` in `face`.
    ///
    /// The Symbol face names its extended delimiter glyphs by the private-use codepoints
    /// MathType writes, which its cmap carries directly. The Fences face names its pieces by
    /// letter, at the private codes of a symbol-encoded cmap or the letter itself.
    pub fn piece_glyph(&self, face: PieceFace, ch: char) -> Option<(&Face<'static>, GlyphId)> {
        match face {
            PieceFace::Symbol => {
                let face = self.slot(Slot::Symbol)?;
                symbol_glyph(face, ch).map(|glyph| (face, glyph))
            }
            PieceFace::Fences => {
                let face = self.slot(Slot::Fences)?;
                fence_glyph(face, ch).map(|glyph| (face, glyph))
            }
            // A piece face this version does not know has no glyphs.
            _ => None,
        }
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

/// The identity records a face carries.
fn identity(face: &Face<'_>) -> FaceIdentity {
    FaceIdentity {
        family: name_record(face, 1),
        subfamily: name_record(face, 2),
        version: name_record(face, 5),
        postscript: name_record(face, 6),
        units_per_em: face.units_per_em(),
    }
}

/// The name record `id` of `face`, preferring Windows English, then Unicode, then anything.
fn name_record(face: &Face<'_>, id: u16) -> String {
    let mut best: Option<(u8, String)> = None;
    for name in face.names() {
        if name.name_id != id {
            continue;
        }
        let Some(text) = name.to_string() else {
            continue;
        };
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let score = match name.platform_id {
            PlatformId::Windows if name.language_id == 0x0409 => 3,
            PlatformId::Windows => 2,
            PlatformId::Unicode => 1,
            _ => 0,
        };
        if best.as_ref().is_none_or(|(seen, _)| score > *seen) {
            best = Some((score, text.to_owned()));
        }
    }
    best.map_or_else(String::new, |(_, text)| text)
}

/// Whether `face` is the face MathType draws `spec` with.
fn is_genuine(spec: &Spec, face: &Face<'_>, identity: &FaceIdentity) -> bool {
    let (bold, italic) = spec.style.unwrap_or((false, false));
    face.is_bold() == bold
        && face.is_italic() == italic
        && identity.family.eq_ignore_ascii_case(spec.family)
        && identity.postscript == spec.postscript
        && identity.units_per_em == spec.units_per_em
}

/// The glyph `ch` takes in the Symbol face, whose characters sit at legacy code positions.
///
/// The face draws each character at the position [`symbol_code`] supplies. An ASCII character sits
/// at its own code.
fn symbol_glyph(face: &Face<'_>, ch: char) -> Option<GlyphId> {
    symbol_code(ch)
        .or_else(|| symbol_private_use_code(ch))
        .and_then(|code| legacy_glyph(face, code))
        .or_else(|| face.glyph_index(ch))
}

/// The glyph `ch` takes in MT Extra, which places its marks at legacy code positions.
fn extra_glyph(face: &Face<'_>, ch: char) -> Option<GlyphId> {
    extra_code(ch)
        .and_then(|code| legacy_glyph(face, code))
        .or_else(|| face.glyph_index(ch))
}

/// The glyph `ch` takes in Euclid Math Two, which places its relations at legacy positions.
///
/// The position is the same one the writer names, so a character the face does not place keeps
/// the routing it had before this lookup.
fn euclid_math_two_glyph(face: &Face<'_>, ch: char) -> Option<GlyphId> {
    euclid_math_two_position(ch).and_then(|code| legacy_glyph(face, code))
}

/// The glyph `ch` takes in the Fences face, whose glyphs sit at code positions of their own.
///
/// The face maps ASCII code positions directly, so a character an equation stream recorded there
/// is looked up by its own code before the Unicode cmap is asked. Its glyphs are the pieces of the
/// bar and the floor and ceiling corners, so a whole delimiter drawn here is a piece rather than
/// the shape MathType shows.
fn fence_glyph(face: &Face<'_>, ch: char) -> Option<GlyphId> {
    u8::try_from(u32::from(ch))
        .ok()
        .and_then(|code| legacy_glyph(face, code))
        .or_else(|| face.glyph_index(ch))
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

/// The code points a face places in its own character map.
///
/// Only codes with a glyph behind them count, so a code the map names without an outline is not
/// offered.
fn code_points(face: &Face<'_>) -> Vec<char> {
    let mut chars = Vec::new();
    let Some(cmap) = face.tables().cmap.as_ref() else {
        return chars;
    };
    for subtable in cmap.subtables {
        subtable.codepoints(|code| {
            if let Some(ch) = char::from_u32(code) {
                if face.glyph_index(ch).is_some() {
                    chars.push(ch);
                }
            }
        });
    }
    chars
}

/// The letters a MathType letter face draws, which it names by glyph name rather than by code.
fn letters(face: &Face<'_>) -> Vec<char> {
    ('a'..='z')
        .chain('A'..='Z')
        .filter(|ch| face.glyph_index_by_name(&ch.to_string()).is_some())
        .collect()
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

/// Read and parse one face from `dir`, matching `name` case-insensitively. `index` selects the
/// face inside a font collection.
fn read_face(dir: &Path, name: &str, index: u32) -> Option<Loaded> {
    let path = face_path(dir, name)?;
    let face = parse_leaked(std::fs::read(&path).ok()?, index)?;
    Some(Loaded {
        face,
        source: FaceSource::Directory(path),
    })
}

/// Read `path` when it carries `family` and the requested style, leaking only an accepted face.
///
/// `index` selects the face inside a font collection, which is where the Simplified Chinese
/// faces of the Noto CJK collections live. A rejected candidate is parsed against borrowed
/// bytes, so a metric-compatible face that `fc-match` offers for a missing family does not stay
/// in memory for the process lifetime.
#[cfg(any(unix, windows))]
fn read_matching_face(
    path: &Path,
    index: u32,
    family: &str,
    style: Option<(bool, bool)>,
) -> Option<Loaded> {
    let bytes = std::fs::read(path).ok()?;
    let face = Face::parse(&bytes, index).ok()?;
    if face.units_per_em() == 0 || !matches_face(&face, family, style) {
        return None;
    }
    let face = parse_leaked(bytes, index)?;
    Some(Loaded {
        face,
        source: FaceSource::System(path.to_path_buf()),
    })
}

/// Parse `bytes` as a face, leaking them for the face's lifetime.
fn parse_leaked(bytes: Vec<u8>, index: u32) -> Option<Face<'static>> {
    let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    let face = Face::parse(bytes, index).ok()?;
    (face.units_per_em() > 0).then_some(face)
}

/// A face installed on this machine, or `None` when it is absent or has the wrong style.
#[cfg(unix)]
fn system_face(spec: &Spec) -> Option<Loaded> {
    fc_match_face(spec.family, spec.style).or_else(|| platform_face(spec))
}

/// A face the machine's font lookup returns for a family, whatever file and collection face it
/// lives in. The CJK face is asked for this way, because its family can come from a collection.
#[cfg(all(unix, not(target_os = "macos")))]
fn family_face(family: &str, style: Option<(bool, bool)>) -> Option<Loaded> {
    fc_match_face(family, style)
}

/// A face the machine's font lookup returns for a family, whatever file and collection face it
/// lives in. macOS has no fontconfig, so a family that no tool names is looked for in the font
/// directories by the files the table lists, collection face by collection face.
#[cfg(target_os = "macos")]
fn family_face(family: &str, style: Option<(bool, bool)>) -> Option<Loaded> {
    if let Some(loaded) = fc_match_face(family, style) {
        return Some(loaded);
    }
    let source = CJK_SOURCES.iter().find(|source| source.family == family)?;
    for directory in MAC_FONT_DIRECTORIES {
        for (name, index) in source.files {
            if let Some(path) = face_path(Path::new(directory), name) {
                if let Some(face) = read_matching_face(&path, *index, family, style) {
                    return Some(face);
                }
            }
        }
    }
    None
}

/// A face the machine's font lookup returns for a family, whatever file and collection face it
/// lives in. The CJK face is asked for this way, because its family can come from a collection.
#[cfg(windows)]
fn family_face(family: &str, style: Option<(bool, bool)>) -> Option<Loaded> {
    let directory = font_directory();
    for source in CJK_SOURCES.iter().filter(|source| source.family == family) {
        for (name, index) in source.files {
            if let Some(path) = face_path(&directory, name) {
                if let Some(face) = read_matching_face(&path, *index, family, style) {
                    return Some(face);
                }
            }
        }
    }
    None
}

/// Other platforms have no font lookup this crate can rely on.
#[cfg(not(any(unix, windows)))]
fn family_face(_family: &str, _style: Option<(bool, bool)>) -> Option<Loaded> {
    None
}

/// The face fontconfig names for `family` and `style`.
#[cfg(unix)]
fn fc_match_face(family: &str, style: Option<(bool, bool)>) -> Option<Loaded> {
    let pattern = match style {
        Some((false, false)) => format!("{family}:style=Regular"),
        Some((false, true)) => format!("{family}:style=Italic"),
        Some((true, false)) => format!("{family}:style=Bold"),
        Some((true, true)) => format!("{family}:style=Bold Italic"),
        None => family.to_owned(),
    };
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{file}\t%{index}", &pattern])
        .output()
        .ok()?;
    let resolved = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let (path, index) = resolved
        .rsplit_once('\t')
        .map_or((resolved.as_str(), 0), |(path, index)| {
            (path, index.parse().unwrap_or(0))
        });
    read_matching_face(Path::new(path), index, family, style)
}

/// The directory the machine keeps its installed fonts in.
#[cfg(windows)]
fn font_directory() -> std::path::PathBuf {
    std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        .join("Fonts")
}

/// The directories macOS keeps installed fonts in, best first.
#[cfg(target_os = "macos")]
const MAC_FONT_DIRECTORIES: [&str; 4] = [
    "/System/Library/Fonts/Supplemental",
    "/Library/Fonts/Microsoft",
    "/Library/Fonts",
    "/System/Library/Fonts",
];

/// The face the platform's font directories hold for `spec`.
#[cfg(target_os = "macos")]
fn platform_face(spec: &Spec) -> Option<Loaded> {
    let (name, index) = mac_file(spec);
    for directory in MAC_FONT_DIRECTORIES {
        if let Some(path) = face_path(Path::new(directory), name) {
            if let Some(face) = read_matching_face(&path, index, spec.family, spec.style) {
                return Some(face);
            }
        }
    }
    None
}

/// The file name and collection index macOS gives a face.
///
/// macOS keeps the Microsoft faces under their full names, while the faces MathType distributes
/// keep the names of [`Spec::file`] wherever they are installed. The table stays compiled on every
/// platform so the Linux test run type-checks and covers it.
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
fn mac_file(spec: &Spec) -> (&'static str, u32) {
    match (spec.family, spec.style) {
        ("Times New Roman", Some((false, false))) => ("Times New Roman.ttf", 0),
        ("Times New Roman", Some((false, true))) => ("Times New Roman Italic.ttf", 0),
        ("Times New Roman", Some((true, false))) => ("Times New Roman Bold.ttf", 0),
        ("Times New Roman", Some((true, true))) => ("Times New Roman Bold Italic.ttf", 0),
        ("Arial", Some((false, false))) => ("Arial.ttf", 0),
        ("Arial", Some((false, true))) => ("Arial Italic.ttf", 0),
        ("Arial", Some((true, false))) => ("Arial Bold.ttf", 0),
        ("Arial", Some((true, true))) => ("Arial Bold Italic.ttf", 0),
        ("Courier New", None) => ("Courier New.ttf", 0),
        ("Symbol", None) => ("Symbol.ttf", 0),
        ("MT Extra", None) => ("MTEXTRA.TTF", 0),
        _ => (spec.file, 0),
    }
}

/// Font directories are only consulted on macOS.
#[cfg(all(unix, not(target_os = "macos")))]
fn platform_face(_spec: &Spec) -> Option<Loaded> {
    None
}

/// A face installed in the Windows font directory.
#[cfg(windows)]
fn system_face(spec: &Spec) -> Option<Loaded> {
    let directory = font_directory();
    let path = face_path(&directory, spec.file)?;
    read_matching_face(&path, 0, spec.family, spec.style)
}

/// Other platforms have no font lookup this crate can rely on.
#[cfg(not(any(unix, windows)))]
fn system_face(_spec: &Spec) -> Option<Loaded> {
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
#[non_exhaustive]
pub struct FaceMetrics {
    faces: Arc<Faces>,
    axis_height: f64,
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
        Self { faces, axis_height }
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

    fn ink_left(&self, ch: char, font: Font) -> Option<f64> {
        let (face, glyph) = self.glyph(ch, font)?;
        let units = f64::from(face.units_per_em());
        if units <= 0.0 {
            return None;
        }
        face.glyph_bounding_box(glyph)
            .map(|bounds| f64::from(bounds.x_min) / units)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        self.ink_bounds(ch, font).1.max(0.0)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        (-self.ink_bounds(ch, font).0).max(0.0)
    }

    fn italic_correction(&self, ch: char, font: Font) -> f64 {
        let Some((face, glyph)) = self.glyph(ch, font) else {
            return 0.0;
        };
        let units = f64::from(face.units_per_em());
        if units <= 0.0 {
            return 0.0;
        }
        // A math face states the correction in its MATH table, and a glyph the table does not
        // cover has none. A face without that table, such as Times New Roman, overhangs its
        // advance by however far the ink reaches past it.
        if let Some(corrections) = face
            .tables()
            .math
            .and_then(|math| math.glyph_info)
            .and_then(|info| info.italic_corrections)
        {
            return corrections
                .get(glyph)
                .map_or(0.0, |value| f64::from(value.value) / units);
        }
        let (Some(advance), Some(bounds)) = (
            face.glyph_hor_advance(glyph),
            face.glyph_bounding_box(glyph),
        ) else {
            return 0.0;
        };
        (f64::from(bounds.x_max) - f64::from(advance)).max(0.0) / units
    }

    fn axis_height(&self) -> f64 {
        self.axis_height
    }

    fn variant_count(&self, ch: char, font: Font) -> u16 {
        let Some((face, glyph)) = self.faces.glyph(ch, font) else {
            return 0;
        };
        vertical_construction(face, glyph).map_or(0, |construction| construction.variants.len())
    }

    fn variant(&self, ch: char, font: Font, level: u16) -> Option<GlyphVariant> {
        if level == 0 {
            return None;
        }
        let (face, glyph) = self.faces.glyph_variant(ch, font, level)?;
        variant_metrics(face, glyph)
    }

    fn horizontal_variant_count(&self, ch: char, font: Font) -> u16 {
        let Some((face, glyph)) = self.faces.glyph(ch, font) else {
            return 0;
        };
        horizontal_construction(face, glyph).map_or(0, |construction| construction.variants.len())
    }

    fn horizontal_variant(&self, ch: char, font: Font, level: u16) -> Option<GlyphVariant> {
        let index = level.checked_sub(1)?;
        let (face, glyph) = self.faces.glyph(ch, font)?;
        let construction = horizontal_construction(face, glyph)?;
        let variant = construction.variants.get(index)?;
        variant_metrics(face, variant.variant_glyph)
    }

    fn horizontal_variant_ink_bounds(
        &self,
        ch: char,
        font: Font,
        level: u16,
    ) -> Option<(f64, f64)> {
        let index = level.checked_sub(1)?;
        let (face, glyph) = self.faces.glyph(ch, font)?;
        let construction = horizontal_construction(face, glyph)?;
        let variant = construction.variants.get(index)?;
        let bounds = face.glyph_bounding_box(variant.variant_glyph)?;
        let units = f64::from(face.units_per_em());
        Some((
            f64::from(bounds.y_min) / units,
            f64::from(bounds.y_max) / units,
        ))
    }

    fn fence_piece(&self, kind: PieceFace, ch: char) -> Option<GlyphVariant> {
        let (face, glyph) = self.faces.piece_glyph(kind, ch)?;
        let mut piece = variant_metrics(face, glyph)?;
        // The standard Symbol face stores the right-hand pieces with their outline at the left of
        // their cell, and relies on the side bearing to put the ink on the hook's stem. Moving the
        // outline by the difference between the two places every piece where the face means it,
        // and the side bearing is where the ink then starts.
        match (
            face.glyph_hor_side_bearing(glyph),
            face.glyph_bounding_box(glyph),
        ) {
            (Some(bearing), Some(bounds)) => {
                let units = f64::from(face.units_per_em());
                piece.inset = (f64::from(bearing) - f64::from(bounds.x_min)) / units;
                piece.ink_left = f64::from(bearing) / units;
            }
            _ => piece.inset = 0.0,
        }
        if matches!(kind, PieceFace::Symbol) && ch == mt_core::faces::SYMBOL_RADICAL {
            piece.top_left = top_left_ink(face, glyph, RADICAL_TOP_BAND);
        }
        Some(piece)
    }
}

/// The vertical variant construction of `glyph` in the face's OpenType MATH table, when the face
/// offers prepared taller shapes for it.
fn vertical_construction(
    face: &Face<'static>,
    glyph: GlyphId,
) -> Option<ttf_parser::math::GlyphConstruction<'static>> {
    face.tables()
        .math?
        .variants?
        .vertical_constructions
        .get(glyph)
}

/// The horizontal variant construction of `glyph` in the face's OpenType MATH table, when the
/// face offers prepared wider shapes for it.
fn horizontal_construction(
    face: &Face<'static>,
    glyph: GlyphId,
) -> Option<ttf_parser::math::GlyphConstruction<'static>> {
    face.tables()
        .math?
        .variants?
        .horizontal_constructions
        .get(glyph)
}

/// Advance and ink extents of one glyph, in em units, for a size variant or a tall piece.
///
/// The inset stays zero here; [`FaceMetrics::fence_piece`] fills it in for a piece.
fn variant_metrics(face: &Face<'static>, glyph: GlyphId) -> Option<GlyphVariant> {
    let units = f64::from(face.units_per_em());
    if units <= 0.0 {
        return None;
    }
    let advance = f64::from(face.glyph_hor_advance(glyph)?) / units;
    let bounds = face.glyph_bounding_box(glyph)?;
    Some(GlyphVariant::new(
        advance,
        (f64::from(bounds.y_max) / units).max(0.0),
        (-f64::from(bounds.y_min) / units).max(0.0),
        f64::from(bounds.x_min) / units,
    ))
}

/// How far below a radical glyph's top edge its flat top is measured, in em. The standard
/// Symbol face draws the flat top about a rule thick.
const RADICAL_TOP_BAND: f64 = 0.04;

/// The leftmost ink of `glyph` within `band` em below its top edge, in em units.
///
/// The radical's diagonal ends in a flat top, and the overbar is to start at that flat top's
/// left end. The outline's own on-curve points say where it is: the smallest x among them
/// within the band. Control points are not ink, so they are not collected.
fn top_left_ink(face: &Face<'static>, glyph: GlyphId, band: f64) -> Option<f64> {
    #[derive(Default)]
    struct Points(Vec<(i16, i16)>);
    impl ttf_parser::OutlineBuilder for Points {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.push((x as i16, y as i16));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.push((x as i16, y as i16));
        }
        fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
            self.0.push((x as i16, y as i16));
        }
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
            self.0.push((x as i16, y as i16));
        }
        fn close(&mut self) {}
    }
    let units = f64::from(face.units_per_em());
    let top = face.glyph_bounding_box(glyph)?.y_max;
    let mut points = Points::default();
    face.outline_glyph(glyph, &mut points)?;
    let band = (band * units).round() as i16;
    let left = points
        .0
        .iter()
        .filter(|(_, y)| *y >= top - band)
        .map(|(x, _)| *x)
        .min()?;
    (units > 0.0).then(|| f64::from(left) / units)
}

#[cfg(test)]
mod tests {
    use super::{FaceEntry, FaceIdentity, FaceMetrics, FaceReport, FaceSource, Faces};
    use mt_core::Font;
    use mt_layout::{FontMetrics, math_variant};
    use std::path::{Path, PathBuf};

    /// The MathType letter faces checked into this repository, or `None` when it has none.
    ///
    /// The fonts are development storage, not part of the repository or the published package, so
    /// a checkout legitimately has no such file. Tests that need them skip and say why.
    fn committed_letter_faces() -> Option<PathBuf> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/mathtype");
        dir.join("eumat1.ttf").is_file().then_some(dir)
    }

    /// The directory the committed letter faces are in, or a skipped test when there is none.
    macro_rules! committed_letter_faces {
        () => {
            match committed_letter_faces() {
                Some(dir) => dir,
                None => {
                    eprintln!("skipping: this checkout has no assets/fonts/mathtype/eumat1.ttf");
                    return;
                }
            }
        };
    }

    #[test]
    fn a_letter_face_offers_the_letters_it_draws() {
        let dir = committed_letter_faces!();
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let script = faces.letter_face(Font::Script).expect("the script face");
        let chars = faces.characters(Font::Script);
        // Euclid Math One names its capitals, so those are the letters it can be asked to draw.
        assert!(chars.contains(&'A'), "the face draws A");
        assert!(chars.contains(&'Z'));
        for ch in &chars {
            let (face, _) = faces.glyph(*ch, Font::Script).expect("a glyph");
            assert!(
                std::ptr::eq(face, script),
                "{ch} draws from the script face"
            );
        }
    }

    #[test]
    fn a_face_this_machine_lacks_offers_what_the_main_face_draws() {
        let faces = Faces::latin_modern().expect("the bundled face parses");
        // No text, symbol or letter face is configured here, and the preview still draws every
        // one of these fonts from the main face.
        for font in [Font::Upright, Font::Symbol, Font::Extra, Font::Script] {
            let chars = faces.characters(font);
            assert!(chars.contains(&'a'), "{font:?} 列出主字面画得出的字母");
        }
    }

    #[test]
    fn the_symbol_radical_names_its_flat_top() {
        // The Symbol face is not checked in (its licence does not allow it), so this runs where
        // the system has one and skips elsewhere. The diagonal rises from the bottom left to
        // the top right, so the flat top it ends in starts in the glyph's right part, a little
        // short of the advance (the standard face: 0.472 of 0.549 em).
        use super::PieceFace;
        let metrics = FaceMetrics::load();
        let Some(piece) = metrics.fence_piece(PieceFace::Symbol, '\u{F0D6}') else {
            eprintln!("skipping: no Symbol face on this machine");
            return;
        };
        let Some(top_left) = piece.top_left else {
            panic!("the Symbol radical is a whole glyph and must name its flat top");
        };
        assert!(
            (piece.advance * 0.8..=piece.advance * 0.95).contains(&top_left),
            "flat top starts at {top_left} of advance {}: {piece:?}",
            piece.advance
        );
        // A delimiter piece names no flat top.
        if let Some(hook) = metrics.fence_piece(PieceFace::Symbol, '\u{F0E6}') {
            assert!(
                hook.top_left.is_none(),
                "a parenthesis piece names a flat top"
            );
        }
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
    fn a_glyph_reports_the_italic_correction_of_its_face() {
        let metrics = FaceMetrics::parse(super::MATH_FONT, 0).expect("Latin Modern parses");
        // The MATH table corrects the italic capital by 134 design units of 1000.
        let f = math_variant('F', Font::Italic);
        let correction = metrics.italic_correction(f, Font::Italic);
        assert!(
            (correction - 0.134).abs() < 1e-9,
            "F correction was {correction}"
        );
        // A glyph the face gives no correction keeps its superscript where it was.
        let x = math_variant('x', Font::Italic);
        assert_eq!(metrics.italic_correction(x, Font::Italic), 0.0);
    }

    #[test]
    fn a_face_without_a_math_table_corrects_by_the_ink_overhang() {
        let dir = committed_letter_faces!();
        let metrics =
            FaceMetrics::from_faces(Faces::from_dir(&dir).expect("the committed fonts load"));
        // Euclid Math One carries no MATH table. Its F reaches 114 design units of 1000 past
        // its advance, while H stays inside its own advance.
        let f = math_variant('F', Font::Script);
        let correction = metrics.italic_correction(f, Font::Script);
        assert!(
            (correction - 0.114).abs() < 1e-9,
            "F correction was {correction}"
        );
        let h = math_variant('H', Font::Script);
        assert_eq!(metrics.italic_correction(h, Font::Script), 0.0);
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
        // A private-use codepoint whose low byte names a Symbol position takes that position. The
        // fixture's Windows subtable maps 0xF0F0, so the piece lookup is checked where a machine
        // without a Symbol face cannot run the fence tests.
        let extended = windows
            .glyph_index(0xF000 + 0xF0)
            .expect("the extended position maps a glyph");
        let (piece_face, piece) = faces
            .piece_glyph(super::PieceFace::Symbol, '\u{F0F0}')
            .expect("a private-use piece resolves");
        assert!(
            std::ptr::eq(piece_face, symbol),
            "the piece took another face"
        );
        assert_eq!(
            piece, extended,
            "the private-use codepoint did not take the legacy position"
        );
        assert!(
            faces
                .piece_glyph(super::PieceFace::Symbol, '\u{F041}')
                .is_none(),
            "a code outside the extended glyph range is not a Symbol piece"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_mac_file_name_covers_the_faces_macos_renames() {
        let spec = |label: &str| super::spec_of(label).expect("the slot is listed");
        assert_eq!(super::mac_file(spec("Courier New")), ("Courier New.ttf", 0));
        assert_eq!(super::mac_file(spec("MT Extra")), ("MTEXTRA.TTF", 0));
        assert_eq!(
            super::mac_file(spec("Times New Roman Bold Italic")),
            ("Times New Roman Bold Italic.ttf", 0)
        );
        // The faces MathType distributes keep their own file names on every platform.
        assert_eq!(
            super::mac_file(spec("Euclid Symbol Bold")),
            ("eucsymb.ttf", 0)
        );
        assert_eq!(super::mac_file(spec("Fences")), ("fences.ttf", 0));
    }

    #[test]
    fn a_noto_collection_resolves_its_simplified_chinese_face() {
        let Some(loaded) = super::family_face("Noto Serif CJK SC", None) else {
            eprintln!("skipping: this machine has no Noto Serif CJK SC");
            return;
        };
        assert_eq!(
            super::identity(&loaded.face).family,
            "Noto Serif CJK SC",
            "the face is the collection's Simplified Chinese one, not its first face"
        );
    }

    #[test]
    fn a_genuine_simsun_fills_the_cjk_slot() {
        let Some(loaded) = super::family_face("SimSun", None) else {
            eprintln!("skipping: this machine has no SimSun");
            return;
        };
        let spec = super::spec_of("SimSun").expect("the report has a SimSun slot");
        let identity = super::identity(&loaded.face);
        assert!(
            super::is_genuine(spec, &loaded.face, &identity),
            "SimSun is the face MathType draws the CJK slot with: {identity:#?}"
        );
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
    fn a_character_math_type_draws_from_the_symbol_face_takes_that_face() {
        let dir = fixture(&[
            ("times.ttf", super::MATH_FONT),
            ("symbol.ttf", super::MATH_FONT),
        ]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let symbol = faces
            .slot(super::Slot::Symbol)
            .expect("the symbol slot is filled");
        let text = faces
            .slot(super::Slot::Text(0))
            .expect("the text slot is filled");
        for ch in ['\u{2212}', '\u{2211}', '\u{2208}', '\u{2205}'] {
            let (face, _) = faces.glyph(ch, Font::Upright).expect("the glyph resolves");
            assert!(
                std::ptr::eq(face, symbol),
                "{ch:?} did not take the Symbol face"
            );
        }
        let (face, _) = faces.glyph('x', Font::Upright).expect("the glyph resolves");
        assert!(std::ptr::eq(face, text), "x did not take the text face");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_symbol_face_character_is_measured_in_the_face_it_is_drawn_with() {
        let dir = fixture(&[
            ("times.ttf", super::MATH_FONT),
            ("symbol.ttf", super::MATH_FONT),
        ]);
        let metrics = FaceMetrics::from_faces(Faces::from_dir(&dir).expect("the faces load"));
        let symbol = metrics
            .faces()
            .slot(super::Slot::Symbol)
            .expect("the symbol slot is filled");
        // The drawing path is the oracle: measurement must take the advance of the face and glyph
        // drawing puts on the page, not of the text face the tree named.
        let (face, glyph) = metrics
            .faces()
            .glyph('\u{2212}', Font::Upright)
            .expect("the glyph resolves");
        assert!(
            std::ptr::eq(face, symbol),
            "the minus is not drawn from the Symbol face"
        );
        let expected = f64::from(face.glyph_hor_advance(glyph).expect("it has an advance"))
            / f64::from(face.units_per_em());
        assert_eq!(metrics.advance('\u{2212}', Font::Upright), expected);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_report_lists_every_slot_and_names_a_substitute_face() {
        let dir = fixture(&[("timesi.ttf", super::MATH_FONT)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let report = faces.report();
        assert_eq!(report.entries().len(), 28, "every slot is listed once");
        let italic = report
            .entries()
            .iter()
            .find(|entry| entry.slot == "Times New Roman Italic")
            .expect("the italic slot is listed");
        assert!(
            !italic.genuine(),
            "a Latin Modern face is not Times New Roman Italic"
        );
        assert_eq!(
            italic.identity().expect("the slot has a face"),
            &FaceIdentity {
                family: "Latin Modern Math".to_owned(),
                subfamily: "Regular".to_owned(),
                version: "Version 1.959".to_owned(),
                postscript: "LatinModernMath-Regular".to_owned(),
                units_per_em: 1000,
            }
        );
        assert!(matches!(
            italic.source(),
            Some(FaceSource::Directory(path)) if path.ends_with("timesi.ttf")
        ));
        assert!(report.substitutes() >= 1, "the substitute face is counted");
        let text = report.to_string();
        assert!(text.contains("substitute"), "{text}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_report_names_a_missing_slot() {
        let dir = fixture(&[]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let report = faces.report();
        let symbol = report
            .entries()
            .iter()
            .find(|entry| entry.slot == "Symbol")
            .expect("the symbol slot is listed");
        assert!(symbol.source().is_none(), "nothing filled the slot");
        assert!(symbol.identity().is_none());
        assert!(!symbol.genuine());
        assert_eq!(report.missing(), 28);
        let text = report.to_string();
        assert!(
            text.contains("MathType's glyph shapes for this slot are unavailable"),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_report_accepts_the_genuine_letter_face() {
        let committed = committed_letter_faces!();
        let script: &'static [u8] = Box::leak(
            std::fs::read(committed.join("eumat1.ttf"))
                .expect("the committed script face is readable")
                .into_boxed_slice(),
        );
        let dir = fixture(&[("eumat1.ttf", script)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let report = faces.report();
        let entry = report
            .entries()
            .iter()
            .find(|entry| entry.slot == "Euclid Math One")
            .expect("the script slot is listed");
        assert!(
            entry.genuine(),
            "the committed script face is the one MathType draws with"
        );
        let text = report.to_string();
        assert!(
            text.contains("the face MathType draws this slot with"),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_symbol_the_symbol_encoding_does_not_place_takes_the_extra_face() {
        let dir = fixture(&[
            ("symbol.ttf", super::MATH_FONT),
            ("mtextra.ttf", super::MATH_FONT),
        ]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let extra = faces
            .slot(super::Slot::Extra)
            .expect("the extra slot is filled");
        let symbol = faces
            .slot(super::Slot::Symbol)
            .expect("the symbol slot is filled");
        // The Symbol encoding has no position for these, so MathType saves them in MT Extra.
        // The preview draws them from that face whatever the tree calls the font.
        for ch in [
            '\u{2113}', '\u{210F}', '\u{2213}', '\u{2218}', '\u{21A6}', '\u{22C3}', '\u{22C2}',
            '\u{225C}', '\u{22EF}',
        ] {
            for font in [Font::Extra, Font::Upright] {
                let (face, _) = faces.glyph(ch, font).expect("the glyph resolves");
                assert!(
                    std::ptr::eq(face, extra),
                    "{ch:?} in {font:?} is saved in the extra face"
                );
            }
        }
        // A mark outside the symbol faces keeps the face its own font names, even when MT Extra
        // places it, because that is how the writer records it.
        for ch in ['\u{22EE}', '\u{2195}'] {
            let (face, _) = faces.glyph(ch, Font::Upright).expect("the glyph resolves");
            assert!(
                !std::ptr::eq(face, extra),
                "{ch:?} is not written in the extra face"
            );
        }
        // A symbol the Symbol encoding places keeps the Symbol face.
        let (face, _) = faces
            .glyph('\u{2211}', Font::Upright)
            .expect("the glyph resolves");
        assert!(
            std::ptr::eq(face, symbol),
            "a large operator keeps the Symbol face"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_report_prints_entries_it_did_not_build_itself() {
        let identity = FaceIdentity {
            family: "Times New Roman".to_owned(),
            subfamily: "Italic".to_owned(),
            version: "Version 1.0".to_owned(),
            postscript: "TimesNewRomanPS-ItalicMT".to_owned(),
            units_per_em: 2048,
        };
        let report = FaceReport {
            directory: None,
            entries: vec![
                FaceEntry {
                    slot: "Times New Roman Italic",
                    source: None,
                    identity: Some(identity.clone()),
                    genuine: false,
                },
                FaceEntry {
                    slot: "A slot this build does not know",
                    source: Some(FaceSource::System("timesi.ttf".into())),
                    identity: Some(identity),
                    genuine: false,
                },
            ],
        };
        let text = report.to_string();
        assert!(
            text.contains("Times New Roman Italic"),
            "the entry without a source is printed: {text}"
        );
        assert!(
            text.contains("A slot this build does not know"),
            "the unknown slot is printed: {text}"
        );
        assert!(
            text.contains("not the face MathType draws this slot with"),
            "the unknown slot gets a status: {text}"
        );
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

    #[test]
    fn a_fence_character_takes_the_fences_slot() {
        let dir = fixture(&[("fences.ttf", super::MATH_FONT)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let fences = faces
            .slot(super::Slot::Fences)
            .expect("the fences slot is filled");
        let (face, glyph) = faces
            .glyph('[', Font::Fences)
            .expect("the bracket resolves");
        assert!(std::ptr::eq(face, fences), "the bracket took another face");
        assert_eq!(
            glyph,
            fences.glyph_index('[').expect("the face maps the bracket")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn without_a_fences_face_a_delimiter_keeps_the_face_it_had() {
        let faces = Faces::latin_modern().expect("the main face loads");
        let selected = faces
            .glyph('[', Font::Fences)
            .expect("the bracket resolves");
        let expected = faces
            .glyph('[', Font::Upright)
            .expect("the upright bracket resolves");
        assert!(std::ptr::eq(selected.0, expected.0));
        assert_eq!(selected.1, expected.1);
    }

    #[test]
    fn a_letterlike_symbol_saved_in_the_extra_face_takes_the_extra_slot() {
        let dir = fixture(&[("mtextra.ttf", super::MATH_FONT)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let extra = faces
            .slot(super::Slot::Extra)
            .expect("the extra slot is filled");
        let (face, _) = faces
            .glyph('\u{211D}', Font::DoubleStruck)
            .expect("the double-struck R resolves");
        assert!(std::ptr::eq(face, extra), "the R took another face");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_plain_letter_takes_the_extra_slot_when_math_type_saves_it_there() {
        // MathType saves \mathbb{R} as U+211D in the extra face and the reader spells the tree
        // as `R` in the double-struck face, so the preview has to look the symbol up even when
        // the tree no longer holds it.
        let committed = committed_letter_faces!();
        let dir = fixture(&[]);
        std::fs::write(dir.join("mtextra.ttf"), super::MATH_FONT)
            .expect("the substitute extra face is written");
        std::fs::write(
            dir.join("eumat2.ttf"),
            std::fs::read(committed.join("eumat2.ttf")).expect("the committed face is readable"),
        )
        .expect("the letter face is written");
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let extra = faces
            .slot(super::Slot::Extra)
            .expect("the extra slot is filled");
        let (face, _) = faces
            .glyph('R', Font::DoubleStruck)
            .expect("the double-struck R resolves");
        assert!(
            std::ptr::eq(face, extra),
            "the plain letter did not take the extra face"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn succeeds_or_equal_takes_the_euclid_math_two_position() {
        let committed = committed_letter_faces!();
        let face =
            std::fs::read(committed.join("eumat2.ttf")).expect("the committed face is readable");
        let dir = fixture(&[("eumat2.ttf", &face)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let letter = faces
            .slot(super::Slot::DoubleStruck)
            .expect("the letter face is loaded");
        let (selected, glyph) = faces
            .glyph('\u{227D}', Font::Upright)
            .expect("the relation resolves");
        assert!(
            std::ptr::eq(selected, letter),
            "the relation took another face"
        );
        assert_eq!(
            Some("succeedsequal"),
            letter.glyph_name(glyph),
            "the relation took another glyph"
        );
        for ch in ['A', ':', '='] {
            let (face, _) = faces
                .glyph(ch, Font::Upright)
                .unwrap_or_else(|| panic!("{ch:?} resolves"));
            assert!(
                !std::ptr::eq(face, letter),
                "{ch:?} took the Euclid Math Two face"
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn proper_inclusion_relations_take_their_euclid_math_two_positions() {
        let committed = committed_letter_faces!();
        let face =
            std::fs::read(committed.join("eumat2.ttf")).expect("the committed face is readable");
        let dir = fixture(&[("eumat2.ttf", &face)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let letter = faces
            .slot(super::Slot::DoubleStruck)
            .expect("the letter face is loaded");
        for (ch, name) in [
            ('\u{228A}', "subsetnotequal"),
            ('\u{228B}', "supersetnotequal"),
            ('\u{2ACB}', "subsetornotdbleql"),
            ('\u{2ACC}', "supersetornotdbleql"),
        ] {
            let (selected, glyph) = faces
                .glyph(ch, Font::Upright)
                .unwrap_or_else(|| panic!("{ch:?} resolves"));
            assert!(std::ptr::eq(selected, letter), "{ch:?} took another face");
            assert_eq!(
                Some(name),
                letter.glyph_name(glyph),
                "{ch:?} took another glyph"
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_letterlike_symbol_the_extra_face_lacks_keeps_its_letter_face() {
        let committed = committed_letter_faces!();
        let read = |name: &str| -> &'static [u8] {
            Box::leak(
                std::fs::read(committed.join(name))
                    .expect("the committed face is readable")
                    .into_boxed_slice(),
            )
        };
        // The extra slot holds a face that maps no letterlike symbol, which is what the reduced
        // MT Extra does for the script and fraktur letters.
        let dir = fixture(&[
            ("mtextra.ttf", read("eufrak.ttf")),
            ("eumat1.ttf", read("eumat1.ttf")),
        ]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let letter = faces
            .letter_face(Font::Script)
            .expect("the script face is loaded");
        let (face, _) = faces
            .glyph('\u{212C}', Font::Script)
            .expect("the script B resolves");
        assert!(
            std::ptr::eq(face, letter),
            "a letter the extra face lacks left its letter face"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A face installed on this machine, read the way a preview reads one.
    #[cfg(any(unix, windows))]
    fn installed_face(label: &str) -> Option<super::Face<'static>> {
        let spec = super::spec_of(label).expect("the slot is listed");
        super::system_face(spec).map(|loaded| loaded.face)
    }

    /// The machine's installed MT Extra face.
    #[cfg(any(unix, windows))]
    fn installed_extra_face() -> Option<super::Face<'static>> {
        installed_face("MT Extra")
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn an_installed_symbol_encoded_face_reads_the_legacy_code_position() {
        for (label, ch, name) in [
            ("Euclid Symbol", '\u{03B1}', "alpha"),
            ("Euclid Extra", '\u{2213}', "minusplus"),
            ("Fences", '[', "bracketleft"),
        ] {
            let Some(face) = installed_face(label) else {
                eprintln!("skipping: this machine has no {label} face");
                continue;
            };
            let glyph = match label {
                "Euclid Symbol" => super::symbol_glyph(&face, ch),
                "Euclid Extra" => super::extra_glyph(&face, ch),
                _ => super::fence_glyph(&face, ch),
            };
            let glyph = glyph.unwrap_or_else(|| panic!("{ch:?} resolves in {label}"));
            assert_eq!(
                Some(name),
                face.glyph_name(glyph),
                "{ch:?} took another position in {label}"
            );
            if label != "Fences" {
                assert!(
                    face.glyph_index(ch).is_none(),
                    "{label} carries no Unicode cmap entry for {ch:?}"
                );
            }
        }
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn the_installed_extra_face_holds_the_letterlike_glyphs() {
        let Some(face) = installed_extra_face() else {
            eprintln!("skipping: this machine has no MT Extra face");
            return;
        };
        for (ch, name) in [
            ('\u{211D}', "Rbb"),
            ('\u{2124}', "Zbb"),
            ('\u{2102}', "Cbb"),
            ('\u{211A}', "Qbb"),
            ('\u{2115}', "Nbb"),
        ] {
            let code = super::extra_code(ch).expect("the table names the character");
            let Some(glyph) = super::legacy_glyph(&face, code) else {
                // The reduced set Windows installs without MathType stops before these marks.
                eprintln!("skipping: this MT Extra face has no {name} glyph");
                return;
            };
            assert_eq!(
                face.glyph_name(glyph),
                Some(name),
                "{ch:?} took another glyph"
            );
        }
        for &(ch, _) in mt_core::faces::extra_positions() {
            let code = super::extra_code(ch).expect("the table names the character");
            assert!(
                super::legacy_glyph(&face, code).is_some(),
                "{ch:?} at {code:#04X} is missing from the installed face"
            );
        }
    }

    #[test]
    fn a_euclid_character_takes_the_euclid_slot() {
        let dir = fixture(&[("euclid.ttf", super::MATH_FONT)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let euclid = faces
            .slot(super::Slot::Euclid(0))
            .expect("the euclid slot is filled");
        let (face, _) = faces.glyph('R', Font::Euclid).expect("the letter resolves");
        assert!(std::ptr::eq(face, euclid), "the letter took another face");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_euclid_symbol_character_takes_its_own_slot() {
        let dir = fixture(&[("eucsymb.ttf", super::MATH_FONT)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let symbol = faces
            .slot(super::Slot::EuclidSymbol(2))
            .expect("the bold slot is filled");
        let (face, _) = faces
            .glyph('\u{03B1}', Font::EuclidSymbolBold)
            .expect("the small alpha resolves");
        assert!(std::ptr::eq(face, symbol), "the alpha took another face");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_euclid_extra_character_takes_its_own_slot() {
        let dir = fixture(&[("euextra.ttf", super::MATH_FONT)]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let extra = faces
            .slot(super::Slot::EuclidExtra(0))
            .expect("the euclid extra slot is filled");
        let (face, _) = faces
            .glyph('\u{2213}', Font::EuclidExtra)
            .expect("the minus-plus resolves");
        assert!(
            std::ptr::eq(face, extra),
            "the minus-plus took another face"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn without_the_euclid_faces_a_character_keeps_the_face_it_had() {
        let faces = Faces::latin_modern().expect("the main face loads");
        for (font, before) in [
            (Font::EuclidBold, Font::Bold),
            (Font::EuclidSymbolItalic, Font::Symbol),
            (Font::EuclidExtraBold, Font::Extra),
        ] {
            for ch in ['R', 'x', '\u{03B1}'] {
                let selected = faces.glyph(ch, font);
                let expected = faces.glyph(ch, before);
                match (selected, expected) {
                    (Some((selected, glyph)), Some((expected, look))) => {
                        assert!(
                            std::ptr::eq(selected, expected),
                            "{ch:?} in {font:?} took another face"
                        );
                        assert_eq!(glyph, look, "{ch:?} in {font:?} took another glyph");
                    }
                    (None, None) => {}
                    _ => panic!("{ch:?} in {font:?} resolves in one routing but not the other"),
                }
            }
        }
    }

    #[test]
    fn a_tiger_face_replaces_the_standard_one_in_the_directory() {
        let dir = fixture(&[
            ("symbol.ttf", super::MATH_FONT),
            ("Symbol Tiger.ttf", super::MATH_FONT),
        ]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let report = faces.report();
        let symbol = report
            .entries()
            .iter()
            .find(|entry| entry.slot() == "Symbol")
            .expect("the symbol slot is listed");
        assert!(
            matches!(symbol.source(), Some(FaceSource::Directory(path)) if path.ends_with("Symbol Tiger.ttf")),
            "the directory's ViewPlus face did not fill the slot: {:?}",
            symbol.source()
        );
        assert!(
            !symbol.genuine(),
            "the ViewPlus face is not the face MathType draws the slot with"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_directory_without_a_tiger_face_keeps_the_standard_one() {
        let dir = fixture(&[
            ("symbol.ttf", super::MATH_FONT),
            ("mtextra.ttf", super::MATH_FONT),
            ("fences.ttf", super::MATH_FONT),
        ]);
        let faces = Faces::from_dir(&dir).expect("the faces load");
        let report = faces.report();
        for (label, file) in [
            ("Symbol", "symbol.ttf"),
            ("MT Extra", "mtextra.ttf"),
            ("Fences", "fences.ttf"),
        ] {
            let entry = report
                .entries()
                .iter()
                .find(|entry| entry.slot() == label)
                .expect("the slot is listed");
            assert!(
                matches!(entry.source(), Some(FaceSource::Directory(path)) if path.ends_with(file)),
                "{label} took another file: {:?}",
                entry.source()
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A directory holding the named faces, for a test that needs its own font set.
    fn fixture(files: &[(&str, &[u8])]) -> std::path::PathBuf {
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
