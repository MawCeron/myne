// SPDX-License-Identifier: GPL-3.0-or-later
//! Syntax colouring hooks of the text widget. Myne has no highlighting yet: `tokens` finds nothing.
//! A groff/mom tokenizer goes here, as a new `Syntax` variant.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Plain,
}

/// The kinds of coloured span; the widget indexes its palette with them.
#[allow(dead_code)] // built by the tokenizer once there is one
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Comment,
    String,
    Number,
    Key,
    Heading,
    Punct,
}

/// What a tokenizer carries from one line to the next.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State;

/// The coloured spans of one line, in order and without overlap; the rest is plain text.
pub fn tokens(_syntax: Syntax, _state: &mut State, _line: &str) -> Vec<(Range<usize>, Kind)> {
    Vec::new()
}
