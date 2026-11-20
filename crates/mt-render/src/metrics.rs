//! Glyph measurements and the faces previews draw with.
//!
//! Layout asks for advances and extents in em units, so the font's design units are divided by
//! its units-per-em. The math axis comes from the main font's OpenType MATH table when present,
//! which is what makes fractions and delimiters sit the way the font designer intended.
//!
//! The main face is Latin Modern Math. The optional letter faces are MathType's Euclid fonts:
//! Euclid Math One for [`Font::Script`], Euclid Math Two for [`Font::DoubleStruck`], Euclid
//! Fraktur for [`Font::Fraktur`], plus their bold variants. Those fonts carry no cmap entry for
//! the Mathematical Alphanumeric Symbols block, so a letter is found by its PostScript glyph name
//! after the variant codepoint is mapped back to the plain letter.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use mt_core::Font;
use mt_layout::{FontMetrics, math_base};
use ttf_parser::{Face, GlyphId};

/// Bundled open-licensed math font, the same face the editor draws with.
pub const MATH_FONT: &[u8] = include_bytes!("../assets/fonts/latinmodern-math.otf");

/// Environment variable naming a directory that overrides the bundled MathType faces.
pub const FONT_DIR_ENV: &str = "MATHTYPE_RS_FONT_DIR";

/// Euclid Math One, the script face.
const EUMAT1: &[u8] = include_bytes!("../assets/fonts/mathtype/eumat1.ttf");
/// Euclid Math One Bold.
const EUMAT1B: &[u8] = include_bytes!("../assets/fonts/mathtype/eumat1b.ttf");
/// Euclid Math Two, the double-struck face.
const EUMAT2: &[u8] = include_bytes!("../assets/fonts/mathtype/eumat2.ttf");
/// Euclid Fraktur.
const EUFRAK: &[u8] = include_bytes!("../assets/fonts/mathtype/eufrak.ttf");
/// Euclid Fraktur Bold.
const EUFRAKB: &[u8] = include_bytes!("../assets/fonts/mathtype/eufrakb.ttf");

/// The faces a preview is drawn with: one main face and optional letter faces.
///
/// Every glyph is resolved through [`Faces::glyph`], which looks in the letter face named by the
/// [`Font`] first and falls back to the main face. Metrics go through the same lookup, so a
/// laid-out box and the picture drawn from it always use the same glyph.
pub struct Faces {
    main: Face<'static>,
    script: Option<Face<'static>>,
    bold_script: Option<Face<'static>>,
    double_struck: Option<Face<'static>>,
    fraktur: Option<Face<'static>>,
    bold_fraktur: Option<Face<'static>>,
}

impl Faces {
    /// The bundled faces: Latin Modern Math plus the committed MathType letter faces.
    ///
    /// Returns `None` only when the bundled main face cannot be parsed, which would mean the
    /// build is broken. A missing or unreadable optional face is not an error: letters in that
    /// face then fall back to the main face.
    pub fn bundled() -> Option<Self> {
        Some(Self {
            main: parse_face(MATH_FONT)?,
            script: parse_face(EUMAT1),
            bold_script: parse_face(EUMAT1B),
            double_struck: parse_face(EUMAT2),
            fraktur: parse_face(EUFRAK),
            bold_fraktur: parse_face(EUFRAKB),
        })
    }

    /// A face set with `face` as the only face.
    fn from_main(face: Face<'static>) -> Self {
        Self {
            main: face,
            script: None,
            bold_script: None,
            double_struck: None,
            fraktur: None,
            bold_fraktur: None,
        }
    }

    /// Latin Modern Math alone, i.e. the shape previews had before the MathType faces.
    pub fn latin_modern() -> Option<Self> {
        Some(Self {
            main: parse_face(MATH_FONT)?,
            script: None,
            bold_script: None,
            double_struck: None,
            fraktur: None,
            bold_fraktur: None,
        })
    }

    /// Load the letter faces from `dir`, keeping the bundled Latin Modern Math as main face.
    ///
    /// The directory must contain `eumat1.ttf`, `eumat1b.ttf`, `eumat2.ttf`, `eufrak.ttf` and
    /// `eufrakb.ttf`. Returns `None` when one of them is missing or unreadable, so the caller can
    /// fall back to the bundled faces. The bytes are leaked because a [`Face`] borrows its data
    /// for as long as it lives. [`Faces::load`] caches the result, so the configured directory is
    /// read once per process. Calling `from_dir` directly loads and leaks a set per call.
    pub fn from_dir(dir: &Path) -> Option<Self> {
        Some(Self {
            main: parse_face(MATH_FONT)?,
            script: Some(read_face(dir, "eumat1.ttf")?),
            bold_script: Some(read_face(dir, "eumat1b.ttf")?),
            double_struck: Some(read_face(dir, "eumat2.ttf")?),
            fraktur: Some(read_face(dir, "eufrak.ttf")?),
            bold_fraktur: Some(read_face(dir, "eufrakb.ttf")?),
        })
    }

    /// The faces the process should draw with, loaded once and shared afterwards.
    ///
    /// A configured [`FONT_DIR_ENV`] directory wins when it holds a complete set. The bundled
    /// faces come next, and Latin Modern Math alone is the last resort so rendering never fails
    /// for want of a font.
    pub fn load() -> Arc<Self> {
        static SHARED: OnceLock<Arc<Faces>> = OnceLock::new();
        Arc::clone(SHARED.get_or_init(|| Arc::new(Self::load_owned())))
    }

    /// Read the configured or bundled faces without consulting the process cache.
    fn load_owned() -> Self {
        let configured =
            std::env::var_os(FONT_DIR_ENV).and_then(|dir| Self::from_dir(Path::new(&dir)));
        if let Some(faces) = configured {
            return faces;
        }
        Self::bundled()
            .or_else(Self::latin_modern)
            .expect("the bundled Latin Modern Math font parses")
    }

    /// The main face, which every glyph not covered by a letter face is taken from.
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

    /// The face and glyph `ch` is drawn with, or `None` when neither face has ink for it.
    ///
    /// A letter face is consulted only for an ASCII letter. The box carries the mathematical
    /// alphanumeric variant codepoint, so the variant is mapped back to the plain letter, named
    /// `A`, `a` and so on in the Euclid fonts.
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
        self.main.glyph_index(ch).map(|glyph| (&self.main, glyph))
    }
}

/// Parse `data` as a face, rejecting data that reports no units per em.
fn parse_face(data: &'static [u8]) -> Option<Face<'static>> {
    let face = Face::parse(data, 0).ok()?;
    (face.units_per_em() > 0).then_some(face)
}

/// Read and parse one face from `dir`, leaking its bytes for the face's lifetime.
fn read_face(dir: &Path, name: &str) -> Option<Face<'static>> {
    let bytes: &'static [u8] = Box::leak(std::fs::read(dir.join(name)).ok()?.into_boxed_slice());
    parse_face(bytes)
}

/// Metrics read from the faces a preview is drawn with.
pub struct FaceMetrics {
    faces: Arc<Faces>,
    axis_height: f64,
    math_leading: f64,
}

impl FaceMetrics {
    /// Parse `data` as the only face, with no MathType letter faces.
    ///
    /// This is the Latin Modern fallback path: every glyph is taken from `data`, as previews did
    /// before the MathType faces were added.
    pub fn parse(data: &'static [u8], index: u32) -> Option<Self> {
        let face = Face::parse(data, index).ok()?;
        if face.units_per_em() == 0 {
            return None;
        }
        Some(Self::from_faces(Faces::from_main(face)))
    }

    /// Metrics from the bundled faces, with the MathType letter faces when they parse.
    pub fn bundled() -> Option<Self> {
        Some(Self::from_faces(Faces::bundled()?))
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

    fn extent(&self, ch: char, font: Font, above: bool) -> f64 {
        let Some((face, glyph)) = self.glyph(ch, font) else {
            return if above { 0.6 } else { 0.0 };
        };
        let Some(bounds) = face.glyph_bounding_box(glyph) else {
            return 0.0;
        };
        let value = if above { bounds.y_max } else { -bounds.y_min };
        (f64::from(value) / f64::from(face.units_per_em())).max(0.0)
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

    fn height(&self, ch: char, font: Font) -> f64 {
        self.extent(ch, font, true)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        self.extent(ch, font, false)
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
    use std::path::Path;

    #[test]
    fn the_bundled_face_measures_like_a_math_font() {
        let metrics = FaceMetrics::bundled().expect("the bundled faces parse");
        let advance = metrics.advance('x', Font::Italic);
        assert!((0.3..0.8).contains(&advance), "x advance was {advance}");
        assert!((0.1..0.5).contains(&metrics.axis_height()));
        // The ascender sits above the baseline, as the text layer expects.
        assert!(metrics.ascender() > 0.0);
    }

    #[test]
    fn letter_faces_resolve_their_glyphs_by_name() {
        let faces = Faces::bundled().expect("the bundled faces parse");
        for (font, letter) in [
            (Font::Script, "A"),
            (Font::BoldScript, "A"),
            (Font::DoubleStruck, "A"),
            (Font::DoubleStruck, "R"),
            (Font::Fraktur, "g"),
            (Font::BoldFraktur, "g"),
        ] {
            let ch = math_variant(letter.chars().next().unwrap(), font);
            let selected = faces.letter_face(font).expect("the face is bundled");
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
        let metrics = FaceMetrics::bundled().expect("the bundled faces parse");
        let face = metrics
            .faces()
            .letter_face(Font::Script)
            .expect("the script face is bundled");
        let glyph = face.glyph_index_by_name("A").expect("A is named");
        let expected = f64::from(face.glyph_hor_advance(glyph).expect("A has an advance"))
            / f64::from(face.units_per_em());
        let measured = metrics.advance(math_variant('A', Font::Script), Font::Script);
        assert_eq!(measured, expected);
    }

    #[test]
    fn without_letter_faces_a_variant_letter_uses_the_main_face() {
        let metrics = FaceMetrics::parse(super::MATH_FONT, 0).expect("the bundled font parses");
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
    fn a_font_directory_loads_the_letter_faces() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts/mathtype");
        let faces = Faces::from_dir(&dir).expect("the committed fonts load");
        let script = faces
            .letter_face(Font::Script)
            .expect("the script face loads");
        assert!(script.glyph_index_by_name("A").is_some());
        assert!(Faces::from_dir(Path::new("mathtype-fonts-that-do-not-exist")).is_none());
    }

    #[test]
    fn load_shares_one_face_set() {
        let first = FaceMetrics::load();
        let second = FaceMetrics::load();
        assert!(std::ptr::eq(first.faces(), second.faces()));
    }
}
