//! Escaping text written back into a part.

/// Appends an attribute value with the characters XML forbids escaped.
pub(crate) fn escape_into(out: &mut String, text: &str) {
    out.push_str(&quick_xml::escape::escape(text));
}
