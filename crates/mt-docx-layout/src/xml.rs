//! A minimal range-preserving scan of WordprocessingML fragments.
//!
//! The layout rewrites a generated document in place: it needs the byte range of every element
//! so it can replace a paragraph's properties or a run's character properties without rebuilding
//! the content around them. This module turns one fragment into a tree of ranges; the caller
//! collects `(range, replacement)` edits and [`apply_edits`] splices them from the end, so no
//! earlier edit moves a later range.

use std::ops::Range;

use quick_xml::Reader;
use quick_xml::events::Event;

/// One element of a fragment, with the ranges of its markup.
#[derive(Clone, Debug)]
pub struct Element {
    /// The namespace prefix, `w` or `m` for example, empty when there is none.
    pub prefix: String,
    /// The local name, without the namespace prefix.
    pub name: String,
    /// The whole element, from `<` to the end of its closing tag (or its `/>`).
    pub range: Range<usize>,
    /// Just past the start tag's `>`.
    pub open_end: usize,
    /// Where the end tag starts; equal to [`Element::open_end`] for an empty element.
    pub close_start: usize,
    /// Whether the element was written `<name/>`.
    pub empty: bool,
    /// Direct children, in document order.
    pub children: Vec<Element>,
}

impl Element {
    /// The element's markup.
    pub fn slice<'a>(&self, xml: &'a str) -> &'a str {
        &xml[self.range.clone()]
    }

    /// The first direct child with this local name.
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.name == name)
    }

    /// The direct children with this local name.
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children.iter().filter(move |child| child.name == name)
    }

    /// The concatenated character data of every `w:t` descendant, entities resolved. Formula
    /// text (`m:t`) is not included, matching `mt_docx::Paragraph::text`.
    pub fn text(&self, xml: &str) -> String {
        let mut out = String::new();
        self.collect_text(xml, &mut out);
        out
    }

    fn collect_text(&self, xml: &str, out: &mut String) {
        if self.prefix == "w" && self.name == "t" {
            let raw = &xml[self.open_end..self.close_start];
            match quick_xml::escape::unescape(raw) {
                Ok(text) => out.push_str(&text),
                Err(_) => out.push_str(raw),
            }
            return;
        }
        for child in &self.children {
            child.collect_text(xml, out);
        }
    }

    /// Every descendant with this prefix and local name, in document order.
    pub fn descendants<'a>(&'a self, prefix: &'a str, name: &'a str, out: &mut Vec<&'a Element>) {
        for child in &self.children {
            if child.prefix == prefix && child.name == name {
                out.push(child);
            }
            child.descendants(prefix, name, out);
        }
    }
}

/// Parses a single-rooted fragment into a range tree.
pub fn parse(xml: &str) -> Result<Element, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;
    loop {
        let start = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|error| error.to_string())?;
        match event {
            Event::Start(tag) => {
                let (prefix, name) = split_tag(&tag);
                stack.push(Element {
                    prefix,
                    name,
                    range: start..start,
                    open_end: reader.buffer_position() as usize,
                    close_start: start,
                    empty: false,
                    children: Vec::new(),
                });
            }
            Event::Empty(tag) => {
                let end = reader.buffer_position() as usize;
                let (prefix, name) = split_tag(&tag);
                let element = Element {
                    prefix,
                    name,
                    range: start..end,
                    open_end: end,
                    close_start: end,
                    empty: true,
                    children: Vec::new(),
                };
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(element);
                } else if root.is_none() {
                    root = Some(element);
                } else {
                    return Err("the fragment has more than one root".to_owned());
                }
            }
            Event::End(_) => {
                let end = reader.buffer_position() as usize;
                let Some(mut element) = stack.pop() else {
                    return Err("an end tag has no matching start".to_owned());
                };
                element.close_start = start;
                element.range.end = end;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(element);
                } else if root.is_none() {
                    root = Some(element);
                } else {
                    return Err("the fragment has more than one root".to_owned());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    root.ok_or_else(|| "the fragment is empty".to_owned())
}

fn split_tag(tag: &quick_xml::events::BytesStart<'_>) -> (String, String) {
    let raw = tag.name().as_ref().to_owned();
    match raw.split_once(':') {
        Some((prefix, name)) => (prefix.to_owned(), name.to_owned()),
        None => (String::new(), raw),
    }
}

/// Applies replacements, which must not overlap, from the end so earlier ranges stay valid.
pub fn apply_edits(xml: &str, edits: Vec<(Range<usize>, String)>) -> String {
    let mut edits = edits;
    edits.sort_by_key(|(range, _)| range.start);
    for pair in edits.windows(2) {
        assert!(
            pair[0].0.end <= pair[1].0.start,
            "overlapping edits: {:?} and {:?}",
            pair[0].0,
            pair[1].0
        );
    }
    let mut out = xml.to_owned();
    for (range, replacement) in edits.into_iter().rev() {
        out.replace_range(range, &replacement);
    }
    out
}

/// Rewrites a self-closing element as an open and close pair with `inner` between them.
///
/// Inserting at an empty element's offset would put markup after its `/>`; this turns
/// `<w:p/>` into `<w:p>{inner}</w:p>` instead, keeping any attributes.
pub fn expand_empty(xml: &str, element: &Element, inner: &str) -> String {
    let open = element.slice(xml);
    let Some(without) = open.strip_suffix("/>") else {
        return open.to_owned();
    };
    let name_start = usize::from(without.starts_with('<'));
    let name_end = without[name_start..]
        .find(|character: char| character.is_whitespace())
        .map(|offset| name_start + offset)
        .unwrap_or(without.len());
    let name = &without[name_start..name_end];
    format!("{without}>{inner}</{name}>")
}

/// Escapes a value for a double-quoted XML attribute.
pub fn escape_attribute(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
    out
}

/// Escapes character data for an XML text node.
pub fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_cover_each_element() {
        let xml = "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>";
        let root = parse(xml).expect("a paragraph");
        assert_eq!(root.name, "p");
        assert_eq!(root.slice(xml), xml);
        let run = root.child("r").expect("a run");
        assert_eq!(run.slice(xml), "<w:r><w:t>x</w:t></w:r>");
        assert_eq!(run.text(xml), "x");
        let jc = root
            .child("pPr")
            .and_then(|properties| properties.child("jc"))
            .expect("alignment");
        assert_eq!(jc.slice(xml), "<w:jc w:val=\"center\"/>");
        assert!(jc.empty);
    }

    #[test]
    fn text_entities_are_resolved() {
        let xml = "<w:p><w:r><w:t>a &amp; b</w:t></w:r></w:p>";
        let root = parse(xml).expect("a paragraph");
        assert_eq!(root.text(xml), "a & b");
    }

    #[test]
    fn edits_apply_from_the_end() {
        let xml = "<a><b/><c/></a>";
        let root = parse(xml).expect("an element");
        let b = root.child("b").expect("b");
        let c = root.child("c").expect("c");
        let out = apply_edits(
            xml,
            vec![
                (b.range.clone(), "<B/>".to_owned()),
                (c.range.clone(), "<C/>".to_owned()),
            ],
        );
        assert_eq!(out, "<a><B/><C/></a>");
    }
}

#[test]
fn an_empty_text_element_has_no_content() {
    let xml = "<w:p><w:t/></w:p>";
    let root = parse(xml).expect("a paragraph");
    let text = root.child("t").expect("an empty text element");
    assert_eq!(text.text(xml), "");
}
