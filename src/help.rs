// SPDX-License-Identifier: GPL-3.0-or-later
//! The list of keyboard shortcuts.

use iced::widget::{column, container, row, scrollable, text};
use iced::{Center, Element, Fill};

use crate::i18n::{self, Key};
use crate::theme::{self, Palette};

/// Shortcuts of the application, as shown: the keys and what they do.
pub const SHORTCUTS: &[(&str, Key)] = &[
    ("Ctrl+N / Ctrl+T", Key::New),
    ("Ctrl+O", Key::Open),
    ("Ctrl+S", Key::Save),
    ("Ctrl+Shift+S", Key::SaveAs),
    ("Ctrl+W", Key::CloseTab),
    ("Ctrl+Tab", Key::NextTab),
    ("Ctrl+Shift+Tab", Key::PreviousTab),
    ("Ctrl+F", Key::Find),
    ("F3", Key::FindNext),
    ("Shift+F3", Key::FindPrevious),
    ("Ctrl+G", Key::GoToLine),
    ("F5", Key::Compile),
    ("Ctrl+Shift+L", Key::Log),
    ("Ctrl++", Key::ZoomIn),
    ("Ctrl+-", Key::ZoomOut),
    ("Ctrl+0", Key::ZoomFit),
    ("Ctrl+,", Key::Preferences),
    ("F1", Key::Shortcuts),
    ("Ctrl+Q", Key::Quit),
];

/// The screen; `back` is what its Back button says.
pub fn view<'a, M: Clone + 'a>(p: &Palette, back: M) -> Element<'a, M> {
    let p = *p;
    let top = container(
        row![theme::icon(p, theme::action!("back"), i18n::t(Key::Back), Some(back)), text(i18n::t(Key::Shortcuts)).size(13)]
            .spacing(2)
            .align_y(Center),
    )
    .height(32)
    .center_y(32)
    .width(Fill)
    .style(theme::bar(p));
    let mut list = column![].spacing(10);
    for &(keys, what) in SHORTCUTS {
        list = list.push(
            row![
                text(keys).size(13).color(p.dim).width(190),
                text(i18n::t(what)).size(13),
            ]
            .spacing(12),
        );
    }
    column![top, container(scrollable(list)).padding(32).center_x(Fill).height(Fill)].into()
}
