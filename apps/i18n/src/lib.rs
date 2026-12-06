//! The language an app speaks, and the lookup that turns one of its texts into its wording.
//!
//! An app declares its texts with [`texts!`] and lists them in two tables, `zh::TEXT` and
//! `en::TEXT`, one row per text in the order of `Text::ALL`. The language follows the system
//! display language: [`init`] selects it once and has to run before anything is shown or
//! printed. Until then a lookup answers Chinese, which is also what tests see. A wording is
//! filled by hand: `{name}` takes the argument of that name and `{{` and `}}` stand for a
//! literal brace, so no wording goes through `format!`.
//!
//! ```
//! mod app {
//!     use mathtype_i18n::{Language, t, texts};
//!
//!     mod zh {
//!         pub(super) const TEXT: &[(super::Text, &str)] =
//!             &[(super::Text::Greeting, "你好，{name}")];
//!     }
//!     mod en {
//!         pub(super) const TEXT: &[(super::Text, &str)] =
//!             &[(super::Text::Greeting, "Hello, {name}")];
//!     }
//!
//!     texts! {
//!         Greeting,
//!     }
//!
//!     pub fn show() {
//!         assert_eq!(t!(Text::Greeting), "你好，{name}");
//!         assert_eq!(t!(Text::Greeting, name = "Li"), "你好，Li");
//!         assert_eq!(
//!             mathtype_i18n::text_in(Language::English, Text::Greeting),
//!             "Hello, {name}"
//!         );
//!         assert!(mathtype_i18n::table_faults(Text::ALL, zh::TEXT, en::TEXT).is_empty());
//!     }
//! }
//!
//! app::show();
//! ```

use std::fmt::Debug;
use std::fmt::Display;
use std::sync::OnceLock;

/// The languages the texts come in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    /// Chinese, the language the apps were written in.
    #[default]
    Chinese,
    English,
}

static SELECTED: OnceLock<Language> = OnceLock::new();

/// Makes every lookup follow the system display language. It has to run before anything is
/// shown; later calls do nothing, so an entry point that cannot tell whether it ran yet can
/// call it again.
pub fn init() {
    let _ = SELECTED.set(system_language());
}

/// The language every lookup resolves in: Chinese until [`init`] has run.
pub fn language() -> Language {
    SELECTED.get().copied().unwrap_or_default()
}

/// The system display language.
///
/// The locale environment variables come first on every platform: they are what a shell, a
/// service unit or a test hands to the process. Windows reads the user's interface language when
/// none of them says anything.
pub fn system_language() -> Language {
    match language_from_environment(|name| std::env::var(name).ok()) {
        Some(language) => language,
        None => platform_language(),
    }
}

/// The language the locale environment variables name, in the order `LC_ALL`, `LC_MESSAGES`,
/// `LANG`. `None` when none of them is set to anything.
fn language_from_environment(get: impl Fn(&str) -> Option<String>) -> Option<Language> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(get)
        .find(|value| !value.is_empty())
        .map(|value| Language::for_locale(&value))
}

#[cfg(not(windows))]
fn platform_language() -> Language {
    Language::English
}

#[cfg(windows)]
fn platform_language() -> Language {
    use windows::Win32::Globalization::GetUserDefaultUILanguage;

    // The low ten bits of the identifier are the primary language, which is the same for
    // Simplified and Traditional Chinese.
    const PRIMARY_LANGUAGE: u16 = 0x3FF;
    const LANG_CHINESE: u16 = 0x04;
    let langid = unsafe { GetUserDefaultUILanguage() };
    if langid & PRIMARY_LANGUAGE == LANG_CHINESE {
        Language::Chinese
    } else {
        Language::English
    }
}

impl Language {
    /// The language for a locale such as `zh_CN.UTF-8`, `zh-Hant` or `C`: Chinese for every
    /// variant of Chinese, English for everything else.
    pub fn for_locale(locale: &str) -> Language {
        let primary = locale
            .split(['.', '@', '-', '_'])
            .next()
            .unwrap_or_default();
        if primary.eq_ignore_ascii_case("zh") {
            Language::Chinese
        } else {
            Language::English
        }
    }
}

/// A text an app can show, with a wording in each language.
pub trait Wording: Copy {
    /// The wording of this text in `language`.
    fn wording(self, language: Language) -> &'static str;
}

/// The wording of `text` in the selected language.
pub fn text<T: Wording>(text: T) -> &'static str {
    text_in(language(), text)
}

/// The wording of `text` in `language`.
pub fn text_in<T: Wording>(language: Language, text: T) -> &'static str {
    text.wording(language)
}

/// The wording of `text` in the selected language, with its `{name}` placeholders filled from
/// `args`.
pub fn fill<T: Wording>(text: T, args: &[(&str, &dyn Display)]) -> String {
    fill_in(language(), text, args)
}

/// The wording of `text` in `language`, with its `{name}` placeholders filled from `args`.
pub fn fill_in<T: Wording>(language: Language, text: T, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::new();
    fill_template(&mut out, text_in(language, text), args);
    out
}

/// Writes `template` to `out`, replacing every `{name}` with the argument of that name.
/// `{{` and `}}` stand for a literal brace.
fn fill_template(out: &mut String, template: &str, args: &[(&str, &dyn Display)]) {
    use std::fmt::Write;

    let mut chars = template.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '{' && ch != '}' {
            out.push(ch);
            continue;
        }
        if chars.peek() == Some(&ch) {
            chars.next();
            out.push(ch);
            continue;
        }
        if ch == '}' {
            out.push('}');
            continue;
        }
        let name: String = chars.by_ref().take_while(|&next| next != '}').collect();
        match args.iter().find(|(argument, _)| *argument == name) {
            Some((_, value)) => write!(out, "{value}").expect("writing to a String cannot fail"),
            None => {
                debug_assert!(false, "no argument for the placeholder {{{name}}}");
                out.push('{');
                out.push_str(&name);
                out.push('}');
            }
        }
    }
}

/// The wording of a text in the selected language: `t!(Text::MenuFile)`. With arguments, its
/// `{name}` placeholders are filled from them: `t!(Text::SavedTo, path = path.display())`.
#[macro_export]
macro_rules! t {
    ($text:expr $(,)?) => {
        $crate::text($text)
    };
    ($text:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::fill(
            $text,
            &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),+],
        )
    };
}

/// Declares `Text`, an enum with one variant per text the app shows, `Text::ALL` in the order of
/// the language tables, and the lookup of a wording.
///
/// Write it in the module that declares `mod en;` and `mod zh;`: the lookup reads their `TEXT`
/// tables.
#[macro_export]
macro_rules! texts {
    ($($variant:ident),+ $(,)?) => {
        /// A text the app shows.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Text {
            $($variant,)+
        }

        impl Text {
            /// Every text, in the order of the tables.
            pub const ALL: &'static [Text] = &[$(Text::$variant),+];
        }

        impl $crate::Wording for Text {
            fn wording(self, language: $crate::Language) -> &'static str {
                let table = match language {
                    $crate::Language::Chinese => zh::TEXT,
                    $crate::Language::English => en::TEXT,
                };
                // A table that lost a row would panic at the index below without naming the cause.
                debug_assert_eq!(table.len(), Text::ALL.len());
                table[self as usize].1
            }
        }
    };
}

/// What is wrong with a pair of language tables, one line per fault. Empty when each table lists
/// every text of `all` exactly once in its order, both give a text the same placeholders, no
/// wording is empty, and the English table holds no Chinese.
pub fn table_faults<T: Copy + Ord + Debug>(
    all: &[T],
    zh: &[(T, &'static str)],
    en: &[(T, &'static str)],
) -> Vec<String> {
    let mut faults = Vec::new();
    for (name, table) in [("Chinese", zh), ("English", en)] {
        let listed: Vec<T> = table.iter().map(|(text, _)| *text).collect();
        if listed != all {
            faults.push(format!(
                "the {name} table does not list every text once, in the order of Text::ALL"
            ));
        }
    }
    for ((text, chinese), (_, english)) in zh.iter().zip(en.iter()) {
        if chinese.trim().is_empty() || english.trim().is_empty() {
            faults.push(format!("{text:?} has an empty wording"));
        }
        let expected = placeholders(chinese);
        if expected != placeholders(english) {
            faults.push(format!(
                "{text:?} fills {expected:?} in Chinese and {:?} in English",
                placeholders(english)
            ));
        }
        if english
            .chars()
            .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        {
            // A Chinese text copied into the English table is an entry that was never translated.
            faults.push(format!("{text:?} still reads {english} in English"));
        }
    }
    faults
}

/// The `{name}` placeholders of a wording, as a sorted list.
fn placeholders(wording: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut rest = wording.replace("{{", "").replace("}}", "");
    while let Some(open) = rest.find('{') {
        let close = rest[open..].find('}').expect("a placeholder closes");
        names.push(rest[open + 1..open + close].to_owned());
        rest = rest[open + close + 1..].to_owned();
    }
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    mod zh {
        pub(super) const TEXT: &[(super::Text, &str)] = &[
            (super::Text::Plain, "纯文字"),
            (super::Text::Saved, "已保存到 {path}"),
        ];
    }
    mod en {
        pub(super) const TEXT: &[(super::Text, &str)] = &[
            (super::Text::Plain, "Plain text"),
            (super::Text::Saved, "Saved to {path}"),
        ];
    }

    texts! {
        Plain,
        Saved,
    }

    #[test]
    fn the_test_tables_agree() {
        assert!(table_faults(Text::ALL, zh::TEXT, en::TEXT).is_empty());
    }

    #[test]
    fn a_template_is_filled_in_both_languages() {
        let path = std::path::Path::new("/tmp/equation.bin");
        assert_eq!(
            fill_in(Language::English, Text::Saved, &[("path", &path.display())]),
            "Saved to /tmp/equation.bin"
        );
        assert!(
            fill_in(Language::Chinese, Text::Saved, &[("path", &path.display())])
                .contains("/tmp/equation.bin")
        );
    }

    #[test]
    fn a_template_without_placeholders_ignores_arguments() {
        assert_eq!(fill(Text::Plain, &[]), text(Text::Plain));
    }

    #[test]
    fn doubled_braces_are_literal() {
        let mut out = String::new();
        fill_template(&mut out, "{{x}} and }} {name} {{", &[("name", &7)]);
        assert_eq!(out, "{x} and } 7 {");
    }

    #[test]
    fn the_language_follows_the_locale() {
        for chinese in ["zh_CN.UTF-8", "zh-CN", "zh_TW", "zh-Hant-HK", "zh", "ZH_cn"] {
            assert_eq!(
                Language::for_locale(chinese),
                Language::Chinese,
                "{chinese}"
            );
        }
        for other in [
            "en_US.UTF-8",
            "C",
            "C.UTF-8",
            "POSIX",
            "ja_JP.UTF-8",
            "",
            "zho",
        ] {
            assert_eq!(Language::for_locale(other), Language::English, "{other}");
        }
    }

    #[test]
    fn the_locale_variables_are_read_in_order() {
        let given = |values: &[(&str, &str)]| {
            language_from_environment(|name| {
                values
                    .iter()
                    .find(|(set, _)| *set == name)
                    .map(|(_, value)| value.to_string())
            })
        };
        assert_eq!(given(&[]), None);
        // An empty value counts as unset.
        assert_eq!(
            given(&[("LC_ALL", ""), ("LANG", "zh_CN.UTF-8")]),
            Some(Language::Chinese)
        );
        // LC_ALL wins over LC_MESSAGES and LANG.
        assert_eq!(
            given(&[
                ("LC_ALL", "C"),
                ("LC_MESSAGES", "zh_CN.UTF-8"),
                ("LANG", "zh_CN.UTF-8")
            ]),
            Some(Language::English)
        );
        assert_eq!(
            given(&[("LC_MESSAGES", "zh_TW.UTF-8"), ("LANG", "en_US.UTF-8")]),
            Some(Language::Chinese)
        );
        assert_eq!(given(&[("LANG", "en_US.UTF-8")]), Some(Language::English));
    }

    #[test]
    fn chinese_is_selected_until_init_runs() {
        // Tests never call init, so the language they see does not depend on the machine.
        assert_eq!(language(), Language::Chinese);
        assert_eq!(text(Text::Plain), text_in(Language::Chinese, Text::Plain));
        assert_ne!(text(Text::Plain), text_in(Language::English, Text::Plain));
    }

    #[test]
    fn the_checker_names_each_fault_of_a_table_pair() {
        let all = ["Plain", "Saved"];
        let zh = [("Plain", "纯文字"), ("Saved", "已保存到 {path}")];
        let en = [("Plain", "Plain"), ("Saved", "Saved to {file}")];
        assert_eq!(
            table_faults(&all, &zh, &en),
            ["\"Saved\" fills [\"path\"] in Chinese and [\"file\"] in English"]
        );

        // A row out of order makes the pair misread from there on, so the order is named first.
        let en = [("Saved", "已保存到 {path}"), ("Plain", "Plain")];
        assert_eq!(
            table_faults(&all, &zh, &en),
            [
                "the English table does not list every text once, in the order of Text::ALL",
                "\"Plain\" fills [] in Chinese and [\"path\"] in English",
                "\"Plain\" still reads 已保存到 {path} in English",
                "\"Saved\" fills [\"path\"] in Chinese and [] in English",
            ]
        );

        let en = [("Plain", ""), ("Saved", "Saved to {path}")];
        assert_eq!(
            table_faults(&all, &zh, &en),
            ["\"Plain\" has an empty wording"]
        );
        let en = [("Plain", "Plain"), ("Saved", "已保存到 {path}")];
        assert_eq!(
            table_faults(&all, &zh, &en),
            ["\"Saved\" still reads 已保存到 {path} in English"]
        );
    }
}
