//! Bookmark ranges in `word/document.xml`.
//!
//! A host marks a selection with a bookmark and saves the document; this module pairs the
//! bookmark's `w:bookmarkStart` and `w:bookmarkEnd` by `w:id` and returns the bytes between them.
//! Scanner rules: attributes may be in any order and use either quote; a name that appears more
//! than once is refused; a bookmark whose start carries `w:colFirst` or `w:colLast` (a table
//! column range) is refused, because the byte range of such a bookmark covers the whole table.

use std::ops::Range;

use crate::i18n::{Text, t};

/// The content range of the bookmark `name`.
///
/// The range runs from the end of the start tag to the start of the matching end tag, so the
/// bookmark's own markup is not part of it. A missing, duplicated or unpaired bookmark is an
/// error: the caller asked for a selection and must not fall back to the whole document.
pub fn content_range(xml: &str, name: &str) -> Result<Range<usize>, String> {
    let mut starts: Vec<(usize, usize, String)> = Vec::new();
    let mut ends: Vec<(String, usize)> = Vec::new();
    let mut at = 0;
    while let Some(offset) = xml[at..].find('<') {
        let start = at + offset;
        let Some(end) = tag_end(xml, start) else {
            break;
        };
        let tag = &xml[start + 1..end];
        let (local, attributes) = split_tag(tag);
        if local == "bookmarkStart" {
            if attribute(attributes, "name") == Some(name) {
                let id = attribute(attributes, "id")
                    .ok_or_else(|| t!(Text::BookmarkNoId, name = name))?;
                if attribute(attributes, "colFirst").is_some()
                    || attribute(attributes, "colLast").is_some()
                {
                    return Err(t!(Text::BookmarkColumnSelection).into());
                }
                starts.push((start, end + 1, id.to_owned()));
            }
        } else if local == "bookmarkEnd" {
            if let Some(id) = attribute(attributes, "id") {
                ends.push((id.to_owned(), start));
            }
        }
        at = end + 1;
    }

    match starts.as_slice() {
        [] => Err(t!(Text::BookmarkMissing, name = name)),
        [(_, content_start, id)] => {
            let mut matching = ends
                .iter()
                .filter(|(end_id, end)| end_id == id && *end >= *content_start);
            let Some((_, content_end)) = matching.next() else {
                return Err(t!(Text::BookmarkNoEnd, name = name));
            };
            if matching.next().is_some() {
                return Err(t!(Text::BookmarkEndNotUnique, name = name));
            }
            Ok(*content_start..*content_end)
        }
        _ => Err(t!(Text::BookmarkNotUnique, name = name)),
    }
}

/// The name of the bookmark the batch-convert selection uses, if it is there.
pub fn batch_scope_range(xml: &str) -> Option<Range<usize>> {
    content_range(xml, BATCH_SCOPE_BOOKMARK).ok()
}

/// The bookmark the batch-convert command places around a selection.
pub const BATCH_SCOPE_BOOKMARK: &str = "MTRSBatchScope";

/// The index of the `>` closing the tag that starts at `start`, ignoring `>` inside quotes.
///
/// A comment is skipped whole: its `>` is the last byte of the comment marker.
fn tag_end(xml: &str, start: usize) -> Option<usize> {
    if xml[start..].starts_with("<!--") {
        return xml[start..].find("-->").map(|offset| start + offset + 2);
    }
    let mut quote = None;
    for (index, byte) in xml.bytes().enumerate().skip(start + 1) {
        match quote {
            Some(open) if byte == open => quote = None,
            Some(_) => {}
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if byte == b'>' => return Some(index),
            None => {}
        }
    }
    None
}

/// The element's local name and its attribute text.
fn split_tag(tag: &str) -> (&str, &str) {
    let tag = tag.trim_end_matches('/');
    let name_end = tag
        .find(|character: char| character.is_ascii_whitespace())
        .unwrap_or(tag.len());
    let name = &tag[..name_end];
    let local = name.rsplit(':').next().unwrap_or(name);
    (local, tag[name_end..].trim_start())
}

/// The value of the attribute whose local name is `name`.
fn attribute<'a>(attributes: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = attributes;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return None;
        }
        let name_end = rest
            .find(|character: char| character.is_ascii_whitespace() || character == '=')
            .unwrap_or(rest.len());
        let attribute_name = &rest[..name_end];
        let local = attribute_name.rsplit(':').next().unwrap_or(attribute_name);
        rest = &rest[name_end..];
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            let value = &after[quote.len_utf8()..];
            let end = value.find(quote)?;
            if local == name {
                return Some(&value[..end]);
            }
            rest = &value[end + quote.len_utf8()..];
        } else {
            // A valueless attribute; the next word is another attribute.
            if local == name {
                return Some("");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::content_range;

    fn document(body: &str) -> String {
        format!("<w:document><w:body><w:p>{body}</w:p></w:body></w:document>")
    }

    #[test]
    fn a_bookmark_returns_the_bytes_between_its_markers() {
        let xml = document(
            "<w:r><w:t>前</w:t></w:r>\
             <w:bookmarkStart w:id=\"7\" w:name=\"选\"/>\
             <w:r><w:t>中</w:t></w:r>\
             <w:bookmarkEnd w:id=\"7\"/>\
             <w:r><w:t>后</w:t></w:r>",
        );
        let range = content_range(&xml, "选").expect("the bookmark pairs");
        assert_eq!(&xml[range], "<w:r><w:t>中</w:t></w:r>");
    }

    #[test]
    fn attributes_may_use_either_quote_and_any_order() {
        let xml = document(
            "<w:bookmarkStart w:name='选' w:id='9'/>\
             <w:r><w:t>中</w:t></w:r>\
             <w:bookmarkEnd w:id='9'/>",
        );
        let range = content_range(&xml, "选").expect("the bookmark pairs");
        assert_eq!(&xml[range], "<w:r><w:t>中</w:t></w:r>");
    }

    #[test]
    fn a_nested_bookmark_does_not_cut_the_outer_range() {
        let xml = document(
            "<w:bookmarkStart w:id=\"1\" w:name=\"外\"/>\
             <w:r><w:t>甲</w:t></w:r>\
             <w:bookmarkStart w:id=\"2\" w:name=\"内\"/>\
             <w:r><w:t>乙</w:t></w:r>\
             <w:bookmarkEnd w:id=\"2\"/>\
             <w:r><w:t>丙</w:t></w:r>\
             <w:bookmarkEnd w:id=\"1\"/>",
        );
        let outer = content_range(&xml, "外").expect("the outer bookmark pairs");
        assert!(xml[outer.clone()].contains("甲"));
        assert!(xml[outer.clone()].contains("乙"));
        assert!(xml[outer].contains("丙"));
        let inner = content_range(&xml, "内").expect("the inner bookmark pairs");
        assert_eq!(&xml[inner], "<w:r><w:t>乙</w:t></w:r>");
    }

    #[test]
    fn a_duplicate_name_is_refused() {
        let xml = document(
            "<w:bookmarkStart w:id=\"1\" w:name=\"选\"/><w:bookmarkEnd w:id=\"1\"/>\
             <w:bookmarkStart w:id=\"2\" w:name=\"选\"/><w:bookmarkEnd w:id=\"2\"/>",
        );
        let error = content_range(&xml, "选").expect_err("the name is not unique");
        assert!(error.contains("多处"), "{error}");
    }

    #[test]
    fn a_missing_end_or_start_is_refused() {
        let no_end = document("<w:bookmarkStart w:id=\"1\" w:name=\"选\"/><w:r><w:t>x</w:t></w:r>");
        assert!(content_range(&no_end, "选").is_err());
        let no_start = document("<w:bookmarkEnd w:id=\"1\"/>");
        assert!(content_range(&no_start, "选").is_err());
    }

    #[test]
    fn a_table_column_bookmark_is_refused() {
        let xml = document(
            "<w:bookmarkStart w:id=\"1\" w:name=\"选\" w:colFirst=\"0\" w:colLast=\"0\"/>\
             <w:r><w:t>x</w:t></w:r><w:bookmarkEnd w:id=\"1\"/>",
        );
        let error = content_range(&xml, "选").expect_err("a column range is not supported");
        assert!(error.contains("表格列"), "{error}");
    }

    #[test]
    fn a_self_closing_start_pairs_with_its_end() {
        let xml = document(
            "<w:bookmarkStart w:id=\"1\" w:name=\"选\"/>\
             <w:r><w:t>x</w:t></w:r>\
             <w:bookmarkEnd w:id=\"1\"/>",
        );
        let range = content_range(&xml, "选").expect("the bookmark pairs");
        assert_eq!(&xml[range], "<w:r><w:t>x</w:t></w:r>");
    }

    #[test]
    fn offsets_are_bytes_not_characters() {
        let xml = document(
            "<w:r><w:t>中文</w:t></w:r>\
             <w:bookmarkStart w:id=\"1\" w:name=\"选\"/>\
             <w:r><w:t>α</w:t></w:r>\
             <w:bookmarkEnd w:id=\"1\"/>",
        );
        let range = content_range(&xml, "选").expect("the bookmark pairs");
        assert_eq!(&xml[range], "<w:r><w:t>α</w:t></w:r>");
    }

    #[test]
    fn the_batch_scope_uses_the_shared_bookmark() {
        let xml = document(
            "<w:bookmarkStart w:id=\"1\" w:name=\"MTRSBatchScope\"/>\
             <w:r><w:t>x</w:t></w:r>\
             <w:bookmarkEnd w:id=\"1\"/>",
        );
        let range = super::batch_scope_range(&xml).expect("the batch bookmark pairs");
        assert_eq!(&xml[range], "<w:r><w:t>x</w:t></w:r>");
    }

    #[test]
    fn text_that_looks_like_a_marker_is_not_one() {
        let xml = document(
            "<w:r><w:t>w:name=\"选\"</w:t></w:r>\
             <w:bookmarkStart w:id=\"1\" w:name=\"选\"/>\
             <w:r><w:t>真</w:t></w:r>\
             <w:bookmarkEnd w:id=\"1\"/>",
        );
        let range = content_range(&xml, "选").expect("the bookmark pairs");
        assert_eq!(&xml[range], "<w:r><w:t>真</w:t></w:r>");
    }
}
