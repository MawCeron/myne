// SPDX-License-Identifier: GPL-3.0-or-later
//! One open document: its text, its PDF, its log and what its last compilation said.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use iced::futures::channel::mpsc;
use iced::widget::scrollable;
use unicode_segmentation::UnicodeSegmentation;

use crate::app::Message;
use crate::code_view::{Document, Editor};
use crate::compiler::{self, CompileError, CompileRequest, Diagnostic, Job, Outcome, Severity};
use crate::config::Config;
use crate::editor;
use crate::i18n::{self, Key};
use crate::log::Log;
use crate::preview::Preview;

/// What a compilation reports while it runs, from its own thread.
#[derive(Debug, Clone)]
pub enum Event {
    Diagnostic(Diagnostic),
    /// Behind an `Arc` because the error is not `Clone`, and messages must be.
    Done(Arc<Result<Outcome, CompileError>>),
}

pub struct Doc {
    /// Never reused: the answers of a compilation, a save or a drawing find their document by it.
    pub id: u64,
    pub path: Option<PathBuf>,
    pub editor: Editor,
    pub dirty: bool,
    pub status: String,
    /// The status is a failure, and shows as one.
    pub status_error: bool,
    pub preview: Preview,
    pub log: Log,
    /// The compilation in progress, to cancel it when a newer one starts.
    pub job: Option<Arc<Job>>,
    /// Counts compilations: what an older one still says is ignored.
    pub run: u64,
    /// Compile as soon as the document is on disk (the Compile button pressed on unsaved text).
    pub compile_after_save: bool,
    /// Scroll offset and size of the text area, `(x, y, width, height)`.
    pub viewport: (f32, f32, f32, f32),
}

impl Doc {
    pub fn new(id: u64, path: Option<PathBuf>, text: &str) -> Self {
        Self {
            id,
            path,
            editor: Editor::new(if text.is_empty() { Document::new() } else { Document::from_text(text) }),
            dirty: false,
            status: String::new(),
            status_error: false,
            preview: Preview::new(),
            log: Log::new(),
            job: None,
            run: 0,
            compile_after_save: false,
            viewport: (0.0, 0.0, 0.0, 0.0),
        }
    }

    /// An empty document that was never saved or touched.
    pub fn is_blank(&self) -> bool {
        self.path.is_none() && !self.dirty && self.editor.document().line_count() <= 1
    }

    pub fn name(&self) -> String {
        self.path
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(|| i18n::t(Key::Untitled).to_owned(), |n| n.to_string_lossy().into_owned())
    }

    pub fn say(&mut self, text: String, error: bool) {
        self.status = text;
        self.status_error = error;
    }

    /// The cursor's line and column as a person counts them, from 1; the column counts characters.
    pub fn cursor_position(&self) -> (usize, usize) {
        let at = self.editor.cursor();
        let before = self.editor.document().line(at.line).map_or("", |l| &l[..at.col]);
        (at.line + 1, before.graphemes(true).count() + 1)
    }

    /// The sideways scroll that keeps the cursor on screen: when lines wrap it only comes back to the left
    /// edge; when they do not, it follows the cursor along its line.
    fn follow_x(&self, wrap: bool) -> Option<f32> {
        let (x, _y, width, _height) = self.viewport;
        if wrap {
            return (x != 0.0).then_some(0.0);
        }
        let at = self.editor.cursor();
        let before = self.editor.document().line(at.line).map_or(0, |l| crate::code_view::width::columns(&l[..at.col]));
        // the width of a column as the widget measured it, which is not exactly 0.6 em
        let column = match self.editor.column() {
            c if c > 0.0 => c,
            _ => editor::CHAR_WIDTH,
        };
        let left = crate::code_view::widget::text_left(true, self.editor.document().line_count(), column);
        editor::follow_x(left + before as f32 * column, column, x, width)
    }

    /// Scrolls so the cursor is on screen, in both directions.
    pub fn follow_cursor(&self, wrap: bool) -> Task<Message> {
        let (_x, y, _width, height) = self.viewport;
        let y = editor::follow_target(self.editor.cursor_row(), y, height);
        self.scroll_to_cursor(self.follow_x(wrap), y)
    }

    /// Like `follow_cursor`, but a row that is out of sight goes to the middle of the view.
    pub fn center_cursor(&self, wrap: bool) -> Task<Message> {
        let (_x, y, _width, height) = self.viewport;
        let y = editor::center_target(self.editor.cursor_row(), y, height);
        self.scroll_to_cursor(self.follow_x(wrap), y)
    }

    fn scroll_to_cursor(&self, x: Option<f32>, y: Option<f32>) -> Task<Message> {
        if x.is_none() && y.is_none() {
            return Task::none();
        }
        iced::widget::operation::scroll_to(editor::scroll_id(), scrollable::AbsoluteOffset { x, y })
    }

    pub fn compile(&mut self, config: &Config) -> Task<Message> {
        let Some(source) = self.path.clone() else { return Task::none() };
        if let Some(previous) = self.job.take() {
            previous.cancel();
            self.log.note(Severity::Info, i18n::t(Key::Cancelled).to_owned());
        }
        self.run += 1;
        let (id, run) = (self.id, self.run);
        let job = Arc::new(Job::new());
        self.job = Some(job.clone());

        let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let title = i18n::fill(Key::Compiling, &[("name", &name)]);
        self.log.begin(title.clone(), name);
        self.say(title, false);

        // pdfmom runs on a thread of its own and reports each line as it comes.
        let request = CompileRequest { source, options: config.compile_options() };
        let (events, stream) = mpsc::unbounded();
        std::thread::spawn(move || {
            let result = compiler::run(&request, &job, |d| {
                let _ = events.unbounded_send(Event::Diagnostic(d.clone()));
            });
            let _ = events.unbounded_send(Event::Done(Arc::new(result)));
        });
        Task::run(stream, move |event| Message::Compiling(id, run, event))
    }

    pub fn finish_compilation(&mut self, config: &Config, result: &Result<Outcome, CompileError>) -> Task<Message> {
        let report = match result {
            Ok(Outcome::Finished(report)) => report,
            Ok(Outcome::Cancelled) => return Task::none(),
            Err(error) => {
                self.say(error.to_string(), true);
                self.preview.set_stale(true);
                self.log.note(Severity::Error, self.status.clone());
                self.log.set_visible(self.log.is_visible() || config.show_log_on_error);
                return Task::none();
            }
        };
        let counts = i18n::fill(
            Key::Counts,
            &[("errors", &i18n::errors(report.errors)), ("warnings", &i18n::warnings(report.warnings))],
        );
        if report.success {
            let seconds = format!("{:.1}", report.elapsed.as_secs_f64());
            let text = format!("{}; {counts}", i18n::fill(Key::CompiledIn, &[("seconds", &seconds)]));
            self.say(text, false);
            // the PDF is there, but groff had complaints: the log says which
            if report.errors > 0 && config.show_log_on_error {
                self.log.set_visible(true);
            }
            let id = self.id;
            return self.preview.load(report.pdf.clone()).map(move |m| Message::Preview(id, m));
        }
        let text = match report.exit_status {
            None => i18n::fill(Key::Signal, &[("counts", &counts)]),
            Some(code) if code != 0 => {
                i18n::fill(Key::ExitCode, &[("counts", &counts), ("code", &code.to_string())])
            }
            _ if report.errors > 0 => format!("{counts}; {}", i18n::t(Key::FailedKept)),
            _ => i18n::fill(Key::NoPdf, &[("counts", &counts)]),
        };
        self.say(text, true);
        self.preview.set_stale(true);
        if config.show_log_on_error {
            self.log.set_visible(true);
        }
        Task::none()
    }

    pub fn save_to(&mut self, path: PathBuf) -> Task<Message> {
        // The whole text is written, so the document counts as clean from here; a failure
        // puts the mark back.
        let mut bytes = Vec::new();
        let _ = self.editor.document().write_to(&mut bytes);
        self.path = Some(path.clone());
        self.dirty = false;
        self.say(String::new(), false);
        let id = self.id;
        Task::perform(
            async move { write_atomic(&path, &bytes).map_err(|e| (path, e)) },
            move |result| {
                Message::Saved(
                    id,
                    result.map_err(|(path, error)| {
                        i18n::fill(
                            Key::CouldNotWrite,
                            &[("path", &path.display().to_string()), ("error", &error.to_string())],
                        )
                    }),
                )
            },
        )
    }
}

/// Writes `bytes` to `path` through a temporary file and a rename, so a crash never leaves the
/// document half-written.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".myne-tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}
