// SPDX-License-Identifier: GPL-3.0-or-later
//! The window: a toolbar and tabs over the text of the document, its PDF preview, the log and the status line.

use std::path::PathBuf;

use iced::keyboard::{self, Key as KeyPress, Modifiers};
use iced::theme::Mode;
use iced::widget::pane_grid::{self, PaneGrid};
use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Center, Element, Fill, Length, Subscription, Task};

use crate::blocking;
use crate::code_view::document::Position;
use crate::code_view;
use crate::compiler;
use crate::config::Config;
use crate::doc::{Doc, Event};
use crate::editor;
use crate::i18n::{self, Key, Lang};
use crate::log;
use crate::preferences;
use crate::preview;
use crate::theme::{self, Palette};

const BAR_HEIGHT: f32 = 32.0;
const TAB_HEIGHT: f32 = 28.0;
const TAB_WIDTH: f32 = 170.0;
const STATUS_HEIGHT: f32 = 24.0;

pub struct App {
    /// Never empty.
    docs: Vec<Doc>,
    active: usize,
    next_id: u64,
    panes: pane_grid::State<Pane>,
    /// The panes over the log: the divider between them sets how tall the log is.
    outer: pane_grid::State<Outer>,
    mode: Mode,
    config: Config,
    screen: Screen,
    /// The compile command's program is installed.
    compiler_found: bool,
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

#[derive(Debug, Clone, Copy)]
enum Outer {
    Panes,
    Log,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Document,
    Preferences,
}

#[derive(Debug, Clone)]
pub enum Message {
    Edit(code_view::Action),
    Scrolled { x: f32, y: f32, width: f32, height: f32 },
    ThemeChanged(Mode),
    Open,
    Opened(Vec<PathBuf>),
    Loaded(PathBuf, Result<String, String>),
    NewTab,
    SwitchTab(u64),
    /// Close the tab with this id; with unsaved changes, the second time discards them.
    CloseTab(u64),
    CloseActive,
    /// Next tab (`true`) or previous.
    CycleTab(bool),
    Save,
    SaveAs,
    SavePicked(u64, Option<PathBuf>),
    Saved(u64, Result<(), String>),
    Compile,
    /// An event of compilation number `run` of the document with this id.
    Compiling(u64, u64, Event),
    /// A message of the preview of the document with this id.
    Preview(u64, preview::Message),
    /// A message for the preview of the document on screen.
    Zoom(preview::Message),
    Log(log::Message),
    ToggleLog,
    ShowPreferences,
    Preferences(preferences::Message),
    Resized(pane_grid::ResizeEvent),
    LogResized(pane_grid::ResizeEvent),
    Window(f32),
}

impl App {
    pub fn new(path: Option<PathBuf>) -> (Self, Task<Message>) {
        let (config, config_error) = Config::load();
        let compiler_found = compiler::find_program(&config.command).is_some();
        let mut first = Doc::new(0, None, "");
        if let Some(error) = config_error {
            first.say(format!("{error:#}"), true);
        }
        let app = Self {
            docs: vec![first],
            active: 0,
            next_id: 1,
            panes: pane_grid::State::with_configuration(pane_grid::Configuration::Split {
                axis: pane_grid::Axis::Vertical,
                ratio: 0.5,
                a: Box::new(pane_grid::Configuration::Pane(Pane::Editor)),
                b: Box::new(pane_grid::Configuration::Pane(Pane::Preview)),
            }),
            outer: pane_grid::State::with_configuration(pane_grid::Configuration::Split {
                axis: pane_grid::Axis::Horizontal,
                ratio: 0.7,
                a: Box::new(pane_grid::Configuration::Pane(Outer::Panes)),
                b: Box::new(pane_grid::Configuration::Pane(Outer::Log)),
            }),
            mode: Mode::None,
            config,
            screen: Screen::Document,
            compiler_found,
            ratio: 0.5,
            window_width: 0.0,
        };
        let open = path.map_or_else(Task::none, |p| Task::done(Message::Opened(vec![p])));
        let size = iced::window::oldest().and_then(iced::window::size).map(|s| Message::Window(s.width));
        (app, Task::batch([open, size, iced::system::theme().map(Message::ThemeChanged)]))
    }

    fn doc(&self) -> &Doc {
        &self.docs[self.active]
    }

    fn doc_mut(&mut self) -> &mut Doc {
        &mut self.docs[self.active]
    }

    pub fn title(&self) -> String {
        let doc = self.doc();
        format!("{}{} - Myne", if doc.dirty { "• " } else { "" }, doc.name())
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
                let doc = self.doc_mut();
                let steps = doc.editor.undo_steps();
                let restores = matches!(action, code_view::Action::Undo | code_view::Action::Redo);
                doc.dirty |= action.is_edit();
                doc.close_armed = false;
                doc.editor.perform(action);
                // undo and redo leave the text different from what was saved, unless they did nothing
                doc.dirty |= restores && doc.editor.undo_steps() != steps;
                return doc.follow_cursor();
            }
            Message::Scrolled { x, y, width, height } => self.doc_mut().viewport = (x, y, width, height),
            Message::ThemeChanged(mode) => self.mode = mode,
            Message::Open => return Task::perform(pick_open(), Message::Opened),
            Message::Opened(paths) => {
                let mut tasks = Vec::new();
                for path in paths {
                    // already open: show it, do not read it again over the edits
                    if let Some(at) = self.docs.iter().position(|d| d.path.as_ref() == Some(&path)) {
                        tasks.push(self.activate(at));
                        continue;
                    }
                    tasks.push(Task::perform(
                        blocking::run(move || {
                            let read = std::fs::read_to_string(&path).map_err(|e| match e.kind() {
                                // a PDF or an image: the text of the error would only be Rust's own
                                std::io::ErrorKind::InvalidData => i18n::t(Key::NotText).to_owned(),
                                _ => e.to_string(),
                            });
                            (path, read)
                        }),
                        |(path, read)| Message::Loaded(path, read),
                    ));
                }
                return Task::batch(tasks);
            }
            Message::Loaded(path, Ok(text)) => {
                if let Some(at) = self.docs.iter().position(|d| d.path.as_ref() == Some(&path)) {
                    return self.activate(at);
                }
                let id = self.take_id();
                let doc = Doc::new(id, Some(path), &text);
                // an untouched "Untitled" is not worth a tab of its own
                if self.doc().is_blank() {
                    self.docs[self.active] = doc;
                    return self.activate(self.active);
                }
                self.docs.push(doc);
                return self.activate(self.docs.len() - 1);
            }
            Message::Loaded(path, Err(error)) => {
                let text = i18n::fill(
                    Key::CouldNotRead,
                    &[("path", &path.display().to_string()), ("error", &error)],
                );
                self.doc_mut().say(text, true);
            }
            Message::NewTab => {
                let id = self.take_id();
                self.docs.push(Doc::new(id, None, ""));
                return self.activate(self.docs.len() - 1);
            }
            Message::SwitchTab(id) => {
                if let Some(at) = self.docs.iter().position(|d| d.id == id) {
                    return self.activate(at);
                }
            }
            Message::CycleTab(forward) => {
                let n = self.docs.len();
                return self.activate(if forward { (self.active + 1) % n } else { (self.active + n - 1) % n });
            }
            Message::CloseTab(id) => return self.close(id),
            Message::CloseActive => return self.close(self.doc().id),
            Message::Save => match self.doc().path.clone() {
                Some(path) => return self.doc_mut().save_to(path),
                None => return self.update(Message::SaveAs),
            },
            Message::SaveAs => {
                let doc = self.doc();
                let (id, name) = (doc.id, if doc.path.is_some() { doc.name() } else { "document.mom".into() });
                return Task::perform(pick_save(name), move |path| Message::SavePicked(id, path));
            }
            Message::SavePicked(_, None) => {}
            Message::SavePicked(id, Some(path)) => {
                if let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) {
                    return doc.save_to(path);
                }
            }
            Message::Saved(id, Ok(())) => {
                if let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) {
                    if std::mem::take(&mut doc.compile_after_save) || self.config.compile_on_save {
                        return doc.compile(&self.config);
                    }
                }
            }
            Message::Saved(id, Err(error)) => {
                if let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) {
                    // The text did not reach the disk: it is still unsaved.
                    doc.dirty = true;
                    doc.compile_after_save = false;
                    doc.say(error, true);
                }
            }
            Message::Compile if !self.compiler_found => {}
            Message::Compile if self.doc().path.is_some() && !self.doc().dirty => {
                return self.docs[self.active].compile(&self.config);
            }
            Message::Compile => {
                self.doc_mut().compile_after_save = true;
                return self.update(Message::Save);
            }
            Message::Compiling(id, run, event) => {
                let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) else { return Task::none() };
                if run != doc.run {
                    return Task::none();
                }
                match event {
                    Event::Diagnostic(diagnostic) => doc.log.push(diagnostic),
                    Event::Done(done) => {
                        doc.job = None;
                        return doc.finish_compilation(&self.config, &done);
                    }
                }
            }
            Message::Preview(id, message) => {
                if let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) {
                    return doc.preview.update(message).map(move |m| Message::Preview(id, m));
                }
            }
            Message::Zoom(message) => {
                let doc = self.doc_mut();
                let id = doc.id;
                return doc.preview.update(message).map(move |m| Message::Preview(id, m));
            }
            Message::Log(log::Message::Clear) => self.doc_mut().log.clear(),
            Message::Log(log::Message::Jump(line)) => {
                let at = Position::new(line.saturating_sub(1) as usize, 0);
                let click = code_view::Action::Click { at, extend: false, upstream: false };
                return self.update(Message::Edit(click));
            }
            Message::Resized(event) => {
                self.ratio = event.ratio.clamp(0.2, 0.8);
                self.panes.resize(event.split, self.ratio);
                return self.fit_previews();
            }
            Message::LogResized(event) => self.outer.resize(event.split, event.ratio.clamp(0.2, 0.9)),
            Message::Window(width) => {
                self.window_width = width;
                return self.fit_previews();
            }
            Message::ToggleLog => {
                let log = &mut self.doc_mut().log;
                log.set_visible(!log.is_visible());
            }
            Message::ShowPreferences => self.screen = Screen::Preferences,
            Message::Preferences(preferences::Message::Back) => self.screen = Screen::Document,
            Message::Preferences(change) => self.change_preferences(change),
        }
        Task::none()
    }

    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// Shows the document at `at`: the scrollables are shared by all documents, so they are put
    /// where this one left them.
    fn activate(&mut self, at: usize) -> Task<Message> {
        self.active = at;
        self.screen = Screen::Document;
        let doc = self.doc();
        let (x, y, _, _) = doc.viewport;
        Task::batch([
            iced::widget::operation::scroll_to(
                editor::scroll_id(),
                scrollable::AbsoluteOffset { x: Some(x), y: Some(y) },
            ),
            iced::widget::operation::scroll_to(
                preview::scroll_id(),
                scrollable::AbsoluteOffset { x: Some(0.0), y: Some(doc.preview.scroll_y()) },
            ),
            self.fit_previews(),
        ])
    }

    fn close(&mut self, id: u64) -> Task<Message> {
        let Some(at) = self.docs.iter().position(|d| d.id == id) else { return Task::none() };
        let doc = &mut self.docs[at];
        if doc.dirty && !doc.close_armed {
            doc.close_armed = true;
            doc.say(i18n::t(Key::UnsavedClose).to_owned(), true);
            return self.activate(at);
        }
        if let Some(job) = self.docs.remove(at).job {
            job.cancel();
        }
        if self.docs.is_empty() {
            let id = self.take_id();
            self.docs.push(Doc::new(id, None, ""));
        }
        let shown = if at < self.active { self.active - 1 } else { self.active.min(self.docs.len() - 1) };
        self.activate(shown)
    }

    /// Tells every preview how wide its pane is (the panes are one pixel apart).
    fn fit_previews(&mut self) -> Task<Message> {
        let width = (self.window_width - 1.0) * (1.0 - self.ratio);
        Task::batch(self.docs.iter_mut().map(|doc| {
            let id = doc.id;
            doc.preview.update(preview::Message::ViewWidth(width)).map(move |m| Message::Preview(id, m))
        }))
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
        let doc = self.doc();
        let mut page = column![self.toolbar(&p), self.tabs(&p)];
        if !self.compiler_found {
            let program = shlex::split(&self.config.command).and_then(|a| a.into_iter().next()).unwrap_or_default();
            let notice = i18n::fill(Key::CompilerNotFound, &[("program", &program)]);
            page = page.push(container(text(notice).size(13).color(p.error)).padding([6, 12]).width(Fill).style(theme::bar(p)));
        }
        let id = doc.id;
        let panes = PaneGrid::new(&self.panes, |_, pane, _| {
            pane_grid::Content::new(match pane {
                Pane::Editor => editor::view(&doc.editor, &p, true, true),
                Pane::Preview => doc.preview.view(&p).map(move |m| Message::Preview(id, m)),
            })
        })
        .spacing(1)
        .on_resize(8, Message::Resized)
        .style(split_style(p));
        let panes = divided(panes, p);
        if !doc.log.is_visible() {
            return page.push(panes).height(Fill).into();
        }
        // the panes and the log share the height; the divider between them moves
        let above = std::cell::Cell::new(Some(panes));
        let both = PaneGrid::new(&self.outer, |_, pane, _| {
            pane_grid::Content::new(match pane {
                Outer::Panes => above.take().unwrap_or_else(|| Space::new().into()),
                Outer::Log => doc.log.view(&p).map(Message::Log),
            })
        })
        .spacing(1)
        .on_resize(8, Message::LogResized)
        .style(split_style(p));
        page.push(divided(both, p)).height(Fill).into()
    }

    /// One flat tab per document, and a `+` to start another.
    fn tabs(&self, p: &Palette) -> Element<'_, Message> {
        let p = *p;
        let mut bar = row![].align_y(Center);
        for (at, doc) in self.docs.iter().enumerate() {
            let on = at == self.active;
            let color = if on { p.fg } else { p.dim };
            let label = format!("{}{}", if doc.dirty { "• " } else { "" }, doc.name());
            let tab = row![
                button(container(text(label).size(13).color(color).wrapping(text::Wrapping::None)).width(Fill).clip(true))
                    .padding([0, 10])
                    .width(Fill)
                    .on_press(Message::SwitchTab(doc.id))
                    .style(theme::link(p)),
                button(text("×").size(14).color(color)).padding([0, 6]).on_press(Message::CloseTab(doc.id)).style(theme::link(p)),
            ]
            .align_y(Center);
            bar = bar.push(
                container(tab)
                    .width(Length::Fixed(TAB_WIDTH))
                    .height(TAB_HEIGHT)
                    .center_y(TAB_HEIGHT)
                    .clip(true)
                    .style(move |_| container::Style {
                        background: Some(if on { p.bg } else { p.surface }.into()),
                        border: p.edge(),
                        ..container::Style::default()
                    }),
            );
        }
        bar = bar.push(button(text("+").size(14)).padding([0, 10]).on_press(Message::NewTab).style(theme::link(p)));
        container(bar).width(Fill).height(TAB_HEIGHT).style(theme::bar(p)).into()
    }

    fn toolbar(&self, p: &Palette) -> Element<'_, Message> {
        let p = *p;
        let icon = |name: &'static [u8], key: Key, message: Option<Message>| theme::icon(p, name, i18n::t(key), message);
        use theme::action;
        let bar = row![
            icon(action!("new"), Key::New, Some(Message::NewTab)),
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
            button(text(label).size(13)).padding([0, 6]).on_press(Message::Zoom(message)).style(theme::link(p))
        };
        let doc = self.doc();
        let (line, column) = doc.cursor_position();
        let bar = row![
            text(&doc.status).size(13).color(if doc.status_error { p.error } else { p.dim }),
            Space::new().width(Fill),
            text(format!("Ln {line}, Col {column}")).size(13).color(p.dim),
            theme::separator(p),
            zoom("−".into(), preview::Message::ZoomOut),
            zoom(format!("{}%", doc.preview.zoom_percent()), preview::Message::ZoomFit),
            zoom("+".into(), preview::Message::ZoomIn),
        ]
        .spacing(10)
        .align_y(Center)
        .padding([0, 12]);
        container(bar).height(STATUS_HEIGHT).center_y(STATUS_HEIGHT).width(Fill).style(theme::bar(p)).into()
    }

    /// Applies a change from the preferences screen and saves the config.
    fn change_preferences(&mut self, change: preferences::Message) {
        preferences::apply(&mut self.config, change);
        i18n::set(Lang::configured(&self.config.language));
        self.compiler_found = compiler::find_program(&self.config.command).is_some();
        self.doc_mut().say(String::new(), false);
        if let Err(error) = self.config.save() {
            let text = i18n::fill(Key::PrefsNotSaved, &[("error", &format!("{error:#}"))]);
            self.doc_mut().say(text, true);
        }
    }
}

/// The look of the dividers of a pane grid.
fn split_style(p: Palette) -> impl Fn(&iced::Theme) -> pane_grid::Style {
    move |_| pane_grid::Style {
        hovered_region: pane_grid::Highlight { background: p.hover.into(), border: iced::Border::default() },
        picked_split: pane_grid::Line { color: p.dim, width: 2.0 },
        hovered_split: pane_grid::Line { color: p.dim, width: 2.0 },
    }
}

/// A pane grid on the colour of the borders: the one-pixel gap between its panes shows it as a divider.
fn divided<'a>(grid: PaneGrid<'a, Message>, p: Palette) -> Element<'a, Message> {
    let border = p.border;
    container(grid)
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style { background: Some(border.into()), ..Default::default() })
        .into()
}

/// The message a key combination stands for, if any.
fn shortcut(key: KeyPress, modifiers: Modifiers) -> Option<Message> {
    use keyboard::key::Named;
    match key {
        KeyPress::Named(Named::F5) => return Some(Message::Compile),
        KeyPress::Named(Named::Tab) if modifiers.control() => return Some(Message::CycleTab(!modifiers.shift())),
        _ => {}
    }
    let KeyPress::Character(c) = key else { return None };
    if !modifiers.command() {
        return None;
    }
    let shift = modifiers.shift();
    match (c.to_lowercase().as_str(), shift) {
        ("o", false) => Some(Message::Open),
        ("t" | "n", false) => Some(Message::NewTab),
        ("w", false) => Some(Message::CloseActive),
        ("s", false) => Some(Message::Save),
        ("s", true) => Some(Message::SaveAs),
        ("l", true) => Some(Message::ToggleLog),
        (",", false) => Some(Message::ShowPreferences),
        ("+" | "=", _) => Some(Message::Zoom(preview::Message::ZoomIn)),
        ("-", _) => Some(Message::Zoom(preview::Message::ZoomOut)),
        ("0", false) => Some(Message::Zoom(preview::Message::ZoomFit)),
        _ => None,
    }
}

async fn pick_open() -> Vec<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("mom", &["mom"])
        .add_filter("groff", &["ms", "me", "mm", "man", "roff", "tmac"])
        .add_filter(i18n::t(Key::PlainText), &["txt"])
        .add_filter(i18n::t(Key::AllFiles), &["*"])
        .pick_files()
        .await
        .map_or_else(Vec::new, |files| files.into_iter().map(|f| f.path().to_path_buf()).collect())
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
        assert!(matches!(press("=", Modifiers::CTRL), Some(Message::Zoom(preview::Message::ZoomIn))));
        assert!(matches!(
            shortcut(KeyPress::Named(keyboard::key::Named::F5), Modifiers::empty()),
            Some(Message::Compile)
        ));
    }

    fn load(app: &mut App, path: &str, text: &str) {
        let _ = app.update(Message::Loaded(path.into(), Ok(text.into())));
    }

    #[test]
    fn each_file_gets_a_tab_and_the_same_file_only_one() {
        let (mut app, _) = App::new(None);
        load(&mut app, "/tmp/a.mom", "one");
        // the untouched Untitled made room for the first file
        assert_eq!(app.docs.len(), 1);
        load(&mut app, "/tmp/b.mom", "two");
        load(&mut app, "/tmp/a.mom", "again");
        assert_eq!(app.docs.len(), 2);
        assert_eq!(app.doc().name(), "a.mom");
        assert_eq!(app.doc().editor.document().line(0), Some("one"));
    }

    #[test]
    fn closing_unsaved_text_asks_first_and_the_last_tab_leaves_an_empty_one() {
        let (mut app, _) = App::new(None);
        load(&mut app, "/tmp/a.mom", "one");
        app.doc_mut().dirty = true;
        let id = app.doc().id;
        let _ = app.update(Message::CloseTab(id));
        assert!(app.doc().close_armed && app.doc().status_error);
        let _ = app.update(Message::CloseTab(id));
        assert_eq!(app.docs.len(), 1);
        assert!(app.doc().is_blank() && app.doc().id != id);
    }

    #[test]
    fn a_plain_letter_is_typing_and_not_a_shortcut() {
        assert!(press("s", Modifiers::empty()).is_none());
        assert!(press("o", Modifiers::SHIFT).is_none());
        assert!(press("q", Modifiers::CTRL).is_none());
    }
}
