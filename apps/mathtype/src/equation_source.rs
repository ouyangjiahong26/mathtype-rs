//! What the LaTeX source says about its display equations, before pandoc sees it.
//!
//! pandoc drops `\tag`, drops `\label` inside math, and turns `\eqref` into a hyperlink to a
//! bookmark it never writes. The numbering stage needs those facts, so this module reads them
//! from the flattened source, in document order, and leaves a text marker where a reference
//! points at an equation.

use mt_docx_layout::{EquationSpec, reference_marker};

/// Reads the display equations of `source`, in document order.
pub fn scan(source: &str) -> Vec<EquationSpec> {
    let mut equations = Vec::new();
    let mut index = 0;
    while index < source.len() {
        if source.as_bytes()[index] == b'%' && !escaped(source, index) {
            index = after_comment(source, index);
            continue;
        }
        if let Some(end) = side_part_end(source, index) {
            index = end;
            continue;
        }
        if source[index..].starts_with("\\begin{") && !escaped(source, index) {
            let name_start = index + "\\begin{".len();
            if let Some(close) = source[name_start..].find('}') {
                let name = &source[name_start..name_start + close];
                let end_marker = format!("\\end{{{name}}}");
                if name == "math" || opaque_environment(name) {
                    if let Some(relative) = source[index..].find(&end_marker) {
                        index = index + relative + end_marker.len();
                        continue;
                    }
                }
                let Some(numbered) = classify(name) else {
                    // An environment the numbering does not know may still hold equations, a
                    // figure or a minipage for instance: step inside instead of skipping it.
                    index = name_start + close + 1;
                    continue;
                };
                if let Some(relative) = source[index..].find(&end_marker) {
                    let body_start = name_start + close + 1;
                    let body_end = index + relative;
                    equations.push(spec_of(numbered, &source[body_start..body_end]));
                    index = body_end + end_marker.len();
                    continue;
                }
            }
        }
        if source[index..].starts_with("\\[") && !escaped(source, index) {
            if let Some(relative) = source[index + 2..].find("\\]") {
                let body_end = index + 2 + relative;
                equations.push(spec_of(false, &source[index + 2..body_end]));
                index = body_end + 2;
                continue;
            }
        }
        if source[index..].starts_with("$$") && !escaped(source, index) {
            if let Some(relative) = source[index + 2..].find("$$") {
                let body_end = index + 2 + relative;
                equations.push(spec_of(false, &source[index + 2..body_end]));
                index = body_end + 2;
                continue;
            }
        }
        if source[index..].starts_with("\\(") && !escaped(source, index) {
            if let Some(relative) = source[index + 2..].find("\\)") {
                index = index + 2 + relative + 2;
                continue;
            }
        }
        if source.as_bytes()[index] == b'$' && !escaped(source, index) {
            index = after_inline_math(source, index);
            continue;
        }
        index += source[index..].chars().next().map_or(1, char::len_utf8);
    }
    equations
}

/// Rewrites `\eqref` and `\ref` that point at a numbered equation into the layout's marker.
pub fn rewrite_references(source: &str, equations: &[EquationSpec]) -> String {
    let referenced: Vec<&str> = equations
        .iter()
        .filter(|spec| spec.numbered || spec.tag.is_some())
        .filter_map(|spec| spec.label.as_deref())
        .collect();
    if referenced.is_empty() {
        return source.to_owned();
    }
    let mut out = String::with_capacity(source.len());
    let mut copied = 0;
    let mut index = 0;
    while index < source.len() {
        if source.as_bytes()[index] == b'%' && !escaped(source, index) {
            index = after_comment(source, index);
            continue;
        }
        if let Some(end) = side_part_end(source, index) {
            index = end;
            continue;
        }
        if let Some(end) = math_end(source, index) {
            index = end;
            continue;
        }
        let command = ["\\eqref", "\\ref"]
            .into_iter()
            .find(|command| source[index..].starts_with(command) && !escaped(source, index));
        if let Some(command) = command {
            let after = index + command.len();
            if let Some((label, end)) = braced_argument(source, after)
                && referenced.contains(&label.as_str())
            {
                out.push_str(&source[copied..index]);
                out.push_str(&reference_marker(&label));
                index = end;
                copied = end;
                continue;
            }
        }
        index += source[index..].chars().next().map_or(1, char::len_utf8);
    }
    out.push_str(&source[copied..]);
    out
}

/// Whether `at` names a byte a backslash escapes.
fn escaped(text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    let mut backslashes = 0;
    let mut index = at;
    while index > 0 && bytes[index - 1] == b'\\' {
        backslashes += 1;
        index -= 1;
    }
    backslashes % 2 == 1
}

/// The byte just past the comment that starts at `at`.
fn after_comment(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |end| at + end)
}

/// The byte just past the inline math that starts at `at`'s `$`.
fn after_inline_math(text: &str, at: usize) -> usize {
    let mut index = at + 1;
    while index < text.len() {
        if text.as_bytes()[index] == b'$' && !escaped(text, index) {
            return index + 1;
        }
        index += text[index..].chars().next().map_or(1, char::len_utf8);
    }
    text.len()
}

/// Whether a display environment takes an automatic number.
fn classify(name: &str) -> Option<bool> {
    match name {
        "equation" | "align" | "gather" | "multline" | "eqnarray" | "flalign" | "alignat"
        | "xalignat" | "xxalignat" => Some(true),
        "equation*" | "align*" | "gather*" | "multline*" | "eqnarray*" | "flalign*"
        | "alignat*" | "displaymath" => Some(false),
        _ => None,
    }
}

/// The description of one display equation body.
fn spec_of(numbered: bool, body: &str) -> EquationSpec {
    let body = without_comments(body);
    EquationSpec {
        numbered,
        tag: braced_command(&body, "\\tag").map(|(argument, _)| argument),
        label: braced_command(&body, "\\label").map(|(argument, _)| argument),
    }
}

/// A copy of `text` with every unescaped `%` comment removed through its line end.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        if text.as_bytes()[index] == b'%' && !escaped(text, index) {
            index = after_comment(text, index);
            continue;
        }
        let character = text[index..].chars().next().unwrap_or_default();
        out.push(character);
        index += character.len_utf8();
    }
    out
}

/// The byte past the math or opaque environment that starts at `at`, when there is one.
///
/// References inside math cannot become Word fields: the marker would be typeset as formula
/// content. Verbatim-like environments are read as text by LaTeX and may hold literal
/// `\begin{equation}` that is not a formula.
fn math_end(text: &str, at: usize) -> Option<usize> {
    if text[at..].starts_with("\\[") && !escaped(text, at) {
        return text[at + 2..]
            .find("\\]")
            .map(|relative| at + 2 + relative + 2);
    }
    if text[at..].starts_with("$$") && !escaped(text, at) {
        return text[at + 2..]
            .find("$$")
            .map(|relative| at + 2 + relative + 2);
    }
    if text[at..].starts_with("\\(") && !escaped(text, at) {
        return text[at + 2..]
            .find("\\)")
            .map(|relative| at + 2 + relative + 2);
    }
    if text.as_bytes()[at] == b'$' && !escaped(text, at) {
        return Some(after_inline_math(text, at));
    }
    if text[at..].starts_with("\\begin{") && !escaped(text, at) {
        let name_start = at + "\\begin{".len();
        let close = text[name_start..].find('}')?;
        let name = &text[name_start..name_start + close];
        if classify(name).is_some() || name == "math" || opaque_environment(name) {
            let end_marker = format!("\\end{{{name}}}");
            return text[at..]
                .find(&end_marker)
                .map(|relative| at + relative + end_marker.len());
        }
    }
    None
}

/// An environment whose body LaTeX reads verbatim, so equation-like text inside it is literal.
fn opaque_environment(name: &str) -> bool {
    matches!(
        name,
        "verbatim" | "Verbatim" | "lstlisting" | "minted" | "comment" | "alltt"
    )
}

/// The byte past a command whose argument pandoc writes outside the main part.
///
/// Footnotes live in their own part, so neither their equations nor their references line up
/// with the body the layout rebuilds.
fn side_part_end(text: &str, at: usize) -> Option<usize> {
    for command in ["\\footnote", "\\footnotetext", "\\thanks", "\\marginpar"] {
        if text[at..].starts_with(command) && !escaped(text, at) {
            let mut after = at + command.len();
            let trimmed = text[after..].trim_start();
            if let Some(rest) = trimmed.strip_prefix('[') {
                if let Some(close) = rest.find(']') {
                    after += text[after..].len() - trimmed.len() + close + 2;
                }
            }
            if text[after..].trim_start().starts_with('{') {
                return braced_argument(text, after).map(|(_, end)| end);
            }
        }
    }
    None
}

/// The first argument of `command` in `text`, with the byte just past its closing brace.
fn braced_command(text: &str, command: &str) -> Option<(String, usize)> {
    let mut from = 0;
    while let Some(relative) = text[from..].find(command) {
        let at = from + relative;
        if escaped(text, at) {
            from = at + command.len();
            continue;
        }
        let after = at + command.len();
        if text[after..].starts_with('*') {
            // `\tag*` drops the parentheses. A literal without them needs a separate shape in
            // the equation description; it stays out of scope, documented as unsupported.
            return None;
        }
        return braced_argument(text, after);
    }
    None
}

/// A `{...}` argument starting at or after `at`, with the byte just past its closing brace.
fn braced_argument(text: &str, at: usize) -> Option<(String, usize)> {
    let open = at + text[at..].find('{')?;
    if !text[at..open].trim().is_empty() {
        return None;
    }
    let mut depth = 0;
    for (offset, character) in text[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    let end = open + offset;
                    return Some((text[open + 1..end].to_owned(), end + 1));
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(spec: &EquationSpec) -> bool {
        spec.numbered
    }

    #[test]
    fn display_environments_are_numbered_or_not_as_latex_says() {
        let source = "text\n\
                      \\begin{equation} a \\end{equation}\n\
                      \\begin{equation*} b \\end{equation*}\n\
                      \\[ c \\]\n\
                      $$ d $$\n\
                      \\begin{displaymath} e \\end{displaymath}\n\
                      \\begin{align} f \\end{align}\n\
                      \\begin{align*} g \\end{align*}\n";
        let equations = scan(source);
        let flags: Vec<_> = equations.iter().map(numbered).collect();
        assert_eq!(flags, [true, false, false, false, false, true, false]);
    }

    #[test]
    fn tags_and_labels_are_read_from_the_equation_body() {
        let source = "\\begin{equation}\na = b \\label{eq:one} \\tag{5}\n\\end{equation}\n\
                      \\begin{equation*}\nc = d \\label{eq:star}\n\\end{equation*}";
        let equations = scan(source);
        assert_eq!(equations[0].tag.as_deref(), Some("5"));
        assert_eq!(equations[0].label.as_deref(), Some("eq:one"));
        assert_eq!(equations[1].tag, None);
        assert_eq!(equations[1].label.as_deref(), Some("eq:star"));
    }

    #[test]
    fn commented_and_escaped_markup_is_not_an_equation() {
        let source = "a \\\\[2pt] b\n\
                      % \\begin{equation} hidden \\end{equation}\n\
                      50\\% \\[ real \\]\n";
        let equations = scan(source);
        assert_eq!(equations.len(), 1, "{equations:?}");
        assert!(!equations[0].numbered);
    }

    #[test]
    fn equations_inside_other_environments_are_still_seen() {
        let source = "\\begin{figure}\\begin{equation}\\label{eq:in} a \\end{equation}\\end{figure}\
                      \\begin{equation} b \\end{equation}";
        let equations = scan(source);
        assert_eq!(equations.len(), 2, "{equations:?}");
        assert_eq!(equations[0].label.as_deref(), Some("eq:in"));
        assert!(equations[0].numbered && equations[1].numbered);
    }

    #[test]
    fn nested_environments_end_at_their_own_marker() {
        let source = "\\begin{equation}\\begin{split}a &= b\\end{split}\\end{equation}\
                      \\begin{equation}c\\end{equation}";
        let equations = scan(source);
        assert_eq!(equations.len(), 2);
        assert!(equations[0].numbered && equations[1].numbered);
    }

    #[test]
    fn references_to_equations_become_markers_and_other_references_stay() {
        let source = "见 \\eqref{eq:one} 与 \\ref{sec:two}，还有 \\ref{eq:one}。";
        let equations = scan("\\begin{equation}a\\label{eq:one}\\end{equation}");
        let rewritten = rewrite_references(source, &equations);
        assert_eq!(
            rewritten,
            format!(
                "见 {} 与 \\ref{{sec:two}}，还有 {}。",
                reference_marker("eq:one"),
                reference_marker("eq:one")
            )
        );
    }

    #[test]
    fn a_reference_to_an_unnumbered_equation_stays_a_latex_reference() {
        let source = "见 \\eqref{eq:star}。";
        let equations = scan("\\begin{equation*}a\\label{eq:star}\\end{equation*}");
        let rewritten = rewrite_references(source, &equations);
        assert_eq!(rewritten, source);
    }
}

#[cfg(test)]
mod regression_tests {
    use super::*;

    #[test]
    fn inline_math_is_not_a_display_equation() {
        let source = "text \\begin{math}x\\end{math} then \\begin{equation} a \\end{equation}";
        let equations = scan(source);
        assert_eq!(equations.len(), 1, "{equations:?}");
        assert!(equations[0].numbered);
    }

    #[test]
    fn footnotes_hold_neither_equations_nor_rewritable_references() {
        let source = "\\footnote{\\begin{equation} f \\end{equation} 见 \\eqref{eq:one}}\
                      \\begin{equation}\\label{eq:one} a \\end{equation} 见 \\eqref{eq:one}。";
        let equations = scan(source);
        assert_eq!(equations.len(), 1, "{equations:?}");
        assert_eq!(equations[0].label.as_deref(), Some("eq:one"));
        let rewritten = rewrite_references(source, &equations);
        assert!(
            rewritten.contains("\\footnote{"),
            "the footnote stays: {rewritten}"
        );
        assert!(
            rewritten.contains("\\eqref{eq:one}}"),
            "the reference inside the footnote is left to pandoc: {rewritten}"
        );
        assert!(
            rewritten.contains(&reference_marker("eq:one")),
            "the body reference is rewritten: {rewritten}"
        );
    }

    #[test]
    fn comments_do_not_supply_a_tag_or_label() {
        let source = "\\begin{equation}\na % \\label{old} \\tag{7}\n\\label{new}\n\\end{equation}";
        let equations = scan(source);
        assert_eq!(equations.len(), 1);
        assert_eq!(equations[0].tag, None);
        assert_eq!(equations[0].label.as_deref(), Some("new"));
    }
}

#[cfg(test)]
mod side_part_tests {
    use super::*;

    #[test]
    fn optional_arguments_and_thanks_are_skipped_with_their_group() {
        let source = "\\footnote[1]{\\begin{equation} f \\end{equation}}\
                      \\footnotetext[2]{见 \\eqref{eq:one}}\
                      \\thanks{\\begin{equation} t \\end{equation}}\
                      \\begin{equation}\\label{eq:one} a \\end{equation}";
        let equations = scan(source);
        assert_eq!(equations.len(), 1, "{equations:?}");
        assert_eq!(equations[0].label.as_deref(), Some("eq:one"));
        let rewritten = rewrite_references(source, &equations);
        assert!(
            !rewritten.contains(&reference_marker("eq:one")),
            "there is no body reference to rewrite: {rewritten}"
        );
        assert!(
            rewritten.contains("\\eqref{eq:one}"),
            "the footnote reference is left to pandoc: {rewritten}"
        );
    }
}

#[cfg(test)]
mod math_scope_tests {
    use super::*;

    #[test]
    fn references_inside_math_stay_latex() {
        let source = "$x=\\eqref{eq:one}$ 与 \\eqref{eq:one}";
        let equations = scan("\\begin{equation}\\label{eq:one} a \\end{equation}");
        let rewritten = rewrite_references(source, &equations);
        assert!(
            rewritten.contains("$x=\\eqref{eq:one}$"),
            "the math keeps its reference: {rewritten}"
        );
        assert!(
            rewritten.contains(&reference_marker("eq:one")),
            "the text reference is rewritten: {rewritten}"
        );
    }

    #[test]
    fn verbatim_environments_do_not_hold_real_equations() {
        let source = "\\begin{verbatim}\\begin{equation} x \\end{equation}\\end{verbatim}\
                      \\begin{equation} y \\end{equation}";
        let equations = scan(source);
        assert_eq!(equations.len(), 1, "{equations:?}");
        assert!(equations[0].numbered);
    }
}
