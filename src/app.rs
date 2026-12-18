// SPDX-License-Identifier: GPL-3.0-or-later
//! The window: a toolbar and tabs over the text of the document, its PDF preview, the log and the status line.

use std::path::{Path, PathBuf};

use iced::keyboard::{self, Key as KeyPress, Modifiers};
use iced::theme::Mode;
use iced::widget::pane_grid::{self, PaneGrid};
use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, stack, text, text_input};
use iced::{Center, Color, Element, Fill, Length, Subscription, Task};

use crate::about;
use crate::blocking;
use crate::code_view::document::Position;
use crate::code_view;
use crate::compiler;
use crate::config::{Config, ThemeSetting};
use crate::doc::{Doc, Event};
use crate::editor;
use crate::help;
use crate::i18n::{self, Key, Lang};
use crate::log;
use crate::preferences;
use crate::preview;
use crate::search;
use crate::theme::{self, Palette};

const BAR_HEIGHT: f32 = 32.0;
const TAB_HEIGHT: f32 = 28.0;
const TAB_WIDTH: f32 = 170.0;
/// How long the page and zoom bar stays after the pointer last moved over the preview.
const CONTROLS_HOLD: std::time::Duration = std::time::Duration::from_millis(2500);
/// Seconds the bar takes to come in and to go out.
const CONTROLS_FADE_IN: f32 = 0.15;
const CONTROLS_FADE_OUT: f32 = 0.35;
const STATUS_HEIGHT: f32 = 24.0;

pub struct App {
    /// Never empty.
    docs: Vec<Doc>,
    active: usize,
    next_id: u64,
    panes: pane_grid::State<Pane>,
    /// The window is too narrow for two columns: the editor sits over the preview.
    stacked: bool,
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
    command_held: bool,
    /// When the pointer last moved over the preview: the page and zoom bar shows for a while after.
    controls_moved: Option<std::time::Instant>,
    /// How visible the bar is, from 0 (gone) to 1, and the frame it was last updated at.
    controls_alpha: f32,
    controls_frame: Option<std::time::Instant>,
    /// The pointer is over that bar, which then stays where it is.
    over_controls: bool,
    /// The tab the pointer is over.
    hovered_tab: Option<u64>,
    accent: Option<iced::Color>,
    focused: bool,
    /// The bar under the tabs, when one is open.
    bar: Bar,
    /// A question the window is waiting on; nothing behind it takes input meanwhile.
    modal: Option<Modal>,
    /// A document being saved because a dialog said so, and what to do once it is on disk.
    waiting: Option<(u64, Then)>,
    /// Quitting is in progress: after each document, the next one with unsaved changes is asked about.
    quitting: bool,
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
    Help,
    About,
}

/// What the bar under the tabs asks for, with what has been typed in it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Bar {
    Closed,
    Find(String),
    Goto(String),
}

/// What follows a dialog about unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Then {
    /// Close that tab.
    Close,
    /// Go on quitting: ask about the next document, or leave.
    Quit,
}

enum Modal {
    /// The document with this id has unsaved changes: save, discard or cancel.
    Unsaved { id: u64, then: Then },
    /// Something failed, and the user must know.
    Error { title: String, body: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Save,
    Discard,
    Cancel,
}

/// Below this many logical pixels the editor and the preview are stacked instead of side by side.
const NARROW: f32 = 780.0;

/// The editor and the preview, split along `axis`.
fn side_by_side(axis: pane_grid::Axis, ratio: f32) -> pane_grid::State<Pane> {
    pane_grid::State::with_configuration(pane_grid::Configuration::Split {
        axis,
        ratio,
        a: Box::new(pane_grid::Configuration::Pane(Pane::Editor)),
        b: Box::new(pane_grid::Configuration::Pane(Pane::Preview)),
    })
}

fn bar_id() -> iced::widget::Id {
    iced::widget::Id::new("bar-input")
}

#[derive(Debug, Clone)]
pub enum Message {
    Edit(code_view::Action),
    Scrolled { x: f32, y: f32, width: f32, height: f32 },
    ThemeChanged(Mode),
    /// The system's accent colour, when it has one.
    Accent(Option<iced::Color>),
    /// Whether the window is the one in use.
    Focus(bool),
    Open,
    Opened(Vec<PathBuf>),
    /// The folder picked for the font path, if one was.
    FontFolder(Option<PathBuf>),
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
    /// Turn the wrapping of long lines on or off.
    ToggleWrap,
    ShowPreferences,
    Preferences(preferences::Message),
    Resized(pane_grid::ResizeEvent),
    LogResized(pane_grid::ResizeEvent),
    Window(f32),
    /// Whether the command key (Ctrl) is held: the wheel zooms then.
    Command(bool),
    /// The screen's scale factor.
    Scale(f32),
    /// Scroll to the next (`true`) or previous page of the preview.
    Page(bool),
    FindOpen,
    GotoOpen,
    BarInput(String),
    BarSubmit,
    FindNext,
    FindPrevious,
    /// Closes the bar, or leaves the preferences or the shortcuts.
    Escape,
    /// Put the text and the preview back at these offsets, once the document is on screen again.
    ScrollBack { x: f32, y: f32, preview_y: f32 },
    /// The mark that says the log was copied goes away.
    LogMarkGone(u64, u32),
    /// Quit, or the window's close button: asks about each document with unsaved changes first.
    Quit,
    Ask(Answer),
    ShowHelp,
    HoverTab(Option<u64>),
    /// Put this text on the clipboard.
    CopyText(String),
    /// The pointer went onto or off the page and zoom bar.
    OverControls(bool),
    /// Time to see if the bar can come back.
    ControlsTick(std::time::Instant),
    /// Open this address in the browser.
    OpenUrl(&'static str),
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
            panes: side_by_side(pane_grid::Axis::Vertical, 0.5),
            stacked: false,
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
            command_held: false,
            controls_moved: None,
            controls_alpha: 0.0,
            controls_frame: None,
            over_controls: false,
            hovered_tab: None,
            accent: theme::gtk_accent(),
            focused: true,
            bar: Bar::Closed,
            modal: None,
            waiting: None,
            quitting: false,
        };
        let open = path.map_or_else(Task::none, |p| Task::done(Message::Opened(vec![p])));
        let scale = iced::window::oldest().and_then(iced::window::scale_factor).map(Message::Scale);
        let size = iced::window::oldest().and_then(iced::window::size).map(|s| Message::Window(s.width));
        (app, Task::batch([open, scale, size, iced::system::theme().map(Message::ThemeChanged)]))
    }

    fn doc(&self) -> &Doc {
        &self.docs[self.active]
    }

    fn doc_mut(&mut self) -> &mut Doc {
        &mut self.docs[self.active]
    }

    pub fn title(&self) -> String {
        let doc = self.doc();
        let folder = doc.path.as_deref().and_then(Path::parent).map(|dir| match dirs::home_dir() {
            Some(home) => match dir.strip_prefix(&home) {
                Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
                Ok(rest) => format!("~/{}", rest.display()),
                Err(_) => dir.display().to_string(),
            },
            None => dir.display().to_string(),
        });
        let dirty = if doc.dirty { "• " } else { "" };
        match folder {
            Some(folder) => format!("{dirty}{} ({folder}) - Myne", doc.name()),
            None => format!("{dirty}{} - Myne", doc.name()),
        }
    }

    /// The colours in use: the chosen ones, or what the system asks for.
    fn mode(&self) -> Mode {
        match self.config.theme {
            ThemeSetting::System => self.mode,
            ThemeSetting::Light => Mode::Light,
            ThemeSetting::Dark => Mode::Dark,
        }
    }

    pub fn theme(&self) -> iced::Theme {
        theme::theme(self.mode())
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::system::theme_changes().map(Message::ThemeChanged),
            iced::Subscription::run(accent_changes),
            iced::window::close_requests().map(|_| Message::Quit),
            iced::window::resize_events().map(|(_, size)| Message::Window(size.width)),
            iced::event::listen_with(|event, _status, _window| match event {
                iced::Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => Some(Message::Command(m.command())),
                iced::Event::Window(iced::window::Event::Rescaled(factor)) => Some(Message::Scale(factor)),
                iced::Event::Window(iced::window::Event::Focused) => Some(Message::Focus(true)),
                iced::Event::Window(iced::window::Event::Unfocused) => Some(Message::Focus(false)),
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key: KeyPress::Named(keyboard::key::Named::Escape),
                    ..
                }) => Some(Message::Escape),
                _ => None,
            }),
            // frames only while the page and zoom bar is in view or on its way: it is what animates it
            if self.controls_alpha > 0.0 || self.controls_moved.is_some() || self.over_controls {
                iced::window::frames().map(Message::ControlsTick)
            } else {
                Subscription::none()
            },
            keyboard::listen().filter_map(|event| match event {
                keyboard::Event::KeyPressed { key, modifiers, .. } => shortcut(key, modifiers),
                _ => None,
            }),
        ])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        // while a question is open, only its answer (and Esc, which is Cancel) goes through
        if self.modal.is_some()
            && matches!(
                message,
                Message::Edit(_)
                    | Message::Open
                    | Message::NewTab
                    | Message::SwitchTab(_)
                    | Message::CloseTab(_)
                    | Message::CloseActive
                    | Message::CycleTab(_)
                    | Message::Save
                    | Message::SaveAs
                    | Message::Compile
                    | Message::FindOpen
                    | Message::GotoOpen
                    | Message::ToggleWrap
                    | Message::FindNext
                    | Message::FindPrevious
                    | Message::ShowPreferences
                    | Message::ShowHelp
                    | Message::Quit
            )
        {
            return Task::none();
        }
        match message {
            Message::Edit(action) => {
                if matches!(action, code_view::Action::Click { .. }) {
                    self.bar = Bar::Closed;
                }
                let wrap = self.config.wrap;
                let doc = self.doc_mut();
                let steps = doc.editor.undo_steps();
                let restores = matches!(action, code_view::Action::Undo | code_view::Action::Redo);
                doc.dirty |= action.is_edit();
                doc.editor.perform(action);
                // undo and redo leave the text different from what was saved, unless they did nothing
                doc.dirty |= restores && doc.editor.undo_steps() != steps;
                return doc.follow_cursor(wrap);
            }
            Message::Scrolled { x, y, width, height } => self.doc_mut().viewport = (x, y, width, height),
            Message::ThemeChanged(mode) => self.mode = mode,
            Message::Accent(color) => self.accent = color.or_else(theme::gtk_accent),
            Message::Focus(on) => self.focused = on,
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
                self.doc_mut().say(text.clone(), true);
                self.modal = Some(Modal::Error { title: i18n::t(Key::CouldNotOpenTitle).to_owned(), body: text });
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
            Message::SavePicked(id, None) => {
                if self.waiting.is_some_and(|(w, _)| w == id) {
                    self.give_up();
                }
            }
            Message::SavePicked(id, Some(path)) => {
                if let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) {
                    return doc.save_to(path);
                }
            }
            Message::Saved(id, Ok(())) => {
                if let Some(task) = self.after_save(id) {
                    return task;
                }
                if let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) {
                    if std::mem::take(&mut doc.compile_after_save) || self.config.compile_on_save {
                        return doc.compile(&self.config);
                    }
                }
            }
            Message::Saved(id, Err(error)) => {
                self.give_up();
                if let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) {
                    // The text did not reach the disk: it is still unsaved.
                    doc.dirty = true;
                    doc.compile_after_save = false;
                    doc.say(error.clone(), true);
                }
                self.modal = Some(Modal::Error { title: i18n::t(Key::CouldNotSaveTitle).to_owned(), body: error });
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
            Message::Preview(id, preview::Message::Wheel(y)) => {
                if self.command_held {
                    let zoom = if y > 0.0 { preview::Message::ZoomIn } else { preview::Message::ZoomOut };
                    return self.update(Message::Preview(id, zoom));
                }
            }
            Message::Preview(_, preview::Message::Moved) => self.controls_moved = Some(std::time::Instant::now()),
            Message::HoverTab(tab) => self.hovered_tab = tab,
            Message::CopyText(text) => return iced::clipboard::write(text),
            Message::OverControls(over) => self.over_controls = over,
            Message::ControlsTick(now) => {
                let dt = self.controls_frame.map_or(0.0, |last| now.saturating_duration_since(last).as_secs_f32()).min(0.1);
                self.controls_frame = Some(now);
                let wanted = self.over_controls || self.controls_moved.is_some_and(|at| at.elapsed() < CONTROLS_HOLD);
                self.controls_alpha = if wanted {
                    (self.controls_alpha + dt / CONTROLS_FADE_IN).min(1.0)
                } else {
                    (self.controls_alpha - dt / CONTROLS_FADE_OUT).max(0.0)
                };
                if !wanted && self.controls_alpha == 0.0 {
                    self.controls_moved = None;
                    self.controls_frame = None;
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
            Message::ScrollBack { x, y, preview_y } => {
                return Task::batch([
                    iced::widget::operation::scroll_to(
                        editor::scroll_id(),
                        scrollable::AbsoluteOffset { x: Some(x), y: Some(y) },
                    ),
                    iced::widget::operation::scroll_to(
                        preview::scroll_id(),
                        scrollable::AbsoluteOffset { x: Some(0.0), y: Some(preview_y) },
                    ),
                ]);
            }
            Message::LogMarkGone(id, number) => {
                if let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) {
                    doc.log.unmark_copied(number);
                }
            }
            Message::Log(log::Message::Clear) => self.doc_mut().log.clear(),
            Message::Log(log::Message::Copy) => {
                let text = self.doc().log.as_text();
                // the status bar says it was done
                self.doc_mut().say(i18n::t(Key::LogCopied).to_owned(), false);
                let number = self.doc_mut().log.mark_copied();
                let id = self.doc().id;
                let wait = Task::perform(
                    blocking::run(|| std::thread::sleep(std::time::Duration::from_millis(1500))),
                    move |()| Message::LogMarkGone(id, number),
                );
                return Task::batch([iced::clipboard::write(text), wait]);
            }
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
                let stacked = width < NARROW;
                if stacked != self.stacked {
                    self.stacked = stacked;
                    let axis = if stacked { pane_grid::Axis::Horizontal } else { pane_grid::Axis::Vertical };
                    self.panes = side_by_side(axis, self.ratio);
                }
                return self.fit_previews();
            }
            Message::Command(held) => self.command_held = held,
            Message::Scale(factor) => {
                return Task::batch(self.docs.iter_mut().map(|doc| {
                    let id = doc.id;
                    doc.preview.update(preview::Message::Scale(factor)).map(move |m| Message::Preview(id, m))
                }));
            }
            Message::Page(forward) => {
                if let Some(y) = self.doc().preview.page_target(forward) {
                    return iced::widget::operation::scroll_to(
                        preview::scroll_id(),
                        scrollable::AbsoluteOffset { x: None, y: Some(y) },
                    );
                }
            }
            Message::FindOpen => {
                let seed = self.doc().editor.selected_text().filter(|t| !t.contains('\n')).unwrap_or_default();
                self.bar = Bar::Find(seed);
                self.screen = Screen::Document;
                return Task::batch([iced::widget::operation::focus(bar_id()), iced::widget::operation::select_all(bar_id())]);
            }
            Message::GotoOpen => {
                self.bar = Bar::Goto(String::new());
                self.screen = Screen::Document;
                return iced::widget::operation::focus(bar_id());
            }
            Message::BarInput(text) => match &mut self.bar {
                Bar::Find(query) => {
                    *query = text;
                    // as it is typed, stay on the match it started at or go to the next one
                    return self.find_step(true, true);
                }
                Bar::Goto(line) => *line = text.chars().filter(char::is_ascii_digit).collect(),
                Bar::Closed => {}
            },
            Message::BarSubmit => match self.bar.clone() {
                Bar::Find(_) => return self.find_step(true, false),
                Bar::Goto(line) => {
                    self.bar = Bar::Closed;
                    if let Ok(line) = line.parse::<usize>() {
                        let last = self.doc().editor.document().line_count();
                        let at = Position::new(line.clamp(1, last.max(1)) - 1, 0);
                        let wrap = self.config.wrap;
                        let doc = self.doc_mut();
                        doc.editor.perform(code_view::Action::Click { at, extend: false, upstream: false });
                        return doc.center_cursor(wrap);
                    }
                }
                Bar::Closed => {}
            },
            Message::FindNext => return self.find_step(true, false),
            Message::FindPrevious => return self.find_step(false, false),
            Message::Escape => {
                if self.modal.is_some() {
                    return self.update(Message::Ask(Answer::Cancel));
                } else if self.bar != Bar::Closed {
                    self.bar = Bar::Closed;
                } else if self.screen != Screen::Document {
                    return self.back_to_document();
                }
            }
            Message::Quit => {
                self.quitting = true;
                return self.continue_quit();
            }
            Message::Ask(answer) => return self.answer(answer),
            Message::ShowHelp => self.screen = Screen::Help,
            Message::OpenUrl(address) => open_url(address),
            Message::ToggleWrap => {
                let wrap = !self.config.wrap;
                return self.update(Message::Preferences(preferences::Message::Wrap(wrap)));
            }
            Message::ToggleLog => {
                let log = &mut self.doc_mut().log;
                log.set_visible(!log.is_visible());
                // the panes are laid out differently with the log open, and forget where they were scrolled
                return self.restore_scroll();
            }
            Message::ShowPreferences => self.screen = Screen::Preferences,
            Message::Preferences(preferences::Message::Back) => return self.back_to_document(),
            Message::Preferences(preferences::Message::About) => self.screen = Screen::About,
            Message::Preferences(preferences::Message::BrowseFonts) => {
                return Task::perform(pick_folder(), Message::FontFolder);
            }
            Message::FontFolder(folder) => {
                if let Some(folder) = folder {
                    // more folders are added to the ones already there, the way the path itself works
                    let mut folders: Vec<PathBuf> =
                        std::env::split_paths(&self.config.font_path).filter(|p| !p.as_os_str().is_empty()).collect();
                    if !folders.contains(&folder) {
                        folders.push(folder);
                    }
                    if let Ok(joined) = std::env::join_paths(folders) {
                        return self.update(Message::Preferences(preferences::Message::FontPath(
                            joined.to_string_lossy().into_owned(),
                        )));
                    }
                }
            }
            Message::Preferences(change) => {
                self.change_preferences(change);
                // the editor may have changed how it lays the text out: keep the cursor in view
                let wrap = self.config.wrap;
                return self.doc().follow_cursor(wrap);
            }
        }
        Task::none()
    }

    /// Selects the next (or previous) match of what the find bar holds, wrapping around.
    /// `inclusive`: a match where the selection starts counts, so refining the query stays put.
    fn find_step(&mut self, forward: bool, inclusive: bool) -> Task<Message> {
        let Bar::Find(query) = &self.bar else { return Task::none() };
        let wrap = self.config.wrap;
        let doc = &mut self.docs[self.active];
        let all = search::find_all(doc.editor.document(), query);
        let from = doc.editor.selection().map_or_else(|| doc.editor.cursor(), |(start, _)| start);
        let Some(&(start, end)) = search::pick(&all, from, forward, inclusive).and_then(|i| all.get(i)) else {
            return Task::none();
        };
        doc.editor.perform(code_view::Action::Click { at: start, extend: false, upstream: false });
        doc.editor.perform(code_view::Action::Click { at: end, extend: true, upstream: false });
        doc.follow_cursor(wrap)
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
        Task::batch([self.restore_scroll(), self.fit_previews()])
    }

    /// Shows the document again after another screen: its views were not drawn meanwhile, so they come
    /// back at the top, and are put where they were.
    fn back_to_document(&mut self) -> Task<Message> {
        self.screen = Screen::Document;
        // The offsets are taken now: the views announce themselves at the top as soon as they are drawn,
        // and that would overwrite them. The scrolling waits for them to exist.
        let (x, y, _, _) = self.doc().viewport;
        let preview_y = self.doc().preview.scroll_y();
        Task::perform(
            blocking::run(|| std::thread::sleep(std::time::Duration::from_millis(40))),
            move |()| Message::ScrollBack { x, y, preview_y },
        )
    }

    /// Puts the text and the preview back where this document had them.
    fn restore_scroll(&self) -> Task<Message> {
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
        ])
    }

    /// Closes a tab, asking first when it has unsaved changes.
    fn close(&mut self, id: u64) -> Task<Message> {
        let Some(at) = self.docs.iter().position(|d| d.id == id) else { return Task::none() };
        if self.docs[at].dirty {
            self.modal = Some(Modal::Unsaved { id, then: Then::Close });
            return self.activate(at);
        }
        self.remove(id)
    }

    /// Closes a tab for good; the last one leaves an empty document in its place.
    fn remove(&mut self, id: u64) -> Task<Message> {
        let Some(at) = self.docs.iter().position(|d| d.id == id) else { return Task::none() };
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

    /// Asks about the first document with unsaved changes, or leaves when there is none.
    fn continue_quit(&mut self) -> Task<Message> {
        if let Some(at) = self.docs.iter().position(|d| d.dirty) {
            self.modal = Some(Modal::Unsaved { id: self.docs[at].id, then: Then::Quit });
            return self.activate(at);
        }
        for doc in &self.docs {
            if let Some(job) = &doc.job {
                job.cancel();
            }
        }
        iced::exit()
    }

    fn answer(&mut self, answer: Answer) -> Task<Message> {
        let Some(Modal::Unsaved { id, then }) = self.modal.take() else { return Task::none() };
        let Some(at) = self.docs.iter().position(|d| d.id == id) else { return Task::none() };
        match answer {
            Answer::Cancel => {
                self.quitting = false;
                Task::none()
            }
            Answer::Discard => match then {
                Then::Close => self.remove(id),
                Then::Quit => {
                    self.docs[at].dirty = false;
                    self.continue_quit()
                }
            },
            Answer::Save => {
                self.waiting = Some((id, then));
                self.active = at;
                match self.docs[at].path.clone() {
                    Some(path) => self.docs[at].save_to(path),
                    None => self.update(Message::SaveAs),
                }
            }
        }
    }

    /// A save that a dialog asked for has finished: go on with what it was for.
    fn after_save(&mut self, id: u64) -> Option<Task<Message>> {
        let (waiting, then) = self.waiting.filter(|(w, _)| *w == id)?;
        self.waiting = None;
        Some(match then {
            Then::Close => self.remove(waiting),
            Then::Quit => self.continue_quit(),
        })
    }

    /// The save a dialog asked for did not happen.
    fn give_up(&mut self) {
        self.waiting = None;
        self.quitting = false;
    }

    /// Tells every preview how wide its pane is (the panes are one pixel apart).
    fn fit_previews(&mut self) -> Task<Message> {
        // stacked, the preview is as wide as the window; otherwise the pane to the right of the divider
        let width = if self.stacked { self.window_width } else { (self.window_width - 1.0) * (1.0 - self.ratio) };
        Task::batch(self.docs.iter_mut().map(|doc| {
            let id = doc.id;
            doc.preview.update(preview::Message::ViewWidth(width)).map(move |m| Message::Preview(id, m))
        }))
    }

    pub fn view(&self) -> Element<'_, Message> {
        let p = Palette::of(self.mode());
        let base: Element<'_, Message> = match self.screen {
            Screen::Preferences => {
                let doc = self.doc();
                preferences::view(&self.config, &p, doc.status_error.then_some(doc.status.as_str())).map(Message::Preferences)
            }
            Screen::Help => help::view(&p, Message::Escape),
            Screen::About => about::view(&p, Message::Escape, Message::OpenUrl, Message::CopyText(env!("CARGO_PKG_VERSION").to_string())),
            Screen::Document => column![self.document_view(&p), self.status_bar(&p)].into(),
        };
        match &self.modal {
            Some(modal) => stack![base, self.modal_view(&p, modal)].into(),
            None => base,
        }
    }

    /// A question over a dimmed window.
    fn modal_view<'a>(&'a self, p: &Palette, modal: &'a Modal) -> Element<'a, Message> {
        let p = *p;
        let button = |label: Key, answer: Answer, strong: bool, danger: bool| {
            button(text(i18n::t(label)).size(13)).padding([6, 16]).on_press(Message::Ask(answer)).style(theme::dialog_button(p, strong, danger))
        };
        let (title, body, actions) = match modal {
            Modal::Unsaved { id, .. } => {
                let name = self.docs.iter().find(|d| d.id == *id).map(Doc::name).unwrap_or_default();
                (
                    i18n::t(Key::SaveChangesTitle).to_owned(),
                    i18n::fill(Key::SaveChangesBody, &[("name", &name)]),
                    row![
                        button(Key::Cancel, Answer::Cancel, false, false),
                        button(Key::Discard, Answer::Discard, false, true),
                        button(Key::Save, Answer::Save, true, false),
                    ],
                )
            }
            Modal::Error { title, body } => (title.clone(), body.clone(), row![button(Key::Close, Answer::Cancel, true, false)]),
        };
        let card = container(
            column![
                text(title).size(15),
                text(body).size(13).color(p.dim),
                container(actions.spacing(8)).width(Fill).align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(14),
        )
        .width(420)
        .padding(20)
        .style(move |_| container::Style {
            background: Some(p.bg.into()),
            border: iced::Border { color: p.dim, width: 1.0, radius: 0.0.into() },
            ..container::Style::default()
        });
        // a click outside the card is Cancel, and keeps the click from reaching what is behind
        mouse_area(container(card).center(Fill).style(|_| container::Style {
            background: Some(Color { a: 0.55, ..Color::BLACK }.into()),
            ..container::Style::default()
        }))
        .on_press(Message::Ask(Answer::Cancel))
        .into()
    }

    fn document_view(&self, p: &Palette) -> Element<'_, Message> {
        let p = *p;
        let doc = self.doc();
        let mut page = column![self.toolbar(&p), self.tabs(&p)];
        // an empty slot when there is no notice, so what follows keeps its place in the tree and its
        // state (the scroll positions) when one appears
        page = page.push(if self.compiler_found {
            Element::from(Space::new())
        } else {
            let program = shlex::split(&self.config.command).and_then(|a| a.into_iter().next()).unwrap_or_default();
            let notice = i18n::fill(Key::CompilerNotFound, &[("program", &program)]);
            container(text(notice).size(13).color(p.error)).padding([6, 12]).width(Fill).style(theme::bar(p)).into()
        });
        let id = doc.id;
        let panes = PaneGrid::new(&self.panes, |_, pane, _| {
            pane_grid::Content::new(match pane {
                // the find and go-to-line bar belongs to the text, so it sits over the editor only; an empty
                // slot when closed keeps the editor's state in the tree
                Pane::Editor => column![
                    self.bar_view(&p).unwrap_or_else(|| Space::new().into()),
                    editor::view(&doc.editor, &p, self.config.wrap, true, self.bar == Bar::Closed && self.modal.is_none()),
                ]
                .into(),
                Pane::Preview => {
                    let view = doc.preview.view(&p, self.command_held).map(move |m| Message::Preview(id, m));
                    if doc.preview.page_count() > 0 {
                        // out of the tree when it cannot be seen, so it never takes a click unseen
                        let controls: Element<'_, Message> = if self.controls_alpha < 0.02 {
                            Space::new().into()
                        } else {
                            self.viewer_controls(&p, self.controls_alpha)
                        };
                        stack![view, controls].into()
                    } else {
                        view
                    }
                }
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

    /// The find or go-to-line bar.
    fn bar_view(&self, p: &Palette) -> Option<Element<'_, Message>> {
        let p = *p;
        let (placeholder, value, info) = match &self.bar {
            Bar::Closed => return None,
            Bar::Find(query) => {
                let doc = self.doc();
                let all = search::find_all(doc.editor.document(), query);
                let info = if query.is_empty() {
                    String::new()
                } else if all.is_empty() {
                    i18n::t(Key::NoMatches).to_owned()
                } else {
                    let here = doc.editor.selection().and_then(|s| all.iter().position(|m| *m == s));
                    format!("{} / {}", here.map_or_else(|| "–".to_owned(), |i| (i + 1).to_string()), all.len())
                };
                (Key::Find, query, info)
            }
            Bar::Goto(line) => (Key::Line, line, format!("1–{}", self.doc().editor.document().line_count().max(1))),
        };
        let nudge = |icon: &'static [u8], label: Key, message: Message| {
            theme::icon_padded(p, icon, i18n::t(label), Some(message), 8.0)
        };
        let mut bar = row![
            text_input(i18n::t(placeholder), value)
                .id(bar_id())
                .on_input(Message::BarInput)
                .on_submit(Message::BarSubmit)
                .size(13)
                .padding([3, 8])
                .width(Fill)
                .style(theme::field(p)),
            text(info).size(12).color(p.dim),
        ]
        .spacing(10)
        .align_y(Center);
        if matches!(self.bar, Bar::Find(_)) {
            bar = bar
                .push(nudge(theme::action!("arrow-up"), Key::FindPrevious, Message::FindPrevious))
                .push(nudge(theme::action!("arrow-down"), Key::FindNext, Message::FindNext));
        }
        bar = bar.push(nudge(theme::action!("close"), Key::Close, Message::Escape));
        Some(container(bar).padding(iced::Padding { left: 12.0, right: 6.0, ..iced::Padding::ZERO }).height(BAR_HEIGHT).center_y(BAR_HEIGHT).width(Fill).style(theme::bar(p)).into())
    }

    /// One flat tab per document, and a `+` to start another. The open tab has a thin line on top and
    /// the colour of the editor, so it runs into it; the others sit a little apart, over a hairline.
    fn tabs(&self, p: &Palette) -> Element<'_, Message> {
        let p = *p;
        let fill = flat;
        let mut bar = row![];
        for (at, doc) in self.docs.iter().enumerate() {
            let on = at == self.active;
            let color = if on { p.fg } else { p.dim };
            let label = format!("{}{}", if doc.dirty { "• " } else { "" }, doc.name());
            let tab = row![
                button(container(text(label).size(13).color(color).wrapping(text::Wrapping::None)).width(Fill).clip(true))
                    .padding([0, 10])
                    .width(Fill)
                    .on_press(Message::SwitchTab(doc.id))
                    .style(bare(p)),
                button(theme::glyph(theme::action!("close"), color)).padding([0, 6]).on_press(Message::CloseTab(doc.id)).style(bare(p)),
            ]
            .align_y(Center);
            let body = column![
                container(Space::new().height(2)).width(Fill).style(fill(match (on, self.focused, self.accent) {
                    (false, ..) => iced::Color::TRANSPARENT,
                    (true, true, Some(accent)) => accent,
                    _ => p.dim,
                })),
                footed(tab.into(), if on { p.bg } else { p.surface }, TAB_HEIGHT - 2.0),
            ];
            // the whole tab answers to the pointer, not each of its buttons
            let shade = if on { p.bg } else if self.hovered_tab == Some(doc.id) { p.hover } else { p.surface };
            let body = container(body).width(Length::Fixed(TAB_WIDTH)).height(TAB_HEIGHT).clip(true).style(fill(shade));
            let body = iced::widget::mouse_area(body).on_enter(Message::HoverTab(Some(doc.id))).on_exit(Message::HoverTab(None));
            bar = bar.push(body);
        }
        // the + hugs the last tab: a small square button with a hairline and softened corners
        let plus = button(container(theme::glyph(theme::action!("add"), p.fg)).center(Fill))
            .width(22)
            .height(22)
            .padding(0)
            .on_press(Message::NewTab)
            .style(move |_, status| button::Style {
                background: matches!(status, button::Status::Hovered | button::Status::Pressed).then(|| p.hover.into()),
                text_color: p.fg,
                border: iced::Border { color: p.border, width: 1.0, radius: 3.0.into() },
                ..button::Style::default()
            });
        bar = bar.push(container(footed(container(plus).padding([0, 6]).into(), p.surface, TAB_HEIGHT)).height(TAB_HEIGHT));
        bar = bar.push(container(footed(Space::new().into(), p.surface, TAB_HEIGHT)).width(Fill).height(TAB_HEIGHT));
        container(bar).width(Fill).height(TAB_HEIGHT).style(fill(p.surface)).into()
    }

    fn toolbar(&self, p: &Palette) -> Element<'_, Message> {
        let p = *p;
        let icon = |name: &'static [u8], key: Key, message: Option<Message>| theme::icon(p, name, i18n::t(key), message);
        use theme::action;
        let bar = row![
            icon(action!("new"), Key::New, Some(Message::NewTab)),
            icon(action!("open"), Key::Open, Some(Message::Open)),
            icon(action!("save"), Key::Save, Some(Message::Save)),
            theme::separator(p),
            icon(action!("find"), Key::Find, Some(Message::FindOpen)),
            Space::new().width(Fill),
            icon(action!("compile"), Key::Compile, self.compiler_found.then_some(Message::Compile)),
            icon(action!("log"), Key::Log, Some(Message::ToggleLog)),
            theme::separator(p),
            icon(action!("preferences"), Key::Preferences, Some(Message::ShowPreferences)),
        ]
        .spacing(4)
        .padding([0, 4])
        .align_y(Center);
        container(bar).height(BAR_HEIGHT).center_y(BAR_HEIGHT).width(Fill).style(theme::bar(p)).into()
    }

    /// The page and zoom controls, a bar that floats over the bottom of the preview.
    fn viewer_controls(&self, p: &Palette, alpha: f32) -> Element<'_, Message> {
        // every colour of the bar scaled by `alpha`, so it comes in and goes out gradually
        let fade = |c: Color| Color { a: c.a * alpha, ..c };
        let p = Palette { fg: fade(p.fg), dim: fade(p.dim), bg: fade(p.elevated), border: fade(p.border), hover: fade(p.hover), ..*p };
        let doc = self.doc();
        let step = |icon: &'static [u8], label: Key, message: Message| {
            theme::icon_tipped(p, icon, i18n::t(label), Some(message), 6.0, iced::widget::tooltip::Position::Top)
        };
        let bar = row![
            step(theme::action!("page-previous"), Key::PreviousPage, Message::Page(false)),
            text(format!("{} / {}", doc.preview.current_page(), doc.preview.page_count()))
                .size(13)
                .color(p.fg)
                .width(Length::Fixed(60.0))
                .align_x(Center),
            step(theme::action!("page-next"), Key::NextPage, Message::Page(true)),
            Space::new().width(10),
            step(theme::action!("zoom-out"), Key::ZoomOut, Message::Zoom(preview::Message::ZoomOut)),
            button(text(format!("{}%", doc.preview.zoom_percent())).size(13).color(p.fg).width(Fill).align_x(Center))
                .padding([2, 6])
                .width(Length::Fixed(56.0))
                .on_press(Message::Zoom(preview::Message::ZoomFit))
                .style(theme::link(p)),
            step(theme::action!("zoom-in"), Key::ZoomIn, Message::Zoom(preview::Message::ZoomIn)),
        ]
        .align_y(Center);
        let pill = container(bar).padding([4, 10]).style(move |_| container::Style {
            background: Some(p.bg.into()),
            border: iced::Border { color: p.border, width: 1.0, radius: 8.0.into() },
            ..container::Style::default()
        });
        let pill = iced::widget::mouse_area(pill).on_enter(Message::OverControls(true)).on_exit(Message::OverControls(false));
        container(theme::halo(pill, 8.0, alpha)).width(Fill).height(Fill).padding(12).align_x(Center).align_y(iced::alignment::Vertical::Bottom).into()
    }

    fn status_bar(&self, p: &Palette) -> Element<'_, Message> {
        let p = *p;
        let doc = self.doc();
        let (line, column) = doc.cursor_position();
        // the result of the last compilation or action, as an icon before its words
        let result: Element<'_, Message> = if doc.status.is_empty() {
            Space::new().into()
        } else if doc.status_error {
            theme::glyph(theme::action!("failure"), p.error)
        } else {
            theme::glyph(theme::action!("success"), p.dim)
        };
        let bar = row![
            theme::icon_tipped(p, theme::action!("help"), i18n::t(Key::Shortcuts), Some(Message::ShowHelp), 10.0, iced::widget::tooltip::Position::Top),
            result,
            text(&doc.status).size(13).color(if doc.status_error { p.error } else { p.dim }),
            Space::new().width(Fill),
            text(format!("Ln {line}, Col {column}")).size(13).color(p.dim).width(Length::Fixed(110.0)).align_x(iced::alignment::Horizontal::Right),
        ]
        .spacing(10)
        .align_y(Center)
        .padding(iced::Padding { right: 12.0, ..iced::Padding::ZERO });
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

/// Opens an address with the system's own program for it. A failure is not worth a message: the
/// user sees nothing open.
fn open_url(address: &str) {
    let _ = std::process::Command::new("xdg-open").arg(address).spawn();
}

/// The look of the dividers of a pane grid.
fn split_style(p: Palette) -> impl Fn(&iced::Theme) -> pane_grid::Style {
    move |_| pane_grid::Style {
        hovered_region: pane_grid::Highlight { background: p.hover.into(), border: iced::Border::default() },
        picked_split: pane_grid::Line { color: p.dim, width: 2.0 },
        hovered_split: pane_grid::Line { color: p.dim, width: 2.0 },
    }
}

/// A button with no box of its own: the tab around it is what changes.
fn bare(p: Palette) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, _| button::Style { background: None, text_color: p.fg, border: iced::border::rounded(0), ..button::Style::default() }
}

/// A plain block of colour.
/// The system's accent colour now and whenever the user changes it.
fn accent_changes() -> impl iced::futures::Stream<Item = Message> {
    use iced::futures::StreamExt;
    mundy::Preferences::stream(mundy::Interest::AccentColor).map(|preferences| {
        Message::Accent(preferences.accent_color.0.map(|c| iced::Color::from_rgb(c.red as f32, c.green as f32, c.blue as f32)))
    })
}

fn flat(color: iced::Color) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style { background: Some(color.into()), ..container::Style::default() }
}

/// `content` over a one-pixel line at its foot, in `foot`; together `height` tall.
fn footed<'a>(content: Element<'a, Message>, foot: iced::Color, height: f32) -> Element<'a, Message> {
    column![
        container(content).height(Length::Fixed(height - 1.0)).center_y(height - 1.0),
        container(Space::new().height(1)).width(Fill).style(flat(foot)),
    ]
    .into()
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
        KeyPress::Named(Named::F1) => return Some(Message::ShowHelp),
        KeyPress::Named(Named::F3) => {
            return Some(if modifiers.shift() { Message::FindPrevious } else { Message::FindNext });
        }
        KeyPress::Named(Named::Tab) if modifiers.control() => return Some(Message::CycleTab(!modifiers.shift())),
        _ => {}
    }
    let KeyPress::Character(c) = key else { return None };
    // Alt+Z, as in VS Code
    if modifiers.alt() && !modifiers.command() && c.eq_ignore_ascii_case("z") {
        return Some(Message::ToggleWrap);
    }
    if !modifiers.command() {
        return None;
    }
    let shift = modifiers.shift();
    match (c.to_lowercase().as_str(), shift) {
        ("o", false) => Some(Message::Open),
        ("t" | "n", false) => Some(Message::NewTab),
        ("w", false) => Some(Message::CloseActive),
        ("f", false) => Some(Message::FindOpen),
        ("g", false) => Some(Message::GotoOpen),
        ("q", false) => Some(Message::Quit),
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

async fn pick_folder() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new().pick_folder().await.map(|f| f.path().to_path_buf())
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
        assert!(matches!(press("o", Modifiers::COMMAND), Some(Message::Open)));
        assert!(matches!(press("s", Modifiers::COMMAND), Some(Message::Save)));
        assert!(matches!(press("S", Modifiers::COMMAND | Modifiers::SHIFT), Some(Message::SaveAs)));
        assert!(matches!(press("L", Modifiers::COMMAND | Modifiers::SHIFT), Some(Message::ToggleLog)));
        assert!(matches!(press(",", Modifiers::COMMAND), Some(Message::ShowPreferences)));
        assert!(matches!(press("z", Modifiers::ALT), Some(Message::ToggleWrap)));
        assert!(press("z", Modifiers::empty()).is_none());
        assert!(matches!(press("=", Modifiers::COMMAND), Some(Message::Zoom(preview::Message::ZoomIn))));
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
        // a question is open, and nothing else goes through until it is answered
        assert!(matches!(app.modal, Some(Modal::Unsaved { .. })));
        let _ = app.update(Message::NewTab);
        assert_eq!(app.docs.len(), 1);
        let _ = app.update(Message::Ask(Answer::Cancel));
        assert_eq!(app.docs.len(), 1);
        let _ = app.update(Message::CloseTab(id));
        let _ = app.update(Message::Ask(Answer::Discard));
        assert_eq!(app.docs.len(), 1);
        assert!(app.doc().is_blank() && app.doc().id != id);
    }

    #[test]
    fn a_plain_letter_is_typing_and_not_a_shortcut() {
        assert!(press("s", Modifiers::empty()).is_none());
        assert!(press("o", Modifiers::SHIFT).is_none());
        assert!(press("k", Modifiers::COMMAND).is_none());
    }

    #[test]
    fn a_narrow_window_stacks_the_panes_and_the_preview_takes_its_whole_width() {
        let (mut app, _) = App::new(None);
        let _ = app.update(Message::Window(1000.0));
        assert!(!app.stacked);
        let _ = app.update(Message::Window(600.0));
        assert!(app.stacked);
        let _ = app.update(Message::Window(1000.0));
        assert!(!app.stacked);
    }
}
