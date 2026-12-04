use mt_core::{Class, Font, MathStyle, StyleRef};

use crate::spacing::Spacing;

/// The functional style slots a preset fills, each naming the face that slot is set in.
///
/// A character of the equation tree is drawn in the face of the slot its role names: variables in
/// `variable`, upright digits in `number`, lowercase Greek in `greek`, bold letters and digits in
/// `vector`, upright operator-like letters in `function`, and every other operator, relation and
/// punctuation in `symbol`. Uppercase Greek is not a slot of its own: TeX and MathType set it
/// upright, so it resolves to the upright face unless the tree asks for bold or italic. Faces
/// outside this system — script, fraktur, double-struck, sans-serif, monospace, symbol, extra —
/// are explicit formatting and pass through untouched, as does anything under a
/// [`mt_core::Node::Styled`] override. Bold italic passes through the same way: an equation
/// stream names it with an explicit font definition, not a style slot, so its slant is kept.
///
/// [`Default`] is the identity mapping: every slot keeps the face the tree already carries, which
/// is the classic look (italic variables, upright everything else).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct StyleFonts {
    /// Literal text runs.
    pub text: Font,
    /// Function names, e.g. the `sin` of `\sin x`.
    pub function: Font,
    /// Ordinary letters.
    pub variable: Font,
    /// Lowercase Greek letters set in a standard face.
    pub greek: Font,
    /// Operators, relations and punctuation.
    pub symbol: Font,
    /// Bold letters and digits, the vector-matrix convention.
    pub vector: Font,
    /// Upright digits.
    pub number: Font,
    /// The first user-defined style, whatever face the preset puts there.
    pub user1: Font,
    /// The second user-defined style.
    pub user2: Font,
}

impl Default for StyleFonts {
    fn default() -> Self {
        Self {
            text: Font::Upright,
            function: Font::Upright,
            variable: Font::Italic,
            greek: Font::Italic,
            symbol: Font::Upright,
            vector: Font::Bold,
            number: Font::Upright,
            // MathType's default style table sets both user styles in the text face.
            user1: Font::Upright,
            user2: Font::Upright,
        }
    }
}

impl StyleFonts {
    /// The identity mapping, one face per functional style slot.
    pub fn new() -> Self {
        Self::default()
    }

    /// The face literal text runs are set in.
    pub fn with_text(mut self, font: Font) -> Self {
        self.text = font;
        self
    }

    /// The face function names are set in.
    pub fn with_function(mut self, font: Font) -> Self {
        self.function = font;
        self
    }

    /// The face ordinary letters are set in.
    pub fn with_variable(mut self, font: Font) -> Self {
        self.variable = font;
        self
    }

    /// The face lowercase Greek letters are set in.
    pub fn with_greek(mut self, font: Font) -> Self {
        self.greek = font;
        self
    }

    /// The face operators, relations and punctuation are set in.
    pub fn with_symbol(mut self, font: Font) -> Self {
        self.symbol = font;
        self
    }

    /// The face bold letters and digits are set in.
    pub fn with_vector(mut self, font: Font) -> Self {
        self.vector = font;
        self
    }

    /// The face upright digits are set in.
    pub fn with_number(mut self, font: Font) -> Self {
        self.number = font;
        self
    }

    /// The face of the first user style.
    pub fn with_user1(mut self, font: Font) -> Self {
        self.user1 = font;
        self
    }

    /// The face of the second user style.
    pub fn with_user2(mut self, font: Font) -> Self {
        self.user2 = font;
        self
    }

    /// The face a character with `class` and tree font `font` is drawn in.
    ///
    /// Bold italic is explicit formatting: an equation stream names it with an explicit font
    /// definition rather than one of the functional style slots, so its slant survives whatever
    /// the slots hold. Digits follow the weight and slant the tree records: upright digits take
    /// the `number` slot, italic digits take the `variable` slot like italic letters, and bold
    /// digits take the `vector` slot.
    pub fn resolve(&self, ch: char, class: Class, font: Font) -> Font {
        if !matches!(
            font,
            Font::Italic | Font::Upright | Font::Bold | Font::BoldItalic
        ) {
            return font;
        }
        if font == Font::BoldItalic {
            return Font::BoldItalic;
        }
        if ch.is_ascii_digit() {
            return match font {
                Font::Bold => self.vector,
                Font::Italic => self.variable,
                _ => self.number,
            };
        }
        if is_greek(ch) {
            // TeX and MathType set Greek capitals upright. The lowercase letters are what the
            // `greek` slot covers. An explicit slant or weight on the tree survives.
            if !ch.is_lowercase() {
                return match font {
                    Font::Bold => self.vector,
                    Font::Italic => Font::Italic,
                    _ => Font::Upright,
                };
            }
            return if font == Font::Bold {
                self.vector
            } else {
                self.greek
            };
        }
        if ch.is_ascii_alphabetic() {
            if font == Font::Bold {
                return self.vector;
            }
            if class == Class::Op {
                return self.function;
            }
            return self.variable;
        }
        self.symbol
    }

    /// The face a slot holds, by its position in the preset's slot order.
    ///
    /// The positions are the order a preset lists them: text, function, variable, greek,
    /// symbol, vector, number, user 1 and user 2.
    pub fn slot(&self, index: usize) -> Option<&Font> {
        [
            &self.text,
            &self.function,
            &self.variable,
            &self.greek,
            &self.symbol,
            &self.vector,
            &self.number,
            &self.user1,
            &self.user2,
        ]
        .get(index)
        .copied()
    }

    /// The face a slot holds, for editing it by its position.
    pub fn slot_mut(&mut self, index: usize) -> Option<&mut Font> {
        [
            &mut self.text,
            &mut self.function,
            &mut self.variable,
            &mut self.greek,
            &mut self.symbol,
            &mut self.vector,
            &mut self.number,
            &mut self.user1,
            &mut self.user2,
        ]
        .into_iter()
        .nth(index)
    }

    /// The face a character set in a user style is drawn in.
    pub fn resolve_ref(&self, style: StyleRef) -> Font {
        match style {
            StyleRef::User1 => self.user1,
            StyleRef::User2 => self.user2,
            // A user style this version does not know has no slot and keeps the plain face.
            _ => Font::Upright,
        }
    }

    /// The face a literal text run set in tree font `font` is drawn in.
    ///
    /// Text runs are roles of their own: never re-read as variables. Only the standard faces take
    /// the `text` slot; an explicit face the author chose is kept.
    pub fn text_font(&self, font: Font) -> Font {
        match font {
            Font::Italic | Font::Upright | Font::Bold | Font::BoldItalic => self.text,
            other => other,
        }
    }
}

/// Whether `ch` is a cased Greek letter the style slots cover.
///
/// The Greek and Greek Extended blocks also hold punctuation, symbols, the caseless numeral
/// sign and the Coptic letters at `U+03E2..=U+03EF`, which stay with the `symbol` slot.
/// Capitals include the accented, polytonic and titlecase forms, not just the plain
/// `U+0391..=U+03A9` run.
fn is_greek(ch: char) -> bool {
    let code = ch as u32;
    let in_blocks = (0x0370..=0x03E1).contains(&code)
        || (0x03F0..=0x03FF).contains(&code)
        || (0x1F00..=0x1FFF).contains(&code);
    in_blocks
        && ch.is_alphabetic()
        && (ch.to_uppercase().next() != Some(ch) || ch.to_lowercase().next() != Some(ch))
}

/// Size preset for one layout run.
///
/// A style carries the full size and the size factors the material below it is set at: the two
/// nesting factors and the factor of a large operator's own glyph. The nesting level of a piece of
/// the equation is tracked separately, so the same style can be reused for every slot. The spacing
/// table and the font slots ride along, so one value describes the whole preset layout is run
/// with; the defaults are MathType's, whose typesize table sets 7, 5 and 18 points at a 12 point
/// full size.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct LayoutStyle {
    /// Font size in points at full size.
    pub size: f64,
    /// Size factor for material one level deep, e.g. scripts and fraction arguments.
    pub script_scale: f64,
    /// Size factor for material two or more levels deep.
    pub script_script_scale: f64,
    /// Size factor of a large operator's own glyph, the equation's symbol size.
    pub symbol_scale: f64,
    /// Size factor of a large operator's glyph when the operator sits inside a script.
    pub sub_symbol_scale: f64,
    /// Size factor of the first user-defined size.
    pub user1_scale: f64,
    /// Size factor of the second user-defined size.
    pub user2_scale: f64,
    /// Spacing table. The 30 stream dimensions are percentages of the full typesize, the six
    /// preset-only parameters percentages of the material's own size.
    pub spacing: Spacing,
    /// Font slots the functional styles of the tree resolve through.
    pub fonts: StyleFonts,
    /// Nesting level the equation itself starts at; 0 is full size.
    pub level: u8,
}

impl LayoutStyle {
    /// A full-size style of `size` points, starting at nesting level zero.
    pub fn display(size: f64) -> Self {
        Self {
            size,
            ..Self::default()
        }
    }

    /// The style set at `size` points, keeping the other values.
    pub fn with_size(mut self, size: f64) -> Self {
        self.size = size;
        self
    }

    /// The size factor of material one level deep.
    pub fn with_script_scale(mut self, scale: f64) -> Self {
        self.script_scale = scale;
        self
    }

    /// The size factor of material two or more levels deep.
    pub fn with_script_script_scale(mut self, scale: f64) -> Self {
        self.script_script_scale = scale;
        self
    }

    /// The size factor of a large operator's own glyph.
    pub fn with_symbol_scale(mut self, scale: f64) -> Self {
        self.symbol_scale = scale;
        self
    }

    /// The size factor of a large operator's glyph inside a script.
    pub fn with_sub_symbol_scale(mut self, scale: f64) -> Self {
        self.sub_symbol_scale = scale;
        self
    }

    /// The size factor of the first user-defined size.
    pub fn with_user1_scale(mut self, scale: f64) -> Self {
        self.user1_scale = scale;
        self
    }

    /// The size factor of the second user-defined size.
    pub fn with_user2_scale(mut self, scale: f64) -> Self {
        self.user2_scale = scale;
        self
    }

    /// The spacing table.
    pub fn with_spacing(mut self, spacing: Spacing) -> Self {
        self.spacing = spacing;
        self
    }

    /// The functional style slots.
    pub fn with_fonts(mut self, fonts: StyleFonts) -> Self {
        self.fonts = fonts;
        self
    }

    /// The nesting level the equation starts at.
    pub fn with_level(mut self, level: u8) -> Self {
        self.level = level;
        self
    }

    /// Size factor applied at `level`: full at 0, `script_scale` at 1, `script_script_scale`
    /// from 2 onwards.
    pub fn scale(&self, level: u8) -> f64 {
        match level {
            0 => 1.0,
            1 => self.script_scale,
            _ => self.script_script_scale,
        }
    }

    /// Font size in points at `level`.
    pub fn size_at(&self, level: u8) -> f64 {
        self.size * self.scale(level)
    }

    /// Font size in points of a size class, ignoring the nesting level.
    ///
    /// The classes are the seven MathType typesizes plus the crate's text size: a character which
    /// records one is set at that many points wherever it sits, which is what makes redefining a
    /// typesize move every character set in it.
    pub fn tier_size(&self, style: MathStyle) -> f64 {
        let factor = match style {
            MathStyle::Full | MathStyle::Text => 1.0,
            MathStyle::Script => self.script_scale,
            MathStyle::ScriptScript => self.script_script_scale,
            MathStyle::Symbol => self.symbol_scale,
            MathStyle::SubSymbol => self.sub_symbol_scale,
            MathStyle::User1 => self.user1_scale,
            MathStyle::User2 => self.user2_scale,
            // A size class this version does not know resolves at full size.
            _ => 1.0,
        };
        self.size * factor
    }
}

impl Default for LayoutStyle {
    /// Ten point at full size, with MathType's default typesize ratios: 7, 5 and 18 points at a
    /// 12 point full size.
    fn default() -> Self {
        Self {
            size: 10.0,
            script_scale: 7.0 / 12.0,
            script_script_scale: 5.0 / 12.0,
            symbol_scale: 1.5,
            sub_symbol_scale: 1.0,
            user1_scale: 0.75,
            user2_scale: 1.5,
            spacing: Spacing::default(),
            fonts: StyleFonts::default(),
            level: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LayoutStyle, StyleFonts};
    use mt_core::{Class, Font, MathStyle, StyleRef};

    #[test]
    fn scale_saturates_at_the_second_factor() {
        let style = LayoutStyle::display(12.0);
        assert_eq!(style.scale(0), 1.0);
        assert_eq!(style.scale(1), 7.0 / 12.0);
        assert_eq!(style.scale(2), 5.0 / 12.0);
        assert_eq!(style.scale(9), 5.0 / 12.0);
        assert_eq!(style.size_at(0), 12.0);
        assert_eq!(style.size_at(1), 7.0);
    }

    #[test]
    fn the_defaults_are_math_types_typesize_table() {
        let style = LayoutStyle::display(12.0);
        assert_eq!(style.size_at(1), 7.0);
        assert_eq!(style.size_at(2), 5.0);
        assert_eq!(style.size * style.symbol_scale, 18.0);
    }

    #[test]
    fn a_size_class_has_math_types_default_points() {
        let style = LayoutStyle::display(12.0);
        assert_eq!(style.tier_size(MathStyle::Full), 12.0);
        assert_eq!(style.tier_size(MathStyle::Text), 12.0);
        assert_eq!(style.tier_size(MathStyle::Script), 7.0);
        assert_eq!(style.tier_size(MathStyle::ScriptScript), 5.0);
        assert_eq!(style.tier_size(MathStyle::Symbol), 18.0);
        assert_eq!(style.tier_size(MathStyle::SubSymbol), 12.0);
        assert_eq!(style.tier_size(MathStyle::User1), 9.0);
        assert_eq!(style.tier_size(MathStyle::User2), 18.0);
    }

    #[test]
    fn the_user_styles_have_slots_of_their_own() {
        let mut slots = StyleFonts::default();
        assert_eq!(slots.resolve_ref(StyleRef::User1), Font::Upright);
        slots.user1 = Font::Bold;
        slots.user2 = Font::Script;
        assert_eq!(slots.resolve_ref(StyleRef::User1), Font::Bold);
        assert_eq!(slots.resolve_ref(StyleRef::User2), Font::Script);
        assert_eq!(slots.slot(7), Some(&Font::Bold));
        assert_eq!(slots.slot(8), Some(&Font::Script));
        assert_eq!(slots.slot(9), None);
        *slots.slot_mut(2).expect("the variable slot") = Font::Monospace;
        assert_eq!(slots.variable, Font::Monospace);
        assert_eq!(slots.slot_mut(9), None);
    }

    #[test]
    fn the_level_survives_the_struct_update_syntax() {
        let style = LayoutStyle {
            level: 2,
            ..LayoutStyle::display(8.0)
        };
        assert_eq!(style.level, 2);
        assert_eq!(style.size, 8.0);
        assert_eq!(style.script_scale, 7.0 / 12.0);
    }

    #[test]
    fn default_slots_keep_the_tree_face() {
        let slots = StyleFonts::default();
        assert_eq!(slots.resolve('x', Class::Ord, Font::Italic), Font::Italic);
        assert_eq!(slots.resolve('7', Class::Ord, Font::Upright), Font::Upright);
        assert_eq!(slots.resolve('+', Class::Bin, Font::Upright), Font::Upright);
        assert_eq!(slots.resolve('α', Class::Ord, Font::Italic), Font::Italic);
        assert_eq!(slots.resolve('v', Class::Ord, Font::Bold), Font::Bold);
        assert_eq!(slots.resolve('x', Class::Ord, Font::Script), Font::Script);
        assert_eq!(slots.resolve('∑', Class::Op, Font::Upright), Font::Upright);
    }

    #[test]
    fn uppercase_greek_is_upright_while_lowercase_takes_the_greek_slot() {
        let slots = StyleFonts {
            greek: Font::Script,
            ..StyleFonts::default()
        };
        assert_eq!(slots.resolve('Δ', Class::Ord, Font::Upright), Font::Upright);
        assert_eq!(slots.resolve('α', Class::Ord, Font::Italic), Font::Script);
    }

    #[test]
    fn every_uppercase_greek_letter_resolves_upright() {
        let slots = StyleFonts {
            greek: Font::Script,
            ..StyleFonts::default()
        };
        let capitals = [
            'Α', 'Β', 'Γ', 'Δ', 'Ε', 'Ζ', 'Η', 'Θ', 'Ι', 'Κ', 'Λ', 'Μ', 'Ν', 'Ξ', 'Ο', 'Π', 'Ρ',
            'Σ', 'Τ', 'Υ', 'Φ', 'Χ', 'Ψ', 'Ω', 'Ά', 'Έ', 'Ή', 'Ί', 'Ό', 'Ύ', 'Ώ', 'Ϊ', 'Ϋ', 'ϒ',
            'ϓ', 'ϔ', 'ϴ', 'Ἀ', 'Ὠ', 'ᾼ',
        ];
        for ch in capitals {
            assert_eq!(
                slots.resolve(ch, Class::Ord, Font::Upright),
                Font::Upright,
                "U+{:04X} {ch}",
                ch as u32
            );
        }
    }

    #[test]
    fn every_lowercase_greek_letter_takes_the_greek_slot() {
        let slots = StyleFonts {
            greek: Font::Script,
            symbol: Font::Monospace,
            ..StyleFonts::default()
        };
        let small = [
            'α', 'β', 'γ', 'δ', 'ε', 'ζ', 'η', 'θ', 'ι', 'κ', 'λ', 'μ', 'ν', 'ξ', 'ο', 'π', 'ρ',
            'ς', 'σ', 'τ', 'υ', 'φ', 'χ', 'ψ', 'ω', 'ά', 'ϊ', 'ϑ', 'ϕ', 'ϰ', 'ϱ', 'ϵ', 'ἀ', 'ᾳ',
        ];
        for ch in small {
            assert_eq!(
                slots.resolve(ch, Class::Ord, Font::Italic),
                Font::Script,
                "U+{:04X} {ch}",
                ch as u32
            );
        }
        // Punctuation, symbols, the caseless numeral sign and the Coptic letters in the block
        // are not Greek and stay in the symbol slot.
        for ch in ['·', '϶', 'ʹ', 'Ϣ', 'ϣ'] {
            assert_eq!(
                slots.resolve(ch, Class::Ord, Font::Upright),
                Font::Monospace,
                "U+{:04X} {ch}",
                ch as u32
            );
        }
    }

    #[test]
    fn an_explicit_weight_or_slant_survives_on_uppercase_greek() {
        let slots = StyleFonts {
            greek: Font::Script,
            vector: Font::BoldFraktur,
            ..StyleFonts::default()
        };
        assert_eq!(
            slots.resolve('Δ', Class::Ord, Font::Bold),
            Font::BoldFraktur
        );
        assert_eq!(slots.resolve('Δ', Class::Ord, Font::Italic), Font::Italic);
    }

    #[test]
    fn bold_italic_keeps_its_slant_whatever_the_slots_say() {
        let slots = StyleFonts {
            vector: Font::BoldFraktur,
            ..StyleFonts::default()
        };
        for (ch, class) in [
            ('x', Class::Ord),
            ('α', Class::Ord),
            ('1', Class::Ord),
            ('+', Class::Bin),
        ] {
            assert_eq!(
                slots.resolve(ch, class, Font::BoldItalic),
                Font::BoldItalic,
                "{ch} set bold italic is an explicit face"
            );
        }
    }

    #[test]
    fn digits_follow_the_weight_of_the_tree() {
        let mut slots = StyleFonts {
            vector: Font::BoldFraktur,
            number: Font::Monospace,
            ..StyleFonts::default()
        };
        assert_eq!(
            slots.resolve('1', Class::Ord, Font::Upright),
            Font::Monospace
        );
        assert_eq!(
            slots.resolve('1', Class::Ord, Font::Bold),
            Font::BoldFraktur
        );
        slots.vector = Font::Bold;
        assert_eq!(slots.resolve('1', Class::Ord, Font::Bold), Font::Bold);
    }

    #[test]
    fn italic_digits_follow_the_variable_slot() {
        let mut slots = StyleFonts::default();
        assert_eq!(slots.resolve('1', Class::Ord, Font::Italic), Font::Italic);
        slots.variable = Font::Script;
        assert_eq!(slots.resolve('1', Class::Ord, Font::Italic), Font::Script);
    }

    #[test]
    fn slots_restyle_the_roles_of_the_tree() {
        let mut slots = StyleFonts {
            variable: Font::Script,
            number: Font::Bold,
            greek: Font::Upright,
            symbol: Font::BoldItalic,
            vector: Font::BoldItalic,
            function: Font::SansSerif,
            ..StyleFonts::default()
        };
        assert_eq!(slots.resolve('x', Class::Ord, Font::Italic), Font::Script);
        assert_eq!(slots.resolve('x', Class::Ord, Font::Upright), Font::Script);
        assert_eq!(slots.resolve('7', Class::Ord, Font::Upright), Font::Bold);
        assert_eq!(slots.resolve('α', Class::Ord, Font::Italic), Font::Upright);
        assert_eq!(
            slots.resolve('+', Class::Bin, Font::Upright),
            Font::BoldItalic
        );
        assert_eq!(slots.resolve('v', Class::Ord, Font::Bold), Font::BoldItalic);
        assert_eq!(
            slots.resolve('d', Class::Op, Font::Upright),
            Font::SansSerif
        );
        // Explicit faces always pass through.
        assert_eq!(slots.resolve('x', Class::Ord, Font::Fraktur), Font::Fraktur);
        assert_eq!(
            slots.resolve('x', Class::Ord, Font::SansSerif),
            Font::SansSerif
        );
        // Text runs follow the text slot, never the variable rules.
        assert_eq!(slots.text_font(Font::Upright), slots.text);
        slots.text = Font::Bold;
        assert_eq!(slots.text_font(Font::Italic), Font::Bold);
        assert_eq!(slots.text_font(Font::Monospace), Font::Monospace);
    }
}
