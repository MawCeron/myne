// SPDX-License-Identifier: GPL-3.0-or-later
//! The window: a toolbar over the text of the document.

use std::io;
use std::path::{Path, PathBuf};

use gettextrs::gettext;
use iced::theme::Mode;
use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Element, Subscription, Task};

use crate::code_view::{self, Document, Editor};
use crate::editor;
use crate::theme::{self, Palette};

pub struct App {
    path: Option<PathBuf>,
    editor: Editor,
    dirty: bool,
    status: String,
    mode: Mode,
    /// Scroll offset and size of the text area, `(x, y, width, height)`.
    viewport: (f32, f32, f32, f32),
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
}

impl App {
    pub fn new(path: Option<PathBuf>) -> (Self, Task<Message>) {
        let app = Self {
            path: None,
            editor: Editor::new(Document::new()),
            dirty: false,
            status: String::new(),
            mode: Mode::None,
            viewport: (0.0, 0.0, 0.0, 0.0),
        };
        let open = path.map_or_else(Task::none, |p| Task::done(Message::Opened(Some(p))));
        (app, Task::batch([open, iced::system::theme().map(Message::ThemeChanged)]))
    }

    pub fn title(&self) -> String {
        let name = self
            .path
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(|| gettext("Untitled"), |n| n.to_string_lossy().into_owned());
        format!("{}{name} - Myne", if self.dirty { "• " } else { "" })
    }

    pub fn theme(&self) -> iced::Theme {
        theme::theme(self.mode)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        iced::system::theme_changes().map(Message::ThemeChanged)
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
                        let read = std::fs::read_to_string(&path).map_err(|e| e.to_string());
                        (path, read)
                    },
                    |(path, read)| Message::Loaded(path, read),
                );
            }
            Message::Loaded(path, Ok(text)) => {
                self.editor = Editor::new(Document::from_text(&text));
                self.path = Some(path);
                self.dirty = false;
                self.status.clear();
                return iced::widget::operation::scroll_to(
                    editor::scroll_id(),
                    scrollable::AbsoluteOffset { x: Some(0.0), y: Some(0.0) },
                );
            }
            Message::Loaded(path, Err(error)) => {
                self.status = gettext("could not read {path}: {error}")
                    .replace("{path}", &path.display().to_string())
                    .replace("{error}", &error);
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
            Message::Saved(Ok(())) => {}
            Message::Saved(Err(error)) => {
                // The text did not reach the disk: it is still unsaved.
                self.dirty = true;
                self.status = error;
            }
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let p = Palette::of(self.mode);
        let toolbar = row![
            button(text(gettext("Open"))).on_press(Message::Open),
            button(text(gettext("Save"))).on_press(Message::Save),
        ]
        .spacing(8);
        column![
            container(toolbar).padding(8),
            editor::view(&self.editor, &p, true, true),
            container(text(&self.status).size(13)).padding(8),
        ]
        .into()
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

    fn save_to(&mut self, path: PathBuf) -> Task<Message> {
        // The whole text is written, so the document counts as clean from here; a failure
        // puts the mark back.
        let mut bytes = Vec::new();
        let _ = self.editor.document().write_to(&mut bytes);
        self.path = Some(path.clone());
        self.dirty = false;
        self.status.clear();
        Task::perform(
            async move { write_atomic(&path, &bytes).map_err(|e| (path, e)) },
            |result| {
                Message::Saved(result.map_err(|(path, error)| {
                    gettext("could not write {path}: {error}")
                        .replace("{path}", &path.display().to_string())
                        .replace("{error}", &error.to_string())
                }))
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

async fn pick_open() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new().pick_file().await.map(|f| f.path().to_path_buf())
}

async fn pick_save(name: String) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new().set_file_name(name).save_file().await.map(|f| f.path().to_path_buf())
}
