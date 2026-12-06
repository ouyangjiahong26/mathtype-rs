//! The language resources of the add-in.
//!
//! A text is named by a [`Text`]. Each language table lists every text once, in the order of
//! [`Text::ALL`], so a lookup is an index into the table of the selected language. The ribbon
//! markup is not in these tables: it is one file per language next to `Cargo.toml`, chosen in
//! [`crate::ribbon`]. The language is selected by `mathtype_i18n::init`, which the host entry
//! points call before they answer. A new text is a variant in [`texts`], a row in [`zh::TEXT`]
//! and the same row in [`en::TEXT`].

mod en;
mod texts;
mod zh;

pub use mathtype_i18n::t;
pub use texts::Text;

#[cfg(test)]
mod tests {
    use super::*;
    use mathtype_i18n::table_faults;

    #[test]
    fn both_languages_carry_the_same_entries() {
        // A missing entry, a duplicate and an extra one all fail here, as do a text that fills
        // different placeholders and one that was never translated.
        let faults = table_faults(Text::ALL, zh::TEXT, en::TEXT);
        assert!(faults.is_empty(), "\n{}", faults.join("\n"));
    }
}
