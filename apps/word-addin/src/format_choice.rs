//! The choices the format dialog returns, and the rules that normalize them.
//!
//! The Win32 dialog reads control positions and text; everything that decides what those values
//! mean lives here, so the rules can run without a host.

/// Which objects a format run covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatScope {
    /// Only the objects inside the selection.
    Selection,
    /// Every equation object of the document.
    Document,
}

/// Where the baseline preferences come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatSource {
    /// A built-in style preset, or a preset file.
    Preset,
    /// The formula on the clipboard.
    Clipboard,
    /// The editor's `new-equation.ini`.
    NewEquation,
}

/// What the dialog returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatChoice {
    /// The objects to format.
    pub scope: FormatScope,
    /// Where the preferences come from.
    pub source: FormatSource,
    /// The preset id, display name or file path; `None` for the other sources.
    pub preset: Option<String>,
}

/// Normalize the dialog's positions and text into a choice.
///
/// Scope position 0 is the selection, anything else the document. Source position 1 is the
/// clipboard, 2 the new-equation preferences, anything else a style preset. A preset that is
/// blank after trimming falls back to the first built-in, `default`. The preset is ignored for the
/// other sources, so the caller never passes a preset and a source to the batch operation
/// together.
pub fn format_choice(scope_index: i32, source_index: i32, preset: &str) -> FormatChoice {
    let scope = if scope_index == 0 {
        FormatScope::Selection
    } else {
        FormatScope::Document
    };
    let source = match source_index {
        1 => FormatSource::Clipboard,
        2 => FormatSource::NewEquation,
        _ => FormatSource::Preset,
    };
    let preset = if source == FormatSource::Preset {
        let trimmed = preset.trim().trim_matches('"').trim();
        Some(if trimmed.is_empty() {
            "default".to_owned()
        } else {
            trimmed.to_owned()
        })
    } else {
        None
    };
    FormatChoice {
        scope,
        source,
        preset,
    }
}

#[cfg(test)]
mod tests {
    use super::{FormatChoice, FormatScope, FormatSource, format_choice};

    #[test]
    fn the_default_dialog_positions_are_the_document_and_the_default_preset() {
        assert_eq!(
            format_choice(1, 0, "default"),
            FormatChoice {
                scope: FormatScope::Document,
                source: FormatSource::Preset,
                preset: Some("default".to_owned()),
            }
        );
        assert_eq!(
            format_choice(0, 1, "ignored"),
            FormatChoice {
                scope: FormatScope::Selection,
                source: FormatSource::Clipboard,
                preset: None,
            }
        );
        assert_eq!(
            format_choice(0, 2, "Default.ini"),
            FormatChoice {
                scope: FormatScope::Selection,
                source: FormatSource::NewEquation,
                preset: None,
            }
        );
    }

    #[test]
    fn a_blank_preset_falls_back_to_the_first_builtin() {
        let choice = format_choice(1, 0, "   ");
        assert_eq!(choice.preset.as_deref(), Some("default"));
        let choice = format_choice(1, 0, "  \"Default.ini\"  ");
        assert_eq!(choice.preset.as_deref(), Some("Default.ini"));
    }
}
