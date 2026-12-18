// SPDX-License-Identifier: GPL-3.0-or-later
//! The About screen: what Myne is, who made it, and where to find it.

use iced::widget::{button, column, container, row, scrollable, svg, text};
use iced::{Center, Element, Fill};

use crate::i18n::{self, Key};
use crate::theme::{self, Palette};

pub const WEBSITE: &str = "https://mawceron.dev/myne";
/// The manual of the mom macros, the help for what is typed in the editor.
pub const MOM_DOCS: &str = "https://www.schaffter.ca/mom/";
pub const ISSUES: &str = "https://github.com/MawCeron/myne/issues";

/// The screen. `back` leaves it; `open` is what a link says, with its address; `copy` puts the version
/// on the clipboard.
pub fn view<'a, M: Clone + 'a>(p: &Palette, back: M, open: fn(&'static str) -> M, copy: M) -> Element<'a, M> {
    let p = *p;
    let top = container(
        row![theme::icon(p, theme::action!("back"), i18n::t(Key::Back), Some(back)), text(i18n::t(Key::AboutMyne)).size(13)]
            .spacing(2)
            .align_y(Center),
    )
    .height(32)
    .center_y(32)
    .width(Fill)
    .style(theme::bar(p));
    let icon = svg(svg::Handle::from_memory(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/icons/hicolor/scalable/apps/dev.calmecac.Myne.svg"
    ))))
    .width(72)
    .height(72);
    // a compact button with a thin outline and a small icon before its words
    let link = |icon: &'static [u8], key: Key, address: &'static str| {
        button(row![theme::glyph(icon, p.fg), text(i18n::t(key)).size(13)].spacing(6).align_y(Center))
            .padding([5, 10])
            .on_press(open(address))
            .style(move |_, status| button::Style {
                background: matches!(status, button::Status::Hovered | button::Status::Pressed).then(|| p.hover.into()),
                text_color: p.fg,
                border: iced::Border { color: p.border, width: 1.0, radius: 6.0.into() },
                ..button::Style::default()
            })
    };
    let version = format!("{} {}", i18n::t(Key::Version), env!("CARGO_PKG_VERSION"));
    let card = column![
        icon,
        text("Myne").size(22),
        text(i18n::t(Key::AboutText)).size(13).align_x(Center).color(p.dim),
        row![
            text(version).size(13).color(p.dim),
            theme::icon_padded(p, theme::action!("copy"), i18n::t(Key::Copy), Some(copy), 6.0),
        ]
        .spacing(2)
        .align_y(Center),
        row![
            link(theme::action!("docs"), Key::MomDocs, MOM_DOCS),
            link(theme::action!("language"), Key::Website, WEBSITE),
            link(theme::action!("issue"), Key::ReportIssue, ISSUES),
        ]
        .spacing(8),
        theme::rule(p),
        text("© 2026 Mauricio Cerón Medina · GPL-3.0-or-later").size(12).color(p.dim),
    ]
    .spacing(14)
    .align_x(Center);
    let card = container(card).padding([24, 24]).max_width(520).style(move |_| container::Style {
        background: Some(p.elevated.into()),
        border: iced::Border { color: p.border, width: 1.0, radius: 10.0.into() },
        ..container::Style::default()
    });
    column![top, container(
            scrollable(container(card).padding(32).center_x(Fill))
                .direction(scrollable::Direction::Vertical(theme::rail()))
                .style(move |_, status| theme::thin(&p, status)),
        )
        .height(Fill)
        .center_y(Fill)].into()
}
