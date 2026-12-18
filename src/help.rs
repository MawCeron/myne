// SPDX-License-Identifier: GPL-3.0-or-later
//! The list of keyboard shortcuts, by section.

use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Center, Element, Fill};

use crate::editor;
use crate::i18n::{self, Key};
use crate::theme::{self, Palette};

/// What a key combination does: one or more ways to press it, each a list of keys.
type Entry = (&'static [&'static [&'static str]], Key);

struct Section {
    title: Key,
    entries: &'static [Entry],
}

const FILES: Section = Section {
    title: Key::SectionFiles,
    entries: &[
        (&[&["Ctrl", "N"], &["Ctrl", "T"]], Key::New),
        (&[&["Ctrl", "O"]], Key::Open),
        (&[&["Ctrl", "S"]], Key::Save),
        (&[&["Ctrl", "Shift", "S"]], Key::SaveAs),
        (&[&["Ctrl", "W"]], Key::CloseTab),
        (&[&["Ctrl", "Tab"]], Key::NextTab),
        (&[&["Ctrl", "Shift", "Tab"]], Key::PreviousTab),
    ],
};

const SEARCH: Section = Section {
    title: Key::SectionSearch,
    entries: &[
        (&[&["Ctrl", "F"]], Key::Find),
        (&[&["F3"]], Key::FindNext),
        (&[&["Shift", "F3"]], Key::FindPrevious),
        (&[&["Ctrl", "G"]], Key::GoToLine),
    ],
};

const OUTPUT: Section = Section {
    title: Key::SectionOutput,
    entries: &[
        (&[&["F5"]], Key::Compile),
        (&[&["Ctrl", "Shift", "L"]], Key::Log),
        (&[&["Ctrl", "+"]], Key::ZoomIn),
        (&[&["Ctrl", "-"]], Key::ZoomOut),
        (&[&["Ctrl", "0"]], Key::ZoomFit),
    ],
};

const EDITING: Section = Section {
    title: Key::SectionEditing,
    entries: &[
        (&[&["Ctrl", "Z"]], Key::Undo),
        (&[&["Ctrl", "Y"], &["Ctrl", "Shift", "Z"]], Key::Redo),
        (&[&["Ctrl", "A"]], Key::SelectAll),
        (&[&["Ctrl", "C"]], Key::Copy),
        (&[&["Ctrl", "X"]], Key::Cut),
        (&[&["Ctrl", "V"]], Key::Paste),
        (&[&["Ctrl", "←"], &["Ctrl", "→"]], Key::MoveByWord),
        (&[&["Ctrl", "Backspace"], &["Ctrl", "Delete"]], Key::DeleteWord),
        (&[&["Ctrl", "Home"], &["Ctrl", "End"]], Key::DocumentEnds),
        (&[&["Alt", "Z"]], Key::WrapLines),
    ],
};

const APP: Section = Section {
    title: Key::SectionApp,
    entries: &[
        (&[&["Ctrl", ","]], Key::Preferences),
        (&[&["F1"]], Key::Shortcuts),
        (&[&["Esc"]], Key::Back),
        (&[&["Ctrl", "Q"]], Key::Quit),
    ],
};

/// The key as it is printed on a keyboard of this system.
fn label(key: &str) -> &str {
    if cfg!(target_os = "macos") && key == "Ctrl" { "⌘" } else { key }
}

/// One key, drawn like a key.
fn cap<'a, M: 'a>(key: &str, p: Palette) -> Element<'a, M> {
    container(text(label(key).to_owned()).size(12).font(editor::FONT))
        .padding([2, 7])
        .style(move |_| container::Style {
            background: Some(p.surface.into()),
            border: iced::Border { color: p.border, width: 1.0, radius: 3.0.into() },
            ..container::Style::default()
        })
        .into()
}

fn combo<'a, M: 'a>(keys: &[&str], p: Palette) -> Element<'a, M> {
    let mut caps = row![].spacing(3).align_y(Center);
    for key in keys {
        caps = caps.push(cap(key, p));
    }
    caps.into()
}

fn section<'a, M: 'a>(section: &Section, p: Palette) -> Element<'a, M> {
    let mut list = column![
        text(i18n::t(section.title)).size(12).color(p.dim),
        theme::rule(p),
    ]
    .spacing(8);
    for &(combos, what) in section.entries {
        let mut keys = row![].spacing(8).align_y(Center);
        for (i, keys_of_one) in combos.iter().enumerate() {
            if i > 0 {
                keys = keys.push(text("/").size(12).color(p.dim));
            }
            keys = keys.push(combo(keys_of_one, p));
        }
        list = list.push(row![text(i18n::t(what)).size(13).width(Fill), keys].align_y(Center).height(26));
    }
    list.into()
}

/// The screen; `back` is what its Back button says and `about` what the link to About says.
pub fn view<'a, M: Clone + 'a>(p: &Palette, back: M, about: M) -> Element<'a, M> {
    let p = *p;
    let top = container(
        row![
            theme::icon(p, theme::action!("back"), i18n::t(Key::Back), Some(back)),
            text(i18n::t(Key::Shortcuts)).size(13),
            iced::widget::Space::new().width(Fill),
            button(text(i18n::t(Key::AboutMyne)).size(13)).padding([0, 12]).on_press(about).style(theme::link(p)),
        ]
        .spacing(2)
        .align_y(Center),
    )
    .height(32)
    .center_y(32)
    .width(Fill)
    .style(theme::bar(p));
    // two columns when the window has the room, one when it does not
    let body = iced::widget::responsive(move |size| {
        let page: Element<'_, M> = if size.width >= 960.0 {
            let left = column![section(&FILES, p), section(&SEARCH, p), section(&OUTPUT, p)].spacing(28).width(400);
            let right = column![section(&EDITING, p), section(&APP, p)].spacing(28).width(400);
            row![left, right].spacing(48).into()
        } else {
            column![section(&FILES, p), section(&SEARCH, p), section(&OUTPUT, p), section(&EDITING, p), section(&APP, p)]
                .spacing(28)
                .max_width(460)
                .into()
        };
        scrollable(container(page).padding(32).center_x(Fill)).height(Fill).into()
    });
    column![top, body].into()
}
