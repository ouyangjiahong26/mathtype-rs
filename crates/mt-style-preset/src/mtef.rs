//! Conversion between presets and the equation preferences a stream carries.
//!
//! A stream's preferences ([`mt_mtef::Preferences`]) hold a typesize table, a spacing table and
//! one style slot per MathType typeface. The overlap with a preset is the sizes, the style slots
//! and all 30 entries of the spacing table, in stream order. An entry is a percentage of the full
//! typesize, except entries 16, 17 and 22 (operator spacing, non-operator spacing and radical
//! width), which are percentages of their normal value. The preset stores the same percentages,
//! so [`to_preferences`] and [`from_preferences`] convert units only.
//!
//! Style slots can only name one of the four fonts the named styles use (Times New Roman,
//! Symbol, Courier New, MT Extra) plus bold and italic bits. The stream also defines a CJK
//! face, and its style slot 12 points at it; the preset has no slot of its own for it, so that
//! entry keeps the stream default. Faces outside that set, namely script, fraktur, double-struck
//! and sans-serif, convert to the Times slot with their bold bit and read back as the Times
//! face. Sizes survive exactly; `text` has no slot of its own in a stream and reads back as the
//! full size.

use mt_core::Font;
use mt_layout::{LayoutStyle, Spacing, StyleFonts};
use mt_mtef::{Dimension, Preferences, StyleDef, Unit};

use crate::{PresetSizes, StylePreset, number};

/// The layout style a stream's typesize table describes: its full size and the ratios of the sub,
/// subsub and symbol entries. The spacing table and the font slots stay the engine defaults, so a
/// caller that adopts only the sizes of a stream keeps the faces the preview draws with.
///
/// A stream whose full size or an entry does not read falls back to the engine defaults for that
/// value.
pub fn layout_style_from_sizes(preferences: &Preferences) -> LayoutStyle {
    let default = StylePreset::default();
    let full = dimension(&preferences.sizes.first(), None).unwrap_or(default.sizes.full);
    let ratio = |index: usize, fallback: f64| {
        dimension(&preferences.sizes.get(index), Some(full))
            .map(|points| points / full)
            .filter(|scale| scale.is_finite())
            .unwrap_or(fallback)
    };
    // The user sizes are percentages of the full size in the stream's own table.
    let percent = |index: usize, fallback: f64| {
        preferences
            .sizes
            .get(index)
            .and_then(|entry| entry.value.parse::<f64>().ok())
            .filter(|value| value.is_finite() && *value > 0.0)
            .map(|value| match entry_unit(preferences, index) {
                Unit::Percent => value / 100.0,
                _ => value / full,
            })
            .unwrap_or(fallback)
    };
    LayoutStyle {
        size: full,
        script_scale: ratio(1, default.sizes.script / default.sizes.full),
        script_script_scale: ratio(2, default.sizes.script_script / default.sizes.full),
        symbol_scale: ratio(3, LayoutStyle::default().symbol_scale),
        sub_symbol_scale: ratio(4, default.sizes.sub_symbol / default.sizes.full),
        user1_scale: percent(5, default.sizes.user1 / 100.0),
        user2_scale: percent(6, default.sizes.user2 / 100.0),
        ..LayoutStyle::default()
    }
}

/// The unit of one entry of the stream's typesize table.
fn entry_unit(preferences: &Preferences, index: usize) -> Unit {
    preferences
        .sizes
        .get(index)
        .map_or(Unit::Points, |entry| entry.unit)
}

/// The preferences a stream written under this preset declares.
///
/// The typesize table's full, script, script-script and symbol entries become the preset's, the
/// symbol size being the full size times the factor the preview draws a large operator at; the
/// style slots follow the preset's seven functional styles in typeface order; all 30 spacing
/// entries become the preset's, in percent and in stream order; everything the preset does not
/// model keeps [`mt_mtef::default_preferences`].
///
/// A stream holding Greek letters declares the Symbol definition in both Greek slots, because
/// the character records carry Symbol positions. Reading such a stream back therefore imports
/// `greek` as the Symbol face, not as the preset's own face.
pub fn to_preferences(preset: &StylePreset) -> Preferences {
    let mut preferences = mt_mtef::default_preferences();
    let style = preset.layout_style();
    let sizes = [
        ("full", preset.sizes.full, Unit::Points),
        ("script", preset.sizes.script, Unit::Points),
        ("script-script", preset.sizes.script_script, Unit::Points),
        // The symbol sizes are the factors the preview draws a large operator's own glyph at, so
        // a MathType reader typesets the operator at the size the canvas shows.
        (
            "symbol",
            preset.sizes.full * style.symbol_scale,
            Unit::Points,
        ),
        (
            "sub-symbol",
            preset.sizes.full * style.sub_symbol_scale,
            Unit::Points,
        ),
        // The user sizes are percentages of the full size in MathType's own table.
        ("user1", preset.sizes.user1, Unit::Percent),
        ("user2", preset.sizes.user2, Unit::Percent),
    ];
    for (index, (_, value, unit)) in sizes.iter().enumerate() {
        preferences.sizes[index] = Dimension {
            unit: *unit,
            value: number(*value),
        };
    }
    let slots = [
        preset.styles.text,
        preset.styles.function,
        preset.styles.variable,
        preset.styles.greek,
        preset.styles.greek,
        preset.styles.symbol,
        preset.styles.vector,
        preset.styles.number,
        preset.styles.user1,
        preset.styles.user2,
    ];
    for (index, font) in slots.iter().enumerate() {
        let (definition, style) = style_def(*font);
        preferences.styles[index] = StyleDef {
            font: Some(definition),
            style,
        };
    }
    for (index, key) in Spacing::mtef_keys().iter().enumerate() {
        preferences.spaces[index] = Dimension {
            unit: Unit::Percent,
            value: number(preset.spaces.get(key).unwrap_or(0.0)),
        };
    }
    preferences
}

/// `stream` with the edits of `preset` laid over it.
///
/// The edit is what separates `preset` from the preset `stream` itself describes: every size,
/// style slot and spacing entry where the two differ is written into a copy of `stream`, and
/// everything else stays as the stream has it, including the units it wrote an unchanged entry
/// in and the style slots that point at fonts a preset has no name for.
pub fn merge_preferences(stream: &Preferences, preset: &StylePreset) -> Preferences {
    let before = to_preferences(&from_preferences(stream));
    let after = to_preferences(preset);
    let mut merged = stream.clone();
    overlay(&mut merged.sizes, &before.sizes, &after.sizes);
    overlay(&mut merged.styles, &before.styles, &after.styles);
    overlay(&mut merged.spaces, &before.spaces, &after.spaces);
    merged
}

/// Copy the entries of `after` that differ from `before` into `table`, extending a table that is
/// too short with the entries of `after` up to the changed one.
fn overlay<T: Clone + PartialEq>(table: &mut Vec<T>, before: &[T], after: &[T]) {
    for (index, (was, now)) in before.iter().zip(after).enumerate() {
        if was == now {
            continue;
        }
        if table.len() <= index {
            table.extend_from_slice(&after[table.len()..=index]);
        }
        table[index] = now.clone();
    }
}

/// The percentage of `full` a distance spacing entry stands for, whatever unit it was written in.
///
/// Entries that do not parse, are not finite, are negative or would read as 1000 points or more
/// return `None`, as do entries in an unknown unit.
fn space_percent(entry: Option<&Dimension>, full: f64) -> Option<f64> {
    let entry = entry?;
    let value: f64 = entry.value.parse().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let points = match entry.unit {
        Unit::Percent => value / 100.0 * full,
        _ => points_of(entry, Some(full))?,
    };
    // Round the division noise a unit conversion leaves, so a factory value written as "35"
    // reads back as 35 rather than 34.99999999999999.
    (points < 1000.0).then_some(((points / full * 100.0) * 1e6).round() / 1e6)
}

/// The factor a percentage-of-normal entry carries.
///
/// MathType writes these entries only as percentages, so any other unit is unreadable and the
/// engine keeps its own value rather than reading the distance as a share of the full typesize.
fn space_factor(entry: Option<&Dimension>) -> Option<f64> {
    let entry = entry?;
    if entry.unit != Unit::Percent {
        return None;
    }
    let value: f64 = entry.value.parse().ok()?;
    (value.is_finite() && (0.0..1e6).contains(&value)).then_some(value)
}

/// The preset a stream's preferences describe.
///
/// The name is [`StylePreset::default`]'s, since a stream carries none; sizes and the distance
/// spacing entries convert from whatever unit they were written in, with percent entries read
/// against the full size; the three percentage-of-normal entries (operator spacing, non-operator
/// spacing and radical width) read only percentages; the symbol size stays the engine's
/// large-operator factor, which a preset has no field for; style slots past the seven functional
/// ones (user styles, MT Extra) are ignored; an entry that does not read keeps the engine's
/// value.
pub fn from_preferences(preferences: &Preferences) -> StylePreset {
    let default = StylePreset::default();
    let full = dimension(&preferences.sizes.first(), None).unwrap_or(default.sizes.full);
    let slot = |index: usize| preferences.styles.get(index).copied();
    let mut spaces = default.spaces;
    for (index, key) in Spacing::mtef_keys().iter().enumerate() {
        let value = if matches!(index, 16 | 17 | 22) {
            space_factor(preferences.spaces.get(index))
        } else {
            space_percent(preferences.spaces.get(index), full)
        };
        if let Some(value) = value {
            spaces.set(key, value);
        }
    }
    StylePreset {
        name: "导入的预设".to_owned(),
        sizes: PresetSizes {
            full,
            text: full,
            script: dimension(&preferences.sizes.get(1), Some(full))
                .unwrap_or_else(|| full * 7.0 / 12.0),
            script_script: dimension(&preferences.sizes.get(2), Some(full))
                .unwrap_or_else(|| full * 5.0 / 12.0),
            symbol: dimension(&preferences.sizes.get(3), Some(full)).unwrap_or(full * 1.5),
            sub_symbol: dimension(&preferences.sizes.get(4), Some(full)).unwrap_or(full),
            user1: percent_of(preferences, 5, full).unwrap_or(75.0),
            user2: percent_of(preferences, 6, full).unwrap_or(150.0),
            step: 1.0,
        },
        spaces,
        styles: StyleFonts {
            text: font_of(slot(0), Font::Upright),
            function: font_of(slot(1), Font::Upright),
            variable: font_of(slot(2), Font::Italic),
            greek: font_of(slot(3), Font::Italic),
            symbol: font_of(slot(5), Font::Upright),
            vector: font_of(slot(6), Font::Bold),
            number: font_of(slot(7), Font::Upright),
            user1: font_of(slot(8), Font::Upright),
            user2: font_of(slot(9), Font::Upright),
        },
        ..default
    }
}

/// One entry of the typesize table as a percentage of the full size.
fn percent_of(preferences: &Preferences, index: usize, full: f64) -> Option<f64> {
    let entry = preferences.sizes.get(index)?;
    let value: f64 = entry.value.parse().ok()?;
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    Some(match entry.unit {
        Unit::Percent => value,
        _ => value / full * 100.0,
    })
}

/// A stream style def as (1-based font definition index, character style bits).
fn style_def(font: Font) -> (usize, u8) {
    let bits = |bold: bool, italic: bool| u8::from(bold) | u8::from(italic) << 1;
    match font {
        Font::Upright => (1, bits(false, false)),
        Font::Italic => (1, bits(false, true)),
        Font::Bold => (1, bits(true, false)),
        Font::BoldItalic => (1, bits(true, true)),
        Font::Symbol => (2, bits(false, false)),
        Font::Monospace => (3, bits(false, false)),
        Font::Extra => (4, bits(false, false)),
        Font::SansSerif | Font::Script | Font::Fraktur | Font::DoubleStruck => {
            (1, bits(false, false))
        }
        Font::SansSerifItalic => (1, bits(false, true)),
        Font::SansSerifBold | Font::BoldScript | Font::BoldFraktur => (1, bits(true, false)),
        Font::SansSerifBoldItalic => (1, bits(true, true)),
        // Fences and the Euclid faces are named by an equation stream, never by a preset slot.
        // A preset written from a tree that carries one spells the standard face of its weight
        // and slant.
        Font::Fences
        | Font::Euclid
        | Font::EuclidItalic
        | Font::EuclidBold
        | Font::EuclidBoldItalic
        | Font::EuclidSymbol
        | Font::EuclidSymbolItalic
        | Font::EuclidSymbolBold
        | Font::EuclidSymbolBoldItalic
        | Font::EuclidExtra
        | Font::EuclidExtraBold => (1, bits(font.is_bold(), font.is_italic())),
    }
}

/// The face a stream style slot names, or `fallback` when the slot is absent.
fn font_of(slot: Option<StyleDef>, fallback: Font) -> Font {
    let Some(slot) = slot else { return fallback };
    let bold = slot.bold();
    let italic = slot.italic();
    match slot.font {
        Some(2) => Font::Symbol,
        Some(3) => Font::Monospace,
        Some(4) => Font::Extra,
        _ => match (bold, italic) {
            (false, false) => Font::Upright,
            (true, false) => Font::Bold,
            (false, true) => Font::Italic,
            (true, true) => Font::BoldItalic,
        },
    }
}

/// A dimension as points, given the full size percent entries are relative to.
///
/// Entries that do not parse, are not finite or fall outside sane bounds read as `None`.
fn dimension(entry: &Option<&Dimension>, full: Option<f64>) -> Option<f64> {
    points_of((*entry)?, full).filter(|points| *points > 0.0)
}

/// A dimension as points, zero included, which a spacing may be.
fn points_of(entry: &Dimension, full: Option<f64>) -> Option<f64> {
    let value: f64 = entry.value.parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let points = match entry.unit {
        Unit::Points => value,
        Unit::Inches => value * 72.0,
        Unit::Centimeters => value * 72.0 / 2.54,
        Unit::Picas => value * 12.0,
        Unit::Percent => value / 100.0 * full?,
        Unit::Other(_) => return None,
    };
    (0.0..1000.0).contains(&points).then_some(points)
}

#[cfg(test)]
mod tests {
    use super::super::{builtins, parse};
    use super::*;
    use mt_core::Font;

    /// A preset whose slots the stream format can name exactly.
    fn expressible() -> StylePreset {
        parse(
            "[meta]\nname = 可表达的预设\n\
             [sizes]\nfull = 14\ntext = 14\nscript = 9\nscript-script = 6\n\
             [styles]\ntext = upright\nfunction = upright\nvariable = bold-italic\n\
             greek = italic\nsymbol = symbol\nvector = bold\nnumber = monospace\n\
             user1 = bold\nuser2 = bold-italic\n",
        )
        .unwrap()
    }

    #[test]
    fn sizes_and_slots_travel_into_the_preferences() {
        let preferences = to_preferences(&expressible());
        let value = |index: usize| preferences.sizes[index].value.as_str();
        assert_eq!((value(0), value(1), value(2)), ("14", "9", "6"));
        // The symbol size is the full size at the preview's large-operator factor, 1.5.
        assert_eq!(value(3), "21");
        // The sub-symbol follows the full size when the file leaves it out.
        assert_eq!(value(4), "14");
        // The user sizes are percentages of the full size, as MathType's own table has them.
        assert_eq!((value(5), preferences.sizes[5].unit), ("75", Unit::Percent));
        assert_eq!(
            (value(6), preferences.sizes[6].unit),
            ("150", Unit::Percent)
        );
        assert_eq!(preferences.sizes[0].unit, Unit::Points);
        let def = |index: usize| preferences.styles[index];
        assert_eq!(
            def(0),
            StyleDef {
                font: Some(1),
                style: 0
            }
        );
        assert_eq!(
            def(2),
            StyleDef {
                font: Some(1),
                style: 3
            }
        );
        assert_eq!(
            def(5),
            StyleDef {
                font: Some(2),
                style: 0
            }
        );
        assert_eq!(
            def(6),
            StyleDef {
                font: Some(1),
                style: 1
            }
        );
        assert_eq!(
            def(7),
            StyleDef {
                font: Some(3),
                style: 0
            }
        );
        // The user slots are the preset's ninth and tenth, at typeface 9 and 10.
        assert_eq!(
            def(8),
            StyleDef {
                font: Some(1),
                style: 1
            }
        );
        assert_eq!(
            def(9),
            StyleDef {
                font: Some(1),
                style: 3
            }
        );
        // Slots the preset has no say in keep the stream defaults.
        assert_eq!(def(10), mt_mtef::default_preferences().styles[10]);
    }

    #[test]
    fn expressible_presets_survive_the_stream_round_trip() {
        let preset = expressible();
        let back = from_preferences(&to_preferences(&preset));
        assert_eq!(back.sizes, preset.sizes);
        assert_eq!(back.styles, preset.styles);
        assert_eq!(back.spaces, preset.spaces);
    }

    #[test]
    fn the_default_preset_declares_twelve_point_sizes() {
        let preferences = to_preferences(&builtins()[0]);
        let value = |index: usize| preferences.sizes[index].value.as_str();
        assert_eq!(
            (value(0), value(1), value(2), value(3)),
            ("12", "8.4", "6", "18")
        );
    }

    #[test]
    fn builtins_declare_the_sizes_the_canvas_uses() {
        for (preset, symbol) in crate::builtins().iter().zip(["18", "18", "18", "30"]) {
            let preferences = to_preferences(preset);
            let value = |index: usize| preferences.sizes[index].value.as_str();
            assert_eq!(value(0), number(preset.sizes.full), "{}", preset.name);
            assert_eq!(value(1), number(preset.sizes.script), "{}", preset.name);
            assert_eq!(
                value(2),
                number(preset.sizes.script_script),
                "{}",
                preset.name
            );
            assert_eq!(value(3), symbol, "{}: the symbol size", preset.name);
        }
    }

    #[test]
    fn a_streams_typesizes_give_their_ratios_with_the_engine_faces() {
        let style = layout_style_from_sizes(&mt_mtef::default_preferences());
        assert_eq!(style.size, 12.0);
        assert!((style.script_scale - 7.0 / 12.0).abs() < 1e-12);
        assert!((style.script_script_scale - 5.0 / 12.0).abs() < 1e-12);
        assert!((style.symbol_scale - 1.5).abs() < 1e-12);
        assert_eq!(style.fonts, StyleFonts::default());
        assert_eq!(style.spacing, mt_layout::Spacing::default());
    }

    #[test]
    fn sizes_that_do_not_read_keep_the_engine_ratio() {
        let mut preferences = mt_mtef::default_preferences();
        preferences.sizes.clear();
        let style = layout_style_from_sizes(&preferences);
        assert_eq!(style.size, StylePreset::default().sizes.full);
        assert!((style.script_scale - 7.0 / 12.0).abs() < 1e-12);
        assert!((style.script_script_scale - 5.0 / 12.0).abs() < 1e-12);
        assert!((style.symbol_scale - 1.5).abs() < 1e-12);

        // Units convert against the full size; a zero entry falls back on its own.
        let mut preferences = mt_mtef::default_preferences();
        preferences.sizes[0] = Dimension {
            unit: Unit::Inches,
            value: "0.25".to_owned(),
        };
        preferences.sizes[1] = Dimension {
            unit: Unit::Percent,
            value: "50".to_owned(),
        };
        preferences.sizes[2] = Dimension {
            unit: Unit::Points,
            value: "0".to_owned(),
        };
        let style = layout_style_from_sizes(&preferences);
        assert_eq!(style.size, 18.0);
        assert!((style.script_scale - 0.5).abs() < 1e-12);
        assert!((style.script_script_scale - 5.0 / 12.0).abs() < 1e-12);
        assert!((style.symbol_scale - 1.0).abs() < 1e-12);
    }

    #[test]
    fn exotic_faces_convert_to_the_times_slot_with_their_bold_bit() {
        let preset = parse("[styles]\nvariable = script\nvector = bold-fraktur\n").unwrap();
        let preferences = to_preferences(&preset);
        assert_eq!(
            preferences.styles[2],
            StyleDef {
                font: Some(1),
                style: 0
            }
        );
        assert_eq!(
            preferences.styles[6],
            StyleDef {
                font: Some(1),
                style: 1
            }
        );
        // Reading back yields the Times face, by design.
        let back = from_preferences(&preferences);
        assert_eq!(back.styles.variable, Font::Upright);
        assert_eq!(back.styles.vector, Font::Bold);
    }

    #[test]
    fn dimensions_convert_from_any_unit() {
        let mut preferences = mt_mtef::default_preferences();
        preferences.sizes[0] = Dimension {
            unit: Unit::Centimeters,
            value: "0.5".to_owned(),
        };
        preferences.sizes[1] = Dimension {
            unit: Unit::Percent,
            value: "50".to_owned(),
        };
        let preset = from_preferences(&preferences);
        assert!((preset.sizes.full - 0.5 * 72.0 / 2.54).abs() < 1e-9);
        assert!((preset.sizes.script - preset.sizes.full * 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_greek_letter_names_the_symbol_face_under_every_preset() {
        // The preset's Greek slot is the face the preview draws Greek with, while the character
        // record names a position in the Symbol encoding. The stream must declare the Symbol
        // definition for both Greek slots, whatever the preset says.
        let math = mt_core::Math::new(mt_core::Node::row([mt_core::Node::Char(mt_core::Char {
            style_ref: None,
            ch: '\u{03D5}',
            class: mt_core::Class::Ord,
            font: Font::Italic,
        })]));
        for preset in builtins() {
            let stream = mt_mtef::write_with_preferences(&math, &to_preferences(preset));
            let read = mt_mtef::read(&stream).expect("the stream must read back");
            for (index, style) in [(3, 2), (4, 0)] {
                assert_eq!(
                    read.header.preferences.styles[index],
                    StyleDef {
                        font: Some(2),
                        style
                    },
                    "{}: the Greek slot must name the Symbol definition",
                    preset.name
                );
            }
        }
    }

    #[test]
    fn the_builtins_embed_as_valid_stream_preferences() {
        let math = mt_core::Math::new(mt_core::Node::variable('x'));
        for preset in builtins() {
            let stream = mt_mtef::write_with_preferences(&math, &to_preferences(preset));
            let read = mt_mtef::read(&stream).expect("the stream must read back");
            assert_eq!(
                read.header.preferences.sizes[0].value,
                number(preset.sizes.full),
                "{}: the full size must be embedded",
                preset.name
            );
        }
    }

    #[test]
    fn every_spacing_entry_travels_in_stream_order() {
        let mut preset = expressible();
        preset.spaces.line_spacing = 207.0;
        preset.spaces.matrix_row_spacing = 0.0;
        preset.spaces.non_operator_spacing = 80.0;
        preset.spaces.radical_width = 125.0;
        let preferences = to_preferences(&preset);
        for (index, key) in Spacing::mtef_keys().iter().enumerate() {
            assert_eq!(
                preferences.spaces[index],
                Dimension {
                    unit: Unit::Percent,
                    value: number(preset.spaces.get(key).unwrap()),
                },
                "{key}"
            );
        }
        let back = from_preferences(&preferences);
        assert_eq!(back.spaces.line_spacing, 207.0);
        assert_eq!(back.spaces.matrix_row_spacing, 0.0);
        assert_eq!(back.spaces.non_operator_spacing, 80.0);
        assert_eq!(back.spaces.radical_width, 125.0);
    }

    #[test]
    fn the_normal_percentage_entries_read_only_percentages() {
        let mut preferences = mt_mtef::default_preferences();
        preferences.spaces[17] = Dimension {
            unit: Unit::Percent,
            value: "80".to_owned(),
        };
        assert_eq!(
            from_preferences(&preferences).spaces.non_operator_spacing,
            80.0
        );
        // A distance written for a percentage-of-normal entry is unreadable and keeps the
        // engine's default rather than being read as a share of the full typesize.
        preferences.spaces[17] = Dimension {
            unit: Unit::Points,
            value: "2".to_owned(),
        };
        assert_eq!(
            from_preferences(&preferences).spaces.non_operator_spacing,
            100.0
        );
    }

    #[test]
    fn the_default_preset_declares_the_factory_spacing_table() {
        let preferences = to_preferences(&StylePreset::default());
        assert_eq!(preferences.spaces, mt_mtef::default_preferences().spaces);
    }

    #[test]
    fn spacings_in_other_units_read_against_the_full_size() {
        let mut preferences = mt_mtef::default_preferences();
        preferences.spaces[0] = Dimension {
            unit: Unit::Points,
            value: "18".to_owned(),
        };
        preferences.spaces[1] = Dimension {
            unit: Unit::Inches,
            value: "0.5".to_owned(),
        };
        let preset = from_preferences(&preferences);
        assert!((preset.spaces.line_spacing - 150.0).abs() < 1e-12);
        assert!((preset.spaces.matrix_row_spacing - 300.0).abs() < 1e-12);
    }

    #[test]
    fn a_spacing_that_does_not_read_keeps_the_engine_value() {
        let mut preferences = mt_mtef::default_preferences();
        preferences.spaces[0].value = "-5".to_owned();
        preferences.spaces[1].value = "many".to_owned();
        let preset = from_preferences(&preferences);
        assert_eq!(preset.spaces, mt_layout::Spacing::default());
        preferences.spaces.clear();
        assert_eq!(
            from_preferences(&preferences).spaces,
            mt_layout::Spacing::default()
        );
    }

    #[test]
    fn a_merge_writes_only_the_spacing_entries_that_changed() {
        let mut stream = to_preferences(&expressible());
        for (index, entry) in stream.spaces.iter_mut().enumerate() {
            entry.value = format!("{}", 3 + index);
        }
        let mut preset = from_preferences(&stream);
        assert_eq!(preset.spaces.line_spacing, 3.0);
        preset.spaces.line_spacing = 200.0;
        preset.spaces.non_operator_spacing = 90.0;
        let merged = merge_preferences(&stream, &preset);
        assert_eq!(merged.spaces[0].value, "200");
        assert_eq!(merged.spaces[17].value, "90");
        for index in 1..stream.spaces.len() {
            if index != 17 {
                assert_eq!(merged.spaces[index], stream.spaces[index], "entry {index}");
            }
        }
        assert_eq!(merged.sizes, stream.sizes);
        assert_eq!(merged.styles, stream.styles);
    }

    #[test]
    fn a_merge_without_edits_returns_the_stream_unchanged() {
        let mut stream = mt_mtef::default_preferences();
        stream.sizes[0] = Dimension {
            unit: Unit::Inches,
            value: "0.25".to_owned(),
        };
        stream.spaces[0] = Dimension {
            unit: Unit::Points,
            value: "27".to_owned(),
        };
        stream.styles[3] = StyleDef {
            font: Some(5),
            style: 2,
        };
        assert_eq!(
            merge_preferences(&stream, &from_preferences(&stream)),
            stream
        );
    }

    #[test]
    fn a_merge_writes_only_the_sizes_and_slots_that_changed() {
        let stream = to_preferences(&expressible());
        let mut preset = from_preferences(&stream);
        preset.sizes.script = 8.0;
        preset.styles.vector = Font::Italic;
        let merged = merge_preferences(&stream, &preset);
        assert_eq!(merged.sizes[1].value, "8");
        assert_eq!(merged.sizes[0], stream.sizes[0]);
        assert_eq!(merged.styles[6], to_preferences(&preset).styles[6]);
        assert_eq!(merged.styles[0], stream.styles[0]);
    }

    #[test]
    fn a_merge_extends_a_stream_table_that_is_too_short() {
        let mut stream = mt_mtef::default_preferences();
        stream.spaces.truncate(1);
        let mut preset = from_preferences(&stream);
        preset.spaces.matrix_row_spacing = 250.0;
        let merged = merge_preferences(&stream, &preset);
        assert_eq!(merged.spaces.len(), 2);
        assert_eq!(merged.spaces[1].value, "250");
    }
}
