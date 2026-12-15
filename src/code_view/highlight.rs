//! Syntax colours for the rows near the viewport, without a pass over the document.
//!
//! The tokenizer carries a state from line to line (an open `"""` string, a Markdown fence). To
//! colour line N it needs the state at its start, so the highlighter keeps that state every `STRIDE`
//! lines (`checkpoints`): a few hundred entries for a document of tens of thousands of lines, and a
//! row is coloured by resuming from the checkpoint before it, at most `STRIDE` lines back.

use std::ops::Range;

use super::document::Document;
use crate::syntax::{self, Kind, State, Syntax};

/// Lines between two checkpoints.
pub const STRIDE: usize = 256;

/// What a row needs to be drawn coloured, and to know whether what was drawn is still right.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The tokenizer's state at the start of the line. The same text colours differently inside a
    /// fence, so this belongs in whatever identifies a cached row.
    pub start: State,
    pub spans: Vec<(Range<usize>, Kind)>,
}

pub struct Highlighter {
    syntax: Syntax,
    /// `checkpoints[k]` is the state at the start of line `k * STRIDE`.
    checkpoints: Vec<State>,
}

impl Highlighter {
    pub fn new(syntax: Syntax) -> Highlighter {
        Highlighter {
            syntax,
            checkpoints: vec![State::default()],
        }
    }

    pub fn syntax(&self) -> Syntax {
        self.syntax
    }

    pub fn set_syntax(&mut self, syntax: Syntax) {
        if syntax != self.syntax {
            self.syntax = syntax;
            self.checkpoints.truncate(1);
        }
    }

    pub fn checkpoints(&self) -> usize {
        self.checkpoints.len()
    }

    /// The rows `range` of `doc` (clamped to the lines that exist), coloured. Only the lines from the
    /// checkpoint before `range` to its end are tokenized.
    pub fn rows(&mut self, doc: &Document, range: Range<usize>) -> Vec<Row> {
        if let Some(line) = doc.take_dirty_from() {
            // a line's start state depends only on the lines above it
            self.checkpoints.truncate(line / STRIDE + 1);
        }
        let end = range.end.min(doc.line_count());
        if range.start >= end {
            return Vec::new();
        }
        let block = (range.start / STRIDE).min((doc.line_count() - 1) / STRIDE);
        while self.checkpoints.len() <= block {
            let from = (self.checkpoints.len() - 1) * STRIDE;
            let mut state = self.checkpoints[self.checkpoints.len() - 1];
            for index in from..from + STRIDE {
                syntax::tokens(self.syntax, &mut state, doc.line(index).unwrap_or(""));
            }
            self.checkpoints.push(state);
        }
        let mut state = self.checkpoints[block];
        let mut rows = Vec::with_capacity(end - range.start);
        for index in block * STRIDE..end {
            let start = state;
            let spans = syntax::tokens(self.syntax, &mut state, doc.line(index).unwrap_or(""));
            if index >= range.start {
                rows.push(Row { start, spans });
            }
        }
        rows
    }
}

// The tests of the stride and checkpoint logic needed real tokenizers (TOML, Markdown); they come back with Myne's own.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_has_no_colours() {
        let d = Document::from_text("a = 1\n# not a comment");
        let rows = Highlighter::new(Syntax::Plain).rows(&d, 0..2);
        assert!(rows.iter().all(|r| r.spans.is_empty()));
    }
}
