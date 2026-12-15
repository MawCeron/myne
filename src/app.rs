// SPDX-License-Identifier: GPL-3.0-or-later
//! The window: a toolbar over the text of the document.

use std::io;
use std::path::{Path, PathBuf};

use gettextrs::gettext;
use iced::widget::{button, column, container, row, text, text_editor};
use iced::{Element, Fill, Task};

pub struct App {
    path: Option<PathBuf>,
    content: text_editor::Content,
    dirty: bool,
    status: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    Edit(text_editor::Action),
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
            content: text_editor::Content::new(),
            dirty: false,
            status: String::new(),
        };
        let task = path.map_or_else(Task::none, |p| Task::done(Message::Opened(Some(p))));
        (app, task)
    }

    pub fn title(&self) -> String {
        let name = self
            .path
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(|| gettext("Untitled"), |n| n.to_string_lossy().into_owned());
        format!("{}{name} - Myne", if self.dirty { "• " } else { "" })
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Edit(action) => {
                self.dirty |= action.is_edit();
                self.content.perform(action);
                Task::none()
            }
            Message::Open => Task::perform(pick_open(), Message::Opened),
            Message::Opened(None) => Task::none(),
            Message::Opened(Some(path)) => Task::perform(
                async move {
                    let read = std::fs::read_to_string(&path).map_err(|e| e.to_string());
                    (path, read)
                },
                |(path, read)| Message::Loaded(path, read),
            ),
            Message::Loaded(path, Ok(text)) => {
                self.content = text_editor::Content::with_text(&text);
                self.path = Some(path);
                self.dirty = false;
                self.status.clear();
                Task::none()
            }
            Message::Loaded(path, Err(error)) => {
                self.status = gettext("could not read {path}: {error}")
                    .replace("{path}", &path.display().to_string())
                    .replace("{error}", &error);
                Task::none()
            }
            Message::Save => match self.path.clone() {
                Some(path) => self.save_to(path),
                None => self.update(Message::SaveAs),
            },
            Message::SaveAs => {
                let name = self
                    .path
                    .as_deref()
                    .and_then(Path::file_name)
                    .map_or_else(|| "document.mom".into(), |n| n.to_string_lossy().into_owned());
                Task::perform(pick_save(name), Message::SavePicked)
            }
            Message::SavePicked(None) => Task::none(),
            Message::SavePicked(Some(path)) => self.save_to(path),
            Message::Saved(Ok(())) => Task::none(),
            Message::Saved(Err(error)) => {
                // The text did not reach the disk: it is still unsaved.
                self.dirty = true;
                self.status = error;
                Task::none()
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let toolbar = row![
            button(text(gettext("Open"))).on_press(Message::Open),
            button(text(gettext("Save"))).on_press(Message::Save),
        ]
        .spacing(8);
        let editor = text_editor(&self.content)
            .on_action(Message::Edit)
            .height(Fill);
        column![
            container(toolbar).padding(8),
            container(editor).padding([0, 8]).height(Fill),
            container(text(&self.status).size(13)).padding(8),
        ]
        .into()
    }

    fn save_to(&mut self, path: PathBuf) -> Task<Message> {
        // The whole text is written, so the document counts as clean from here; a failure
        // puts the mark back.
        let text = self.content.text();
        self.path = Some(path.clone());
        self.dirty = false;
        self.status.clear();
        Task::perform(
            async move { write_atomic(&path, text.as_bytes()).map_err(|e| (path, e)) },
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
    rfd::AsyncFileDialog::new()
        .pick_file()
        .await
        .map(|f| f.path().to_path_buf())
}

async fn pick_save(name: String) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_file_name(name)
        .save_file()
        .await
        .map(|f| f.path().to_path_buf())
}
