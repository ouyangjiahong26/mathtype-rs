//! The default typesize table and the form a caller scales it to.

use mt_mtef::{
    CLIPBOARD_FORMAT, Parsed, Preferences, Unit, default_preferences, default_preferences_at,
    preferences_at,
};

fn value(preferences: &Preferences, index: usize) -> &str {
    preferences.sizes[index].value.as_str()
}

#[test]
fn the_scaled_table_keeps_the_default_ratios() {
    let base = default_preferences();
    let scaled = default_preferences_at(18.0);
    assert_eq!(
        [
            value(&base, 0),
            value(&base, 1),
            value(&base, 2),
            value(&base, 3),
            value(&base, 4)
        ],
        ["12", "7", "5", "18", "12"]
    );
    assert_eq!(
        [
            value(&scaled, 0),
            value(&scaled, 1),
            value(&scaled, 2),
            value(&scaled, 3),
            value(&scaled, 4)
        ],
        ["18", "10.5", "7.5", "27", "18"]
    );
    // The entries that are not font sizes, and the two other tables, stay put.
    assert_eq!(value(&scaled, 7), value(&base, 7));
    assert_eq!(scaled.spaces, base.spaces);
    assert_eq!(scaled.styles, base.styles);
}

#[test]
fn a_table_at_the_default_size_is_the_default_table() {
    assert_eq!(default_preferences_at(12.0), default_preferences());
}

#[test]
fn only_a_non_empty_table_is_declared() {
    let mut parsed = Parsed::default();
    assert!(parsed.declared_preferences().is_none());
    parsed.header.preferences = default_preferences();
    assert_eq!(parsed.declared_preferences(), Some(default_preferences()));
    assert_eq!(CLIPBOARD_FORMAT, "application/x-mathtype-mtef");
}

#[test]
fn a_documents_own_table_scales_by_its_own_ratio() {
    let mut document = default_preferences();
    document.sizes[0].value = "10".to_owned();
    document.sizes[1].value = "6".to_owned();
    // The spacing and style slots belong to the document and survive a change of full size.
    document.spaces[0].value = "120".to_owned();
    let scaled = preferences_at(&document, 12.0);
    assert_eq!(value(&scaled, 0), "12");
    assert_eq!(value(&scaled, 1), "7.2");
    assert_eq!(scaled.spaces, document.spaces);
    assert_eq!(scaled.styles, document.styles);
}

#[test]
fn a_table_without_a_usable_full_size_is_left_alone() {
    let mut document = default_preferences();
    document.sizes[0].unit = Unit::Percent;
    assert_eq!(preferences_at(&document, 12.0), document);
    assert_eq!(
        preferences_at(&default_preferences(), f64::NAN),
        default_preferences()
    );
}

#[test]
fn the_factory_spacing_table_is_thirty_percentages() {
    let preferences = default_preferences();
    assert_eq!(preferences.spaces.len(), 30);
    let values: Vec<&str> = preferences
        .spaces
        .iter()
        .map(|entry| {
            assert_eq!(entry.unit, Unit::Percent);
            entry.value.as_str()
        })
        .collect();
    assert_eq!(
        values,
        [
            "150", "150", "100", "45", "25", "8", "25", "100", "100", "35", "100", "8", "5", "2.5",
            "8", "8", "100", "100", "0", "8", "17", "8", "100", "12.5", "45", "5", "5", "5", "5",
            "10",
        ]
    );
}
