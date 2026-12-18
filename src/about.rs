// SPDX-License-Identifier: GPL-3.0-or-later
//! The About screen: what Myne is, who made it, and where to find it.

use iced::widget::{button, column, container, row, svg, text};
use iced::{Center, Element, Fill};

use crate::i18n::{self, Key};
use crate::theme::{self, Palette};

pub const WEBSITE: &str = "https://github.com/MawCeron/myne";
/// The manual of the mom macros, the help for what is typed in the editor.
pub const MOM_DOCS: &str = "https://www.schaffter.ca/mom/";
pub const ISSUES: &str = "https://github.com/MawCeron/myne/issues";

/// The screen. `back` leaves it; `open` is what a link says, with its address.
pub fn view<'a, M: Clone + 'a>(p: &Palette, back: M, open: fn(&'static str) -> M) -> Element<'a, M> {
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
    .width(96)
    .height(96);
    let link = |key: Key, address: &'static str| {
        button(text(i18n::t(key)).size(13)).padding([4, 12]).on_press(open(address)).style(theme::link(p))
    };
    let fact = |key: Key, value: &'static str| {
        row![text(i18n::t(key)).size(13).color(p.dim).width(110), text(value).size(13)].spacing(12)
    };
    let page = column![
        icon,
        text("Myne").size(24),
        text(format!("{} {}", i18n::t(Key::Version), env!("CARGO_PKG_VERSION"))).size(13).color(p.dim),
        text(i18n::t(Key::AboutText)).size(13).align_x(Center).width(380),
        theme::rule(p),
        column![
            fact(Key::Developer, "Mauricio Cerón Medina"),
            fact(Key::License, "GPL-3.0-or-later"),
        ]
        .spacing(8),
        theme::rule(p),
        row![link(Key::MomDocs, MOM_DOCS), link(Key::Website, WEBSITE), link(Key::ReportIssue, ISSUES)].spacing(8),
        text("© 2026 Calmécac.dev").size(12).color(p.dim),
    ]
    .spacing(16)
    .align_x(Center)
    .width(380);
    column![top, container(page).padding(32).center_x(Fill).height(Fill)].into()
}
