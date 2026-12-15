//! The text area. The widget draws the rows near the viewport only, so memory follows the window and not
//! the file. Around it: the document, the editor state (cursor, selection, undo and redo), wrapping and
//! syntax highlighting.
// Copied from michi-editor. Part of it (highlighting, the context menu, search helpers) is not used by Myne yet,
// and some helpers are used by the tests alone.
#![allow(dead_code)]

pub mod document;
pub mod editor;
pub mod highlight;
pub mod history;
pub mod widget;
pub mod width;
pub mod wrap;

pub use document::Document;
pub use editor::{Action, Editor};
pub use widget::{CodeView, Style};
