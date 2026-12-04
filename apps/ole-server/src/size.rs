//! The full size an equation object lays out at, and how it travels through the equation stream.
//!
//! An object holds one full size in points. A new object starts at MathType's 12 point default, a
//! loaded object takes the size its stream declares, and a save declares the size the object lays
//! out at. The first typesize entry of the `Equation Native` stream is the one place that size is
//! written down, so the layout, `GetSize`, `GetExtent` and the picture all follow from it.

// The module is built on every host so its rules can be tested where the object server itself
// cannot run: the server is a Windows component, these rules are not.
#![cfg_attr(not(windows), allow(dead_code))]

use mt_mtef::{Preferences, Unit};

/// Full size a new object lays out at, in points.
///
/// MathType's 12 point default is also what a written stream declares and what the editor's
/// default preset shows, so a new object looks the way the equation around it was set.
pub const DEFAULT_POINTS: f64 = 12.0;

/// The full size a stream declares, when its first typesize entry is a usable point size.
pub fn from_preferences(preferences: &Preferences) -> Option<f64> {
    preferences
        .sizes
        .first()
        .filter(|first| first.unit == Unit::Points)
        .and_then(|first| first.value.parse::<f64>().ok())
        .filter(|size| size.is_finite() && *size > 0.0)
}

/// The preferences to write for an object laying out at `size_points`.
///
/// A loaded stream keeps its own table: the font sizes scale to the object's size, while its
/// spacing and style slots stay as the document held them. A new object, or a stream whose table
/// does not name a usable size, gets MathType's default table at that size.
pub fn preferences_for(size_points: f64, loaded: Option<&Preferences>) -> Preferences {
    match loaded.filter(|preferences| from_preferences(preferences).is_some()) {
        Some(preferences) => mt_mtef::preferences_at(preferences, size_points),
        None => mt_mtef::default_preferences_at(size_points),
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_POINTS, from_preferences, preferences_for};

    /// The size a stream declares, written the way the stream writes numbers.
    fn declared(preferences: &mt_mtef::Preferences) -> String {
        preferences.sizes[0].value.clone()
    }

    #[test]
    fn a_new_object_lays_out_at_the_default_full_size() {
        assert_eq!(DEFAULT_POINTS, 12.0);
        let preferences = preferences_for(DEFAULT_POINTS, None);
        assert_eq!(declared(&preferences), "12");
    }

    #[test]
    fn a_new_object_at_another_size_scales_the_default_table() {
        let preferences = preferences_for(10.5, None);
        assert_eq!(declared(&preferences), "10.5");
        // MathType's ratios: 7, 5, 18 and 12 points at a 12 point full size.
        assert_eq!(preferences.sizes[1].value, "6.125");
        assert_eq!(preferences.sizes[2].value, "4.375");
        assert_eq!(preferences.sizes[3].value, "15.75");
        assert_eq!(preferences.sizes[4].value, "10.5");
        // The percentage entries are not font sizes and do not scale.
        assert_eq!(preferences.sizes[5].value, "75");
        assert_eq!(preferences.sizes[6].value, "150");
    }

    #[test]
    fn a_loaded_stream_names_the_size_it_was_written_at() {
        let math = mt_tex::parse("\\frac{a}{b}").expect("the equation parses");
        let stream = mt_mtef::write_with_preferences(&math, &mt_mtef::default_preferences_at(10.5));
        let parsed = mt_mtef::read(&stream.value).expect("the stream parses");
        let size = from_preferences(&parsed.header.preferences).expect("the stream names its size");
        assert!((size - 10.5).abs() < 1e-9, "{size}");
    }

    #[test]
    fn a_stream_without_a_usable_full_size_does_not_name_one() {
        let mut preferences = mt_mtef::default_preferences();
        preferences.sizes.clear();
        assert_eq!(from_preferences(&preferences), None);

        let mut preferences = mt_mtef::default_preferences();
        preferences.sizes[0].value = "full".to_owned();
        assert_eq!(from_preferences(&preferences), None);

        let mut preferences = mt_mtef::default_preferences();
        preferences.sizes[0].unit = mt_mtef::Unit::Percent;
        assert_eq!(from_preferences(&preferences), None);
    }

    #[test]
    fn a_loaded_stream_scales_its_font_sizes_and_keeps_the_rest() {
        let loaded = mt_mtef::default_preferences_at(12.0);
        let preferences = preferences_for(10.5, Some(&loaded));
        assert_eq!(declared(&preferences), "10.5");
        assert_eq!(preferences.sizes[1].value, "6.125");
        assert_eq!(preferences.sizes[3].value, "15.75");
        // Spacing and the style slots belong to the document and stay untouched.
        assert_eq!(preferences.spaces, loaded.spaces);
        assert_eq!(preferences.styles, loaded.styles);
    }

    #[test]
    fn an_unscalable_stream_falls_back_to_the_default_table() {
        let mut loaded = mt_mtef::default_preferences();
        loaded.sizes.clear();
        let preferences = preferences_for(10.5, Some(&loaded));
        assert_eq!(declared(&preferences), "10.5");
        assert_eq!(preferences.sizes[3].value, "15.75");
    }
}
