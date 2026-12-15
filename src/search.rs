// SPDX-License-Identifier: GPL-3.0-or-later
//! Finding text in a document: every place a query appears, ignoring case, on one line.

use crate::code_view::Document;
use crate::code_view::document::Position;

/// Where a match starts and ends.
pub type Span = (Position, Position);

/// Byte ranges of `query` in `line`, ignoring case. When lowercasing would change the length of
/// the line (a few letters do), the line is searched as it is.
fn in_line(line: &str, query: &str) -> Vec<(usize, usize)> {
    let lower = line.to_lowercase();
    let (hay, needle) = if lower.len() == line.len() { (lower.as_str(), query.to_lowercase()) } else { (line, query.to_owned()) };
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(i) = hay[from..].find(&needle) {
        let start = from + i;
        found.push((start, start + needle.len()));
        from = start + needle.len().max(1);
    }
    found
}

/// Every match in the document, in order. An empty query matches nothing.
pub fn find_all(doc: &Document, query: &str) -> Vec<Span> {
    if query.is_empty() {
        return Vec::new();
    }
    (0..doc.line_count())
        .flat_map(|n| {
            let line = doc.line(n).unwrap_or("");
            in_line(line, query).into_iter().map(move |(a, b)| (Position::new(n, a), Position::new(n, b)))
        })
        .collect()
}

/// The match to go to from `from`: the first starting after it (`inclusive`: at or after it), or
/// before it when going back, wrapping around the document.
pub fn pick(matches: &[Span], from: Position, forward: bool, inclusive: bool) -> Option<usize> {
    let key = |p: Position| (p.line, p.col);
    if forward {
        matches
            .iter()
            .position(|m| if inclusive { key(m.0) >= key(from) } else { key(m.0) > key(from) })
            .or(if matches.is_empty() { None } else { Some(0) })
    } else {
        matches.iter().rposition(|m| key(m.0) < key(from)).or(matches.len().checked_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_ignore_case_and_come_in_order() {
        let doc = Document::from_text("Mom macros\nthe MOM package\nnothing");
        let all = find_all(&doc, "mom");
        assert_eq!(all, vec![(Position::new(0, 0), Position::new(0, 3)), (Position::new(1, 4), Position::new(1, 7))]);
        assert!(find_all(&doc, "").is_empty());
        assert!(find_all(&doc, "absent").is_empty());
    }

    #[test]
    fn next_and_previous_wrap_around() {
        let doc = Document::from_text("a\nb a\nc a");
        let all = find_all(&doc, "a");
        assert_eq!(all.len(), 3);
        assert_eq!(pick(&all, Position::new(1, 2), true, false), Some(2));
        assert_eq!(pick(&all, Position::new(2, 2), true, false), Some(0));
        assert_eq!(pick(&all, Position::new(1, 2), true, true), Some(1));
        assert_eq!(pick(&all, Position::new(0, 0), false, false), Some(2));
        assert_eq!(pick(&all, Position::new(1, 2), false, false), Some(0));
        assert_eq!(pick(&[], Position::new(0, 0), true, false), None);
    }

    #[test]
    fn offsets_are_bytes_so_accents_before_a_match_do_not_shift_it() {
        let doc = Document::from_text("café mom");
        assert_eq!(find_all(&doc, "mom"), vec![(Position::new(0, 6), Position::new(0, 9))]);
    }
}
