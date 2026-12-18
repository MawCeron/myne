// SPDX-License-Identifier: GPL-3.0-or-later
//! The compilation log: what pdfmom said, one row per message, with the latest at the bottom.

use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Element, Fill};

use crate::compiler::{Diagnostic, Severity};
use crate::i18n::{self, Key};
use crate::theme::{self, Palette};

#[derive(Debug, Clone)]
pub enum Message {
    Clear,
    /// Put the whole log on the clipboard, as text.
    Copy,
    /// Go to this line (1-based) of the document.
    Jump(u32),
}

enum Entry {
    /// Starts the section of a compilation.
    Header(String),
    Diagnostic(Diagnostic),
    /// A message from Myne itself, not from groff.
    Note(Severity, String),
}

pub struct Log {
    entries: Vec<Entry>,
    visible: bool,
    /// File name of the document being compiled: only the rows about it can jump to a line.
    source: String,
    /// Number of the last copy while its mark is shown; 0 when there is none.
    copied: u32,
    copies: u32,
}

impl Log {
    pub fn new() -> Self {
        Self { entries: Vec::new(), visible: false, source: String::new(), copied: 0, copies: 0 }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Shows the mark of a copy; returns the number that takes it away.
    pub fn mark_copied(&mut self) -> u32 {
        self.copies += 1;
        self.copied = self.copies;
        self.copied
    }

    pub fn unmark_copied(&mut self, number: u32) {
        if self.copied == number {
            self.copied = 0;
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Starts the section of a new compilation of the file `source`.
    pub fn begin(&mut self, title: String, source: String) {
        self.entries.push(Entry::Header(title));
        self.source = source;
    }

    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.entries.push(Entry::Diagnostic(diagnostic));
    }

    pub fn note(&mut self, severity: Severity, text: String) {
        self.entries.push(Entry::Note(severity, text));
    }

    /// The log as plain text, one message per line with where it came from, to paste it elsewhere.
    pub fn as_text(&self) -> String {
        let mut out = String::new();
        for entry in &self.entries {
            match entry {
                Entry::Header(title) => out.push_str(&format!("== {title}\n")),
                Entry::Note(_, message) => out.push_str(&format!("{message}\n")),
                Entry::Diagnostic(d) => {
                    let place = location(d);
                    if place.is_empty() {
                        out.push_str(&format!("{}\n", d.message));
                    } else {
                        out.push_str(&format!("{} [{place}]\n", d.message));
                    }
                }
            }
        }
        out
    }

    pub fn view(&self, p: &Palette) -> Element<'_, Message> {
        let p = *p;
        let mut rows = column![].spacing(2).padding([0, 8]);
        if self.entries.is_empty() {
            rows = rows.push(container(text(i18n::t(Key::PressToCompile)).size(13).color(p.dim)).padding([8, 0]));
        }
        for entry in &self.entries {
            rows = rows.push(match entry {
                Entry::Header(title) => Element::from(container(text(title.as_str()).size(13)).padding([6, 0])),
                Entry::Note(severity, message) => line(&p, *severity, message, None, None),
                Entry::Diagnostic(d) => {
                    let jump = d.line.filter(|_| self.is_about_the_document(d));
                    line(&p, d.severity, &d.message, Some(location(d)), jump)
                }
            });
        }
        let top = row![
            theme::glyph(theme::action!("log"), p.dim),
            text(i18n::t(Key::Log)).size(13),
            Space::new().width(Fill),
            if self.copied > 0 {
                // a check in place of the sheets, for a moment: it was copied
                theme::icon_padded(p, theme::action!("success"), i18n::t(Key::LogCopied), Some(Message::Copy), 6.0)
            } else {
                theme::icon_padded(p, theme::action!("copy"), i18n::t(Key::CopyLog), (!self.entries.is_empty()).then_some(Message::Copy), 6.0)
            },
            theme::icon_padded(p, theme::action!("clear"), i18n::t(Key::ClearLog), Some(Message::Clear), 6.0),
        ]
        .spacing(8)
        .padding(iced::Padding { left: 12.0, right: 2.0, ..iced::Padding::ZERO })
        .height(28)
        .align_y(iced::Center);
        // the header is a bar of its own, over a body in the colour of the page
        let header = container(top).width(Fill).style(theme::bar(p));
        let body = container(
            scrollable(rows)
                .anchor_bottom()
                .direction(scrollable::Direction::Vertical(theme::rail()))
                .style(move |_, status| theme::thin(&p, status))
                .width(Fill)
                .height(Fill),
        )
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style { background: Some(p.bg.into()), ..container::Style::default() });
        column![header, body].width(Fill).height(Fill).into()
    }

    /// Messages from groff's own macro files say `file:line` of those files, not of the document.
    fn is_about_the_document(&self, d: &Diagnostic) -> bool {
        match &d.file {
            Some(file) => std::path::Path::new(file).file_name().is_some_and(|n| n == self.source.as_str()),
            None => true,
        }
    }
}

/// "troff · doc.mom:12", "gropdf · line 3", "mom".
fn location(d: &Diagnostic) -> String {
    match (&d.program, &d.file, d.line) {
        (Some(prog), Some(file), Some(line)) => format!("{prog} · {file}:{line}"),
        (None, Some(file), Some(line)) => format!("{file}:{line}"),
        (Some(prog), None, Some(line)) => {
            i18n::fill(Key::LineIn, &[("prog", prog), ("line", &line.to_string())])
        }
        (Some(prog), _, None) => prog.clone(),
        (None, Some(file), None) => file.clone(),
        (None, None, _) => String::new(),
    }
}

fn line<'a>(
    p: &Palette,
    severity: Severity,
    message: &'a str,
    location: Option<String>,
    jump: Option<u32>,
) -> Element<'a, Message> {
    // quiet tones, told apart by hue: the notices stay a light grey, the rest take the palette's amber and red
    let tone = match severity {
        Severity::Error => p.error,
        Severity::Warning => p.warning,
        Severity::Info => p.notice,
    };
    let marker = match severity {
        Severity::Info => Space::new().width(16).into(),
        _ => theme::glyph(theme::action!("dot"), tone),
    };
    let mut body = column![text(message).size(13).color(tone)];
    if let Some(location) = location.filter(|l| !l.is_empty()) {
        body = body.push(text(location).size(11).color(p.muted));
    }
    button(row![marker, body].spacing(8))
        .on_press_maybe(jump.map(Message::Jump))
        .padding([2, 0])
        .width(Fill)
        .style(button::text)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diag(prog: Option<&str>, file: Option<&str>, line: Option<u32>) -> Diagnostic {
        Diagnostic {
            severity: Severity::Warning,
            program: prog.map(Into::into),
            file: file.map(Into::into),
            line,
            message: String::new(),
        }
    }

    #[test]
    fn locations_say_who_and_where() {
        i18n::set(i18n::Lang::En);
        assert_eq!(location(&diag(Some("troff"), Some("doc.mom"), Some(12))), "troff · doc.mom:12");
        assert_eq!(location(&diag(None, Some("doc.mom"), Some(12))), "doc.mom:12");
        assert_eq!(location(&diag(Some("gropdf"), None, Some(3))), "gropdf · line 3");
        assert_eq!(location(&diag(Some("mom"), None, None)), "mom");
        assert_eq!(location(&diag(None, None, None)), "");
    }

    #[test]
    fn only_rows_about_the_document_can_jump() {
        let mut log = Log::new();
        log.begin("t".into(), "doc.mom".into());
        assert!(log.is_about_the_document(&diag(None, Some("doc.mom"), Some(1))));
        assert!(log.is_about_the_document(&diag(None, Some("/home/me/doc.mom"), Some(1))));
        assert!(!log.is_about_the_document(&diag(Some("troff"), Some("/usr/share/groff/tmac/om.tmac"), Some(1))));
        assert!(log.is_about_the_document(&diag(Some("mom"), None, Some(1))));
    }

    #[test]
    fn the_log_copies_as_one_message_per_line() {
        i18n::set(i18n::Lang::En);
        let mut log = Log::new();
        log.begin("Compiling a.mom".into(), "a.mom".into());
        log.push(Diagnostic { message: "boom".into(), severity: Severity::Error, ..diag(Some("troff"), Some("a.mom"), Some(3)) });
        log.note(Severity::Error, "done".into());
        assert_eq!(log.as_text(), "== Compiling a.mom\nboom [troff · a.mom:3]\ndone\n");
    }

    #[test]
    fn a_copy_mark_goes_away_only_when_its_own_timer_ends() {
        let mut log = Log::new();
        let first = log.mark_copied();
        let second = log.mark_copied();
        log.unmark_copied(first);
        assert!(log.copied > 0);
        log.unmark_copied(second);
        assert_eq!(log.copied, 0);
    }
}
