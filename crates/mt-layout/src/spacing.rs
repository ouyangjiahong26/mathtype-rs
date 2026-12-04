//! The spacing table a layout run uses.
//!
//! The first [`Spacing::MTEF_FIELDS`] entries are MathType's 30 spacing dimensions, in the order
//! an equation stream stores them (see ADR 0010). Their values are percentages: a distance item
//! is a percentage of the full typesize, while `operator-spacing`, `non-operator-spacing` and
//! `radical-width` are percentages of their own normal value. The remaining six entries are
//! engine parameters MathType's stream has no slot for; they go into a preset but not into a
//! stream and not into the Define Spacing dialog, and they are percentages of the material's own
//! size, which keeps the classic em values' nesting behaviour.
//!
//! [`crate::constants`] states the normal values three of the percentage items scale.

/// Declares [`Spacing`]: one struct field, one text key and one default per row.
macro_rules! spacing_fields {
    ($(($key:literal, $field:ident, $default:expr)),* $(,)?) => {
        /// Every tunable spacing the layout engine places material with.
        ///
        /// The [`Default`] value of each field is MathType's factory setting: a percentage of the
        /// full typesize, of the item's normal value where the item says so, or of the material's
        /// own size for the six preset-only parameters.
        #[derive(Clone, Copy, Debug, PartialEq)]
        #[non_exhaustive]
        pub struct Spacing {
            $(
                #[doc = concat!("Text key `", $key, "`.")]
                pub $field: f64,
            )*
        }

        impl Default for Spacing {
            fn default() -> Self {
                Self { $($field: $default,)* }
            }
        }

        impl Spacing {
            /// The preset-file keys, in field order: the 30 stream dimensions first, then the six
            /// engine parameters.
            pub const KEYS: &'static [&'static str] = &[$($key),*];

            /// The factory setting of every entry.
            pub fn new() -> Self {
                Self::default()
            }

            /// The value stored under `key`, or `None` when no field carries that key.
            pub fn get(&self, key: &str) -> Option<f64> {
                match key {
                    $($key => Some(self.$field),)*
                    _ => None,
                }
            }

            /// Store `value` under `key`; `false` when no field carries that key.
            pub fn set(&mut self, key: &str, value: f64) -> bool {
                match key {
                    $(
                        $key => {
                            self.$field = value;
                            true
                        }
                    )*
                    _ => false,
                }
            }

            /// The table with `value` stored under `key`, unchanged when the key names no field.
            pub fn with(mut self, key: &str, value: f64) -> Self {
                self.set(key, value);
                self
            }
        }
    };
}

spacing_fields! {
    // The 30 dimensions an equation stream stores, in stream order.
    ("line-spacing", line_spacing, 150.0),
    ("matrix-row-spacing", matrix_row_spacing, 150.0),
    ("matrix-col-spacing", matrix_col_spacing, 100.0),
    ("superscript-height", superscript_height, 45.0),
    ("subscript-depth", subscript_depth, 25.0),
    ("subsup-gap", subsup_gap, 8.0),
    ("limit-height", limit_height, 25.0),
    ("limit-depth", limit_depth, 100.0),
    ("limit-line-spacing", limit_line_spacing, 100.0),
    ("numerator-height", numerator_height, 35.0),
    ("denominator-depth", denominator_depth, 100.0),
    ("fraction-bar-overhang", fraction_bar_overhang, 8.0),
    ("fraction-bar-thickness", fraction_bar_thickness, 5.0),
    ("sub-fraction-bar-thickness", sub_fraction_bar_thickness, 2.5),
    ("fraction-gap", fraction_gap, 8.0),
    ("fence-overhang", fence_overhang, 8.0),
    ("operator-spacing", operator_spacing, 100.0),
    ("non-operator-spacing", non_operator_spacing, 100.0),
    ("character-width", character_width, 0.0),
    ("minimum-gap", minimum_gap, 8.0),
    ("radical-gap-vertical", radical_gap_vertical, 17.0),
    ("radical-gap-horizontal", radical_gap_horizontal, 8.0),
    ("radical-width", radical_width, 100.0),
    ("embellishment-gap", embellishment_gap, 12.5),
    ("prime-height", prime_height, 45.0),
    ("box-stroke-thickness", box_stroke_thickness, 5.0),
    ("strike-through-thickness", strike_through_thickness, 5.0),
    ("matrix-line-thickness", matrix_line_thickness, 5.0),
    ("radical-stroke-thickness", radical_stroke_thickness, 5.0),
    ("horizontal-fence-gap", horizontal_fence_gap, 10.0),
    // The engine parameters an equation stream has no slot for.
    ("cjk-latin-space", cjk_latin_kern, 25.0),
    ("script-kern", script_kern, 5.0),
    ("fence-kern", fence_kern, 5.0),
    ("radical-index-gap", radical_index_gap, 10.0),
    ("accent-double-rule-gap", accent_double_rule_gap, 6.0),
    ("frac-slash-shift", frac_slash_shift, 40.0),
}

impl Spacing {
    /// How many of the entries, from the start of [`Spacing::KEYS`], an equation stream stores.
    ///
    /// The Define Spacing dialog lists exactly these; the remaining entries are preset-only.
    pub const MTEF_FIELDS: usize = 30;

    /// The 30 keys an equation stream stores, in stream order.
    pub fn mtef_keys() -> &'static [&'static str] {
        &Self::KEYS[..Self::MTEF_FIELDS]
    }
}

#[cfg(test)]
mod tests {
    use super::Spacing;

    #[test]
    fn the_table_is_thirty_stream_entries_then_six_engine_parameters() {
        assert_eq!(Spacing::KEYS.len(), 36);
        assert_eq!(Spacing::MTEF_FIELDS, 30);
        assert_eq!(
            Spacing::mtef_keys(),
            &[
                "line-spacing",
                "matrix-row-spacing",
                "matrix-col-spacing",
                "superscript-height",
                "subscript-depth",
                "subsup-gap",
                "limit-height",
                "limit-depth",
                "limit-line-spacing",
                "numerator-height",
                "denominator-depth",
                "fraction-bar-overhang",
                "fraction-bar-thickness",
                "sub-fraction-bar-thickness",
                "fraction-gap",
                "fence-overhang",
                "operator-spacing",
                "non-operator-spacing",
                "character-width",
                "minimum-gap",
                "radical-gap-vertical",
                "radical-gap-horizontal",
                "radical-width",
                "embellishment-gap",
                "prime-height",
                "box-stroke-thickness",
                "strike-through-thickness",
                "matrix-line-thickness",
                "radical-stroke-thickness",
                "horizontal-fence-gap",
            ]
        );
    }

    #[test]
    fn the_defaults_are_the_factory_settings_of_adr_0010() {
        let spacing = Spacing::default();
        let expected = [
            150.0, 150.0, 100.0, 45.0, 25.0, 8.0, 25.0, 100.0, 100.0, 35.0, 100.0, 8.0, 5.0, 2.5,
            8.0, 8.0, 100.0, 100.0, 0.0, 8.0, 17.0, 8.0, 100.0, 12.5, 45.0, 5.0, 5.0, 5.0, 5.0,
            10.0,
        ];
        for (key, value) in Spacing::mtef_keys().iter().zip(expected) {
            assert_eq!(spacing.get(key), Some(value), "{key}");
        }
        assert_eq!(spacing.cjk_latin_kern, 25.0);
        assert_eq!(spacing.script_kern, 5.0);
        assert_eq!(spacing.fence_kern, 5.0);
        assert_eq!(spacing.radical_index_gap, 10.0);
        assert_eq!(spacing.accent_double_rule_gap, 6.0);
        assert_eq!(spacing.frac_slash_shift, 40.0);
    }

    #[test]
    fn keys_round_every_field() {
        let mut spacing = Spacing::default();
        assert_eq!(Spacing::KEYS.len(), 36);
        for (index, key) in Spacing::KEYS.iter().enumerate() {
            let value = 0.1 + index as f64;
            assert!(spacing.set(key, value), "{key} must name a field");
            assert_eq!(spacing.get(key), Some(value), "{key} must read back");
        }
        assert!(!spacing.set("unknown-key", 1.0));
        assert_eq!(spacing.get("unknown-key"), None);
    }
}
