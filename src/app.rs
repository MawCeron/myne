// SPDX-License-Identifier: GPL-3.0-or-later
//! The window: a toolbar over the text of the document, its PDF preview, the log and the status line.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::futures::channel::mpsc;
use iced::keyboard::{self, Key as KeyPress, Modifiers};
use iced::theme::Mode;
use iced::widget::pane_grid::{self, PaneGrid};
use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Center, Element, Fill, Subscription, Task};

use crate::code_view::document::Position;
use crate::code_view::{self, Document, Editor};
use crate::compiler::{self, CompileError, CompileRequest, Diagnostic, Job, Outcome, Severity};
use crate::config::Config;
use crate::editor;
use crate::i18n::{self, Key, Lang};
use crate::log::{self, Log};
use crate::preferences;
use crate::preview::{self, Preview};
use crate::theme::{self, Palette};

const BAR_HEIGHT: f32 = 32.0;
const STATUS_HEIGHT: f32 = 24.0;

pub struct App {
    path: Option<PathBuf>,
    editor: Editor,
    dirty: bool,
    status: String,
    /// The status is a failure, and shows as one.
    status_error: bool,
    panes: pane_grid::State<Pane>,
    mode: Mode,
    config: Config,
    preview: Preview,
    log: Log,
    screen: Screen,
    /// The compile command's program is installed.
    compiler_found: bool,
    /// The compilation in progress, to cancel it when a newer one starts.
    job: Option<Arc<Job>>,
    /// Counts compilations: what an older one still says is ignored.
    run: u64,
    /// Compile as soon as the document is on disk (the Compile button pressed on unsaved text).
    compile_after_save: bool,
    /// Scroll offset and size of the text area, `(x, y, width, height)`.
    viewport: (f32, f32, f32, f32),
    /// Where the divider is (0..1 of the editor's side) and how wide the window is: together they
    /// say how wide the preview is, without waiting for it to tell.
    ratio: f32,
    window_width: f32,
}

#[derive(Debug, Clone, Copy)]
enum Pane {
    Editor,
    Preview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Document,
    Preferences,
}

/// What a compilation reports while it runs, from its own thread.
#[derive(Debug, Clone)]
pub enum Event {
    Diagnostic(Diagnostic),
    /// Behind an `Arc` because the error is not `Clone`, and messages must be.
    Done(Arc<Result<Outcome, CompileError>>),
}

#[derive(Debug, Clone)]
pub enum Message {
    Edit(code_view::Action),
    Scrolled { x: f32, y: f32, width: f32, height: f32 },
    ThemeChanged(Mode),
    Open,
    Opened(Option<PathBuf>),
    Loaded(PathBuf, Result<String, String>),
    Save,
    SaveAs,
    SavePicked(Option<PathBuf>),
    Saved(Result<(), String>),
    Compile,
    /// An event of compilation number `run`.
    Compiling(u64, Event),
    Preview(preview::Message),
    Log(log::Message),
    ToggleLog,
    ShowPreferences,
    Preferences(preferences::Message),
    Resized(pane_grid::ResizeEvent),
    Window(f32),
}

impl App {
    pub fn new(path: Option<PathBuf>) -> (Self, Task<Message>) {
        let (config, config_error) = Config::load();
        let compiler_found = compiler::find_program(&config.command).is_some();
        let config_error = config_error.map(|e| format!("{e:#}"));
        let app = Self {
            path: None,
            editor: Editor::new(Document::new()),
            dirty: false,
            status_error: config_error.is_some(),
            status: config_error.unwrap_or_default(),
            panes: pane_grid::State::with_configuration(pane_grid::Configuration::Split {
                axis: pane_grid::Axis::Vertical,
                ratio: 0.5,
                a: Box::new(pane_grid::Configuration::Pane(Pane::Editor)),
                b: Box::new(pane_grid::Configuration::Pane(Pane::Preview)),
            }),
            mode: Mode::None,
            config,
            preview: Preview::new(),
            log: Log::new(),
            screen: Screen::Document,
            compiler_found,
            job: None,
            run: 0,
            compile_after_save: false,
            viewport: (0.0, 0.0, 0.0, 0.0),
            ratio: 0.5,
            window_width: 0.0,
        };
        let open = path.map_or_else(Task::none, |p| Task::done(Message::Opened(Some(p))));
        let size = iced::window::oldest().and_then(iced::window::size).map(|s| Message::Window(s.width));
        (app, Task::batch([open, size, iced::system::theme().map(Message::ThemeChanged)]))
    }

    pub fn title(&self) -> String {
        let name = self
            .path
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(|| i18n::t(Key::Untitled).to_owned(), |n| n.to_string_lossy().into_owned());
        format!("{}{name} - Myne", if self.dirty { "• " } else { "" })
    }

    pub fn theme(&self) -> iced::Theme {
        theme::theme(self.mode)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::system::theme_changes().map(Message::ThemeChanged),
            iced::window::resize_events().map(|(_, size)| Message::Window(size.width)),
            keyboard::listen().filter_map(|event| match event {
                keyboard::Event::KeyPressed { key, modifiers, .. } => shortcut(key, modifiers),
                _ => None,
            }),
        ])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Edit(action) => {
                let steps = self.editor.undo_steps();
                let restores = matches!(action, code_view::Action::Undo | code_view::Action::Redo);
                self.dirty |= action.is_edit();
                self.editor.perform(action);
                // undo and redo leave the text different from what was saved, unless they did nothing
                self.dirty |= restores && self.editor.undo_steps() != steps;
                return self.follow_cursor();
            }
            Message::Scrolled { x, y, width, height } => self.viewport = (x, y, width, height),
            Message::ThemeChanged(mode) => self.mode = mode,
            Message::Open => return Task::perform(pick_open(), Message::Opened),
            Message::Opened(None) => {}
            Message::Opened(Some(path)) => {
                return Task::perform(
                    async move {
                        let read = std::fs::read_to_string(&path).map_err(|e| match e.kind() {
                            // a PDF or an image: the text of the error would only be Rust's own
                            std::io::ErrorKind::InvalidData => i18n::t(Key::NotText).to_owned(),
                            _ => e.to_string(),
                        });
                        (path, read)
                    },
                    |(path, read)| Message::Loaded(path, read),
                );
            }
            Message::Loaded(path, Ok(text)) => {
                self.editor = Editor::new(Document::from_text(&text));
                self.path = Some(path);
                self.dirty = false;
                self.say(String::new(), false);
                return iced::widget::operation::scroll_to(
                    editor::scroll_id(),
                    scrollable::AbsoluteOffset { x: Some(0.0), y: Some(0.0) },
                );
            }
            Message::Loaded(path, Err(error)) => {
                let text = i18n::fill(
                    Key::CouldNotRead,
                    &[("path", &path.display().to_string()), ("error", &error)],
                );
                self.say(text, true);
            }
            Message::Save => match self.path.clone() {
                Some(path) => return self.save_to(path),
                None => return self.update(Message::SaveAs),
            },
            Message::SaveAs => {
                let name = self
                    .path
                    .as_deref()
                    .and_then(Path::file_name)
                    .map_or_else(|| "document.mom".into(), |n| n.to_string_lossy().into_owned());
                return Task::perform(pick_save(name), Message::SavePicked);
            }
            Message::SavePicked(None) => {}
            Message::SavePicked(Some(path)) => return self.save_to(path),
            Message::Saved(Ok(())) => {
                if std::mem::take(&mut self.compile_after_save) || self.config.compile_on_save {
                    return self.compile();
                }
            }
            Message::Saved(Err(error)) => {
                // The text did not reach the disk: it is still unsaved.
                self.dirty = true;
                self.compile_after_save = false;
                self.say(error, true);
            }
            Message::Compile if !self.compiler_found => {}
            Message::Compile if self.path.is_some() && !self.dirty => return self.compile(),
            Message::Compile => {
                self.compile_after_save = true;
                return self.update(Message::Save);
            }
            Message::Compiling(run, _) if run != self.run => {}
            Message::Compiling(_, Event::Diagnostic(diagnostic)) => self.log.push(diagnostic),
            Message::Compiling(_, Event::Done(done)) => {
                self.job = None;
                return self.finish_compilation(&done);
            }
            Message::Preview(message) => return self.preview.update(message).map(Message::Preview),
            Message::Log(log::Message::Clear) => self.log.clear(),
            Message::Log(log::Message::Jump(line)) => {
                let at = Position::new(line.saturating_sub(1) as usize, 0);
                let click = code_view::Action::Click { at, extend: false, upstream: false };
                return self.update(Message::Edit(click));
            }
            Message::Resized(event) => {
                self.ratio = event.ratio.clamp(0.2, 0.8);
                self.panes.resize(event.split, self.ratio);
                return self.fit_preview();
            }
            Message::Window(width) => {
                self.window_width = width;
                return self.fit_preview();
            }
            Message::ToggleLog => self.log.set_visible(!self.log.is_visible()),
            Message::ShowPreferences => self.screen = Screen::Preferences,
            Message::Preferences(preferences::Message::Back) => self.screen = Screen::Document,
            Message::Preferences(change) => self.change_preferences(change),
        }
        Task::none()
    }

    /// Tells the preview how wide its pane is (the panes are one pixel apart).
    fn fit_preview(&mut self) -> Task<Message> {
        let width = (self.window_width - 1.0) * (1.0 - self.ratio);
        self.preview.update(preview::Message::ViewWidth(width)).map(Message::Preview)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let p = Palette::of(self.mode);
        match self.screen {
            Screen::Preferences => preferences::view(&self.config, &p).map(Message::Preferences),
            Screen::Document => column![self.document_view(&p), self.status_bar(&p)].into(),
        }
    }

    fn document_view(&self, p: &Palette) -> Element<'_, Message> {
        let p = *p;
        let mut page = column![self.toolbar(&p)];
        if !self.compiler_found {
            let program = shlex::split(&self.config.command).and_then(|a| a.into_iter().next()).unwrap_or_default();
            let notice = i18n::fill(Key::CompilerNotFound, &[("program", &program)]);
            page = page.push(container(text(notice).size(13).color(p.error)).padding([6, 12]).width(Fill).style(theme::bar(p)));
        }
        let panes = PaneGrid::new(&self.panes, |_, pane, _| {
            pane_grid::Content::new(match pane {
                Pane::Editor => editor::view(&self.editor, &p, true, true),
                Pane::Preview => self.preview.view(&p).map(Message::Preview),
            })
        })
        .spacing(1)
        .on_resize(8, Message::Resized)
        .style(move |_| pane_grid::Style {
            hovered_region: pane_grid::Highlight { background: p.hover.into(), border: iced::Border::default() },
            picked_split: pane_grid::Line { color: p.dim, width: 2.0 },
            hovered_split: pane_grid::Line { color: p.dim, width: 2.0 },
        });
        // the one-pixel gap between the panes shows this background: it is the divider
        let border = p.border;
        page = page.push(
            container(panes)
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style { background: Some(border.into()), ..Default::default() }),
        );
        if self.log.is_visible() {
            page = page.push(self.log.view(&p).map(Message::Log));
        }
        page.height(Fill).into()
    }

    fn toolbar(&self, p: &Palette) -> Element<'_, Message> {
        let p = *p;
        let icon = |name: &'static [u8], key: Key, message: Option<Message>| theme::icon(p, name, i18n::t(key), message);
        use theme::action;
        let bar = row![
            icon(action!("open"), Key::Open, Some(Message::Open)),
            icon(action!("save"), Key::Save, Some(Message::Save)),
            Space::new().width(Fill),
            icon(action!("compile"), Key::Compile, self.compiler_found.then_some(Message::Compile)),
            icon(action!("log"), Key::Log, Some(Message::ToggleLog)),
            theme::separator(p),
            icon(action!("preferences"), Key::Preferences, Some(Message::ShowPreferences)),
        ]
        .spacing(2)
        .align_y(Center);
        container(bar).height(BAR_HEIGHT).center_y(BAR_HEIGHT).width(Fill).style(theme::bar(p)).into()
    }

    fn status_bar(&self, p: &Palette) -> Element<'_, Message> {
        let p = *p;
        let zoom = |label: String, message: preview::Message| {
            button(text(label).size(13)).padding([0, 6]).on_press(Message::Preview(message)).style(theme::link(p))
        };
        let (line, column) = self.cursor_position();
        let bar = row![
            text(&self.status).size(13).color(if self.status_error { p.error } else { p.dim }),
            Space::new().width(Fill),
            text(format!("Ln {line}, Col {column}")).size(13).color(p.dim),
            theme::separator(p),
            zoom("−".into(), preview::Message::ZoomOut),
            zoom(format!("{}%", self.preview.zoom_percent()), preview::Message::ZoomFit),
            zoom("+".into(), preview::Message::ZoomIn),
        ]
        .spacing(10)
        .align_y(Center)
        .padding([0, 12]);
        container(bar).height(STATUS_HEIGHT).center_y(STATUS_HEIGHT).width(Fill).style(theme::bar(p)).into()
    }

    /// The cursor's line and column as a person counts them, from 1; the column counts characters.
    fn cursor_position(&self) -> (usize, usize) {
        use unicode_segmentation::UnicodeSegmentation;
        let at = self.editor.cursor();
        let before = self.editor.document().line(at.line).map_or("", |l| &l[..at.col]);
        (at.line + 1, before.graphemes(true).count() + 1)
    }

    fn say(&mut self, text: String, error: bool) {
        self.status = text;
        self.status_error = error;
    }

    /// Scrolls so the cursor is on screen, in both directions.
    fn follow_cursor(&self) -> Task<Message> {
        let (x, y, _width, height) = self.viewport;
        // lines wrap, so sideways only matters to come back to the left edge
        let x = (x != 0.0).then_some(0.0);
        let y = editor::follow_target(self.editor.cursor_row(), y, height);
        if x.is_none() && y.is_none() {
            return Task::none();
        }
        iced::widget::operation::scroll_to(editor::scroll_id(), scrollable::AbsoluteOffset { x, y })
    }

    /// Applies a change from the preferences screen and saves the config.
    fn change_preferences(&mut self, change: preferences::Message) {
        preferences::apply(&mut self.config, change);
        i18n::set(Lang::configured(&self.config.language));
        self.compiler_found = compiler::find_program(&self.config.command).is_some();
        self.say(String::new(), false);
        if let Err(error) = self.config.save() {
            let text = i18n::fill(Key::PrefsNotSaved, &[("error", &format!("{error:#}"))]);
            self.say(text, true);
        }
    }

    fn compile(&mut self) -> Task<Message> {
        let Some(source) = self.path.clone() else { return Task::none() };
        if let Some(previous) = self.job.take() {
            previous.cancel();
            self.log.note(Severity::Info, i18n::t(Key::Cancelled).to_owned());
        }
        self.run += 1;
        let run = self.run;
        let job = Arc::new(Job::new());
        self.job = Some(job.clone());

        let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let title = i18n::fill(Key::Compiling, &[("name", &name)]);
        self.log.begin(title.clone(), name);
        self.say(title, false);

        // pdfmom runs on a thread of its own and reports each line as it comes.
        let request = CompileRequest { source, options: self.config.compile_options() };
        let (events, stream) = mpsc::unbounded();
        std::thread::spawn(move || {
            let result = compiler::run(&request, &job, |d| {
                let _ = events.unbounded_send(Event::Diagnostic(d.clone()));
            });
            let _ = events.unbounded_send(Event::Done(Arc::new(result)));
        });
        Task::run(stream, move |event| Message::Compiling(run, event))
    }

    fn finish_compilation(&mut self, result: &Result<Outcome, CompileError>) -> Task<Message> {
        let report = match result {
            Ok(Outcome::Finished(report)) => report,
            Ok(Outcome::Cancelled) => return Task::none(),
            Err(error) => {
                self.say(error.to_string(), true);
                self.log.note(Severity::Error, self.status.clone());
                self.log.set_visible(self.log.is_visible() || self.config.show_log_on_error);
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
            return self.preview.load(report.pdf.clone()).map(Message::Preview);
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
        if self.config.show_log_on_error {
            self.log.set_visible(true);
        }
        Task::none()
    }

    fn save_to(&mut self, path: PathBuf) -> Task<Message> {
        // The whole text is written, so the document counts as clean from here; a failure
        // puts the mark back.
        let mut bytes = Vec::new();
        let _ = self.editor.document().write_to(&mut bytes);
        self.path = Some(path.clone());
        self.dirty = false;
        self.say(String::new(), false);
        Task::perform(
            async move { write_atomic(&path, &bytes).map_err(|e| (path, e)) },
            |result| {
                Message::Saved(result.map_err(|(path, error)| {
                    i18n::fill(
                        Key::CouldNotWrite,
                        &[("path", &path.display().to_string()), ("error", &error.to_string())],
                    )
                }))
            },
        )
    }
}

/// The message a key combination stands for, if any.
fn shortcut(key: KeyPress, modifiers: Modifiers) -> Option<Message> {
    use keyboard::key::Named;
    if let KeyPress::Named(Named::F5) = key {
        return Some(Message::Compile);
    }
    let KeyPress::Character(c) = key else { return None };
    if !modifiers.command() {
        return None;
    }
    let shift = modifiers.shift();
    match (c.to_lowercase().as_str(), shift) {
        ("o", false) => Some(Message::Open),
        ("s", false) => Some(Message::Save),
        ("s", true) => Some(Message::SaveAs),
        ("l", true) => Some(Message::ToggleLog),
        (",", false) => Some(Message::ShowPreferences),
        ("+" | "=", _) => Some(Message::Preview(preview::Message::ZoomIn)),
        ("-", _) => Some(Message::Preview(preview::Message::ZoomOut)),
        ("0", false) => Some(Message::Preview(preview::Message::ZoomFit)),
        _ => None,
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

async fn pick_open() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("mom", &["mom"])
        .add_filter("groff", &["ms", "me", "mm", "man", "roff", "tmac"])
        .add_filter(i18n::t(Key::PlainText), &["txt"])
        .add_filter(i18n::t(Key::AllFiles), &["*"])
        .pick_file()
        .await.map(|f| f.path().to_path_buf())
}

async fn pick_save(name: String) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new().set_file_name(name).save_file().await.map(|f| f.path().to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(c: &str, modifiers: Modifiers) -> Option<Message> {
        shortcut(KeyPress::Character(c.into()), modifiers)
    }

    #[test]
    fn shortcuts_map_to_their_messages() {
        assert!(matches!(press("o", Modifiers::CTRL), Some(Message::Open)));
        assert!(matches!(press("s", Modifiers::CTRL), Some(Message::Save)));
        assert!(matches!(press("S", Modifiers::CTRL | Modifiers::SHIFT), Some(Message::SaveAs)));
        assert!(matches!(press("L", Modifiers::CTRL | Modifiers::SHIFT), Some(Message::ToggleLog)));
        assert!(matches!(press(",", Modifiers::CTRL), Some(Message::ShowPreferences)));
        assert!(matches!(press("=", Modifiers::CTRL), Some(Message::Preview(preview::Message::ZoomIn))));
        assert!(matches!(
            shortcut(KeyPress::Named(keyboard::key::Named::F5), Modifiers::empty()),
            Some(Message::Compile)
        ));
    }

    #[test]
    fn a_plain_letter_is_typing_and_not_a_shortcut() {
        assert!(press("s", Modifiers::empty()).is_none());
        assert!(press("o", Modifiers::SHIFT).is_none());
        assert!(press("q", Modifiers::CTRL).is_none());
    }
}
