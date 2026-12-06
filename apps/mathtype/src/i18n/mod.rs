//! The language resources of the editor and its command line.
//!
//! A text is named by a [`Text`]. Each language table lists every text once, in the order of
//! [`Text::ALL`], so a lookup is an index into the table of the selected language. The language
//! is selected once by [`init`], which `main` calls before anything is printed or drawn. A new
//! text is a variant in [`texts`], a row in [`zh::TEXT`] and the same row in [`en::TEXT`].

mod en;
mod texts;
mod zh;

pub use mathtype_i18n::{init, t};
pub use texts::Text;

#[cfg(test)]
mod tests {
    use super::*;
    use mathtype_i18n::{Language, fill_in, table_faults};

    #[test]
    fn both_languages_carry_the_same_entries() {
        // The tables are indexed by text, so each has to list every text exactly once and in the
        // order of the text list. A missing entry, a duplicate and an extra one all fail here,
        // as do a text that fills different placeholders and one that was never translated.
        let faults = table_faults(Text::ALL, zh::TEXT, en::TEXT);
        assert!(faults.is_empty(), "\n{}", faults.join("\n"));
    }

    #[test]
    fn a_template_is_filled_in_both_languages() {
        let path = std::path::Path::new("/tmp/equation.bin");
        assert_eq!(
            fill_in(
                Language::English,
                Text::StatusSavedTo,
                &[("path", &path.display())]
            ),
            "Saved to /tmp/equation.bin"
        );
        assert!(
            fill_in(
                Language::Chinese,
                Text::StatusSavedTo,
                &[("path", &path.display())]
            )
            .contains("/tmp/equation.bin")
        );
    }
}
