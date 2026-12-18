// SPDX-License-Identifier: GPL-3.0-or-later
//! The text area inside a scrollable, and where to scroll to keep the cursor in view.

use iced::widget::{Id, scrollable};
use iced::{Element, Font, Length, border};

use crate::app::Message;
use crate::code_view::{CodeView, Editor, Style, widget::PAD as VIEW_PAD};
use crate::syntax::Syntax;
use crate::theme::Palette;

pub const FONT_SIZE: f32 = 15.0;
pub const LINE_HEIGHT: f32 = 21.0;
/// The width of a column: Fira Code is 0.6 em wide.
pub const CHAR_WIDTH: f32 = FONT_SIZE * 0.6;
/// Space around the text, inside the scrolled area.
pub const PAD: f32 = VIEW_PAD;
const SCROLLBAR: f32 = 8.0;

pub const FONT: Font = Font::with_name("Fira Code");

pub fn scroll_id() -> Id {
    Id::new("editor-scroll")
}

/// Where to scroll so a row is visible, or `None` if it already is.
pub fn follow_target(row: usize, top: f32, height: f32) -> Option<f32> {
    let row_top = row as f32 * LINE_HEIGHT;
    if row_top < top {
        Some(row_top)
    } else if PAD + row_top + LINE_HEIGHT + PAD > top + height {
        Some(PAD + row_top + LINE_HEIGHT + PAD - height)
    } else {
        None
    }
}

/// Where to scroll sideways so the cursor, `x` pixels into the content, stays visible.
pub fn follow_x(x: f32, column: f32, left: f32, width: f32) -> Option<f32> {
    if x < left {
        Some((x - PAD).max(0.0))
    } else if x + column + PAD > left + width {
        Some(x + column + PAD - width)
    } else {
        None
    }
}

/// Where to scroll to put a row in the middle of the view, or `None` if it is already visible: a jump
/// to a far line should land with room around it, not at the edge.
pub fn center_target(row: usize, top: f32, height: f32) -> Option<f32> {
    follow_target(row, top, height)?;
    let middle = PAD + row as f32 * LINE_HEIGHT + LINE_HEIGHT / 2.0;
    Some((middle - height / 2.0).max(0.0))
}

fn style(p: &Palette) -> Style {
    Style {
        text: p.fg,
        cursor: p.fg,
        selection: p.selection,
        gutter_text: p.dim,
        gutter_background: p.surface,
        // no highlighting yet: every kind of span reads as plain text
        kinds: [p.fg; 6],
    }
}

/// `keys`: the text area takes the keyboard (not while a field above it does).
pub fn view<'a>(editor: &'a Editor, p: &Palette, wrap: bool, gutter: bool, keys: bool) -> Element<'a, Message> {
    let p = *p;
    let code = CodeView::new(editor, FONT, FONT_SIZE, LINE_HEIGHT, style(&p), Message::Edit)
        .syntax(Syntax::Plain)
        .wrap(wrap)
        .gutter(gutter)
        .accepts_keys(keys);
    iced::widget::container(
        scrollable(code)
            .id(scroll_id())
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(if wrap {
                // the bar takes its own strip instead of floating over the end of the rows
                scrollable::Direction::Vertical(rail().spacing(4))
            } else {
                scrollable::Direction::Both { vertical: rail(), horizontal: rail() }
            })
            .on_scroll(|v| Message::Scrolled {
                x: v.absolute_offset().x,
                y: v.absolute_offset().y,
                width: v.bounds().width,
                height: v.bounds().height,
            })
            .style(move |_, status| thin(&p, status)),
    )
    .style(move |_| iced::widget::container::Style {
        background: Some(p.bg.into()),
        ..Default::default()
    })
    .into()
}

fn rail() -> scrollable::Scrollbar {
    // a margin so the thumb does not touch the divider and read as part of the preview beside it
    scrollable::Scrollbar::new().width(SCROLLBAR).scroller_width(SCROLLBAR - 3.0).margin(1)
}

/// The rail is invisible until the pointer is over the editor.
fn thin(p: &Palette, status: scrollable::Status) -> scrollable::Style {
    let shown = !matches!(status, scrollable::Status::Active { .. });
    let rail = scrollable::Rail {
        background: None,
        border: border::rounded(0),
        scroller: scrollable::Scroller {
            // darker than the panels around it in both themes, so it reads as a thumb and not as a panel
            background: if shown { iced::Color { a: 0.55, ..p.dim } } else { iced::Color::TRANSPARENT }.into(),
            border: border::rounded(2),
        },
    };
    scrollable::Style {
        container: iced::widget::container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: p.bg.into(),
            border: border::rounded(0),
            shadow: iced::Shadow::default(),
            icon: p.dim,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visible_row_needs_no_scroll() {
        assert_eq!(follow_target(3, 0.0, 400.0), None);
    }

    #[test]
    fn a_row_above_the_view_scrolls_up_to_it() {
        assert_eq!(follow_target(2, 300.0, 400.0), Some(2.0 * LINE_HEIGHT));
    }

    #[test]
    fn a_row_below_the_view_scrolls_it_to_the_bottom_edge() {
        let target = follow_target(100, 0.0, 400.0).unwrap();
        assert_eq!(target, PAD + 101.0 * LINE_HEIGHT + PAD - 400.0);
    }

    #[test]
    fn a_far_row_goes_to_the_middle_and_a_visible_one_stays() {
        assert_eq!(center_target(3, 0.0, 400.0), None);
        let target = center_target(500, 0.0, 400.0).unwrap();
        // the row ends up halfway down the view
        let row_middle = PAD + 500.0 * LINE_HEIGHT + LINE_HEIGHT / 2.0;
        assert_eq!(row_middle - target, 200.0);
        // near the top, it cannot go above the start
        assert_eq!(center_target(5, 2000.0, 400.0), Some(0.0_f32.max(PAD + 5.0 * LINE_HEIGHT + LINE_HEIGHT / 2.0 - 200.0)));
    }

    #[test]
    fn the_view_follows_the_cursor_sideways() {
        assert_eq!(follow_x(100.0, 9.0, 0.0, 400.0), None);
        assert_eq!(follow_x(900.0, 9.0, 0.0, 400.0), Some(900.0 + 9.0 + PAD - 400.0));
        assert_eq!(follow_x(50.0, 9.0, 300.0, 400.0), Some(50.0 - PAD));
    }
}
