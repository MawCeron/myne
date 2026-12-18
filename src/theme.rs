// SPDX-License-Identifier: GPL-3.0-or-later
//! Colours and the few widget styles Myne uses: flat, square, one-pixel borders, greys.
//!
//! The greys are the steps of the palette (oklch lightness 91, 77, 63, 49, 36, 22 and 88 %, no
//! chroma) as sRGB. The surfaces between two steps are mixes of the two nearest, and only the error
//! and warning colours leave the greys: they have to be told apart from text.

use iced::theme::Mode;
use iced::overlay::menu;
use iced::widget::{button, checkbox, container, pick_list, svg, text, text_input, tooltip};
use iced::{Border, Color, Element, Theme, border};

/// The bytes of one of the icons in `data/icons/hicolor/scalable/actions`.
macro_rules! action {
    ($name:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/icons/hicolor/scalable/actions/myne-", $name, "-symbolic.svg"))
    };
}
pub(crate) use action;

const G10: Color = Color::from_rgb8(0xe1, 0xe1, 0xe1);
const G20: Color = Color::from_rgb8(0xb4, 0xb4, 0xb4);
const G30: Color = Color::from_rgb8(0x89, 0x89, 0x89);
const G40: Color = Color::from_rgb8(0x60, 0x60, 0x60);
const G50: Color = Color::from_rgb8(0x3d, 0x3d, 0x3d);
const G60: Color = Color::from_rgb8(0x1b, 0x1b, 0x1b);
const SOURCE: Color = Color::from_rgb8(0xd7, 0xd7, 0xd7);

fn mix(a: Color, b: Color, t: f32) -> Color {
    let channel = |a: f32, b: f32| a + (b - a) * t;
    Color::from_rgb(channel(a.r, b.r), channel(a.g, b.g), channel(a.b, b.b))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// The text area and the page of the app.
    pub bg: Color,
    /// Bars and panels.
    pub surface: Color,
    pub fg: Color,
    pub dim: Color,
    pub border: Color,
    pub hover: Color,
    pub selection: Color,
    pub error: Color,
    pub warning: Color,
}

impl Palette {
    /// `Mode::None` (the system gave no answer) is dark.
    pub fn of(mode: Mode) -> Palette {
        match mode {
            Mode::Light => Palette {
                bg: mix(G10, Color::WHITE, 0.6),
                surface: G10,
                fg: G60,
                dim: G40,
                border: G20,
                hover: SOURCE,
                selection: G20,
                error: Color::from_rgb8(0xb3, 0x26, 0x1e),
                warning: Color::from_rgb8(0x8a, 0x5a, 0x00),
            },
            Mode::Dark | Mode::None => Palette {
                bg: G60,
                surface: mix(G60, G50, 0.45),
                fg: G10,
                dim: G20,
                border: G50,
                hover: mix(G60, G50, 0.7),
                selection: G40,
                error: Color::from_rgb8(0xe8, 0x78, 0x80),
                warning: Color::from_rgb8(0xd9, 0xa4, 0x41),
            },
        }
    }

    /// A one-pixel square border.
    pub fn edge(&self) -> Border {
        Border { color: self.border, width: 1.0, radius: 0.0.into() }
    }
}

/// The theme the stock widgets (checkbox, text input, pick list, scroll bars) take their colours from.
pub fn theme(mode: Mode) -> Theme {
    let p = Palette::of(mode);
    Theme::custom(
        "Myne",
        iced::theme::Palette {
            background: p.bg,
            text: p.fg,
            primary: if mode == Mode::Light { G40 } else { G30 },
            success: p.dim,
            warning: p.warning,
            danger: p.error,
        },
    )
}

/// A bar or a panel: the surface colour with a one-pixel edge.
pub fn bar(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.surface.into()),
        border: p.edge(),
        ..container::Style::default()
    }
}

/// A button that is only text until the pointer is over it.
pub fn link(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: matches!(status, button::Status::Hovered | button::Status::Pressed).then(|| p.hover.into()),
        text_color: if status == button::Status::Disabled { Color { a: 0.5, ..p.dim } } else { p.fg },
        border: border::rounded(0),
        ..button::Style::default()
    }
}

/// A faint dark halo around a floating panel with rounded corners of `radius`; `strength` (0 to 1) fades it. The renderer's blurred shadow
/// paints over what is behind and leaves a dark smear, so the halo is one rounded layer behind the panel.
pub fn halo<'a, M: 'a>(panel: impl Into<Element<'a, M>>, radius: f32, strength: f32) -> Element<'a, M> {
    container(panel)
        .padding(3)
        .style(move |_| container::Style {
            background: Some(Color { a: 0.12 * strength, ..Color::BLACK }.into()),
            border: border::rounded(radius + 3.0),
            ..container::Style::default()
        })
        .into()
}

/// A bare icon, for headings.
pub fn glyph<'a, M: 'a>(bytes: &'static [u8], color: Color) -> Element<'a, M> {
    svg(svg::Handle::from_memory(bytes)).width(16).height(16).style(move |_, _| svg::Style { color: Some(color) }).into()
}

/// An icon button in the colour of the text, dimmed when it has nothing to do; its name shows on hover.
pub fn icon<'a, M: Clone + 'a>(p: Palette, bytes: &'static [u8], label: &str, message: Option<M>) -> Element<'a, M> {
    icon_padded(p, bytes, label, message, 10.0)
}

/// An icon button with `pad` pixels at each side, for icons that sit close together.
pub fn icon_padded<'a, M: Clone + 'a>(
    p: Palette,
    bytes: &'static [u8],
    label: &str,
    message: Option<M>,
    pad: f32,
) -> Element<'a, M> {
    icon_tipped(p, bytes, label, message, pad, tooltip::Position::Bottom)
}

/// An icon button whose tooltip opens on the side given, for bars at the foot of the window.
pub fn icon_tipped<'a, M: Clone + 'a>(
    p: Palette,
    bytes: &'static [u8],
    label: &str,
    message: Option<M>,
    pad: f32,
    position: tooltip::Position,
) -> Element<'a, M> {
    let color = if message.is_some() { p.fg } else { Color { a: 0.5, ..p.dim } };
    tooltip(
        button(glyph(bytes, color)).padding([0.0, pad]).on_press_maybe(message).style(link(p)),
        container(text(label.to_owned()).size(12)).padding([2, 6]).style(bar(p)),
        position,
    )
    .into()
}

/// A square box, filled with the text colour when checked.
pub fn check(p: Palette) -> impl Fn(&Theme, checkbox::Status) -> checkbox::Style {
    move |_, status| {
        let (checked, hovered) = match status {
            checkbox::Status::Active { is_checked } | checkbox::Status::Disabled { is_checked } => (is_checked, false),
            checkbox::Status::Hovered { is_checked } => (is_checked, true),
        };
        checkbox::Style {
            background: if checked { p.fg } else { p.bg }.into(),
            icon_color: p.bg,
            border: Border { color: if checked || hovered { p.fg } else { p.dim }, width: 1.0, radius: 0.0.into() },
            text_color: Some(p.fg),
        }
    }
}

/// A text field: the page colour, a one-pixel edge that darkens on focus.
pub fn field(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let color = match status {
            text_input::Status::Focused { .. } => p.fg,
            text_input::Status::Hovered => p.dim,
            _ => p.border,
        };
        text_input::Style {
            background: p.bg.into(),
            border: Border { color, width: 1.0, radius: 0.0.into() },
            icon: p.dim,
            placeholder: p.dim,
            value: p.fg,
            selection: p.selection,
        }
    }
}

/// A drop-down in the same look as the text field.
pub fn choice(p: Palette) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_, status| {
        let color = match status {
            pick_list::Status::Active => p.border,
            _ => p.dim,
        };
        pick_list::Style {
            text_color: p.fg,
            placeholder_color: p.dim,
            handle_color: p.dim,
            background: p.bg.into(),
            border: Border { color, width: 1.0, radius: 0.0.into() },
        }
    }
}

/// The list that opens from a drop-down.
pub fn choices(p: Palette) -> impl Fn(&Theme) -> menu::Style {
    move |_| menu::Style {
        background: p.bg.into(),
        border: p.edge(),
        text_color: p.fg,
        selected_text_color: p.fg,
        selected_background: p.hover.into(),
        shadow: iced::Shadow::default(),
    }
}

/// A button of a dialog: bordered, `strong` for the one most people want, `danger` for the one that loses something.
pub fn dialog_button(p: Palette, strong: bool, danger: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(if strong { if hovered { p.dim } else { p.fg } } else if hovered { p.hover } else { p.surface }.into()),
            text_color: if strong { p.bg } else if danger { p.error } else { p.fg },
            border: Border { color: if strong { p.fg } else { p.border }, width: 1.0, radius: 0.0.into() },
            ..button::Style::default()
        }
    }
}

/// A one-pixel horizontal line under the heading of a section.
pub fn rule<'a, Message: 'a>(p: Palette) -> iced::Element<'a, Message> {
    container(iced::widget::Space::new().height(1.0))
        .width(iced::Length::Fill)
        .style(move |_| container::Style { background: Some(p.border.into()), ..container::Style::default() })
        .into()
}

/// A one-pixel vertical divider between items of a bar.
pub fn separator<'a, Message: 'a>(p: Palette) -> iced::Element<'a, Message> {
    container(iced::widget::Space::new().width(1.0).height(14.0))
        .style(move |_| container::Style { background: Some(p.border.into()), ..container::Style::default() })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast ratio between two colours.
    fn contrast(a: Color, b: Color) -> f32 {
        let luminance = |c: Color| {
            let linear = |x: f32| if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
            0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
        };
        let (hi, lo) = (luminance(a).max(luminance(b)), luminance(a).min(luminance(b)));
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn light_and_dark_differ_and_none_is_dark() {
        assert_ne!(Palette::of(Mode::Light), Palette::of(Mode::Dark));
        assert_eq!(Palette::of(Mode::None), Palette::of(Mode::Dark));
    }

    #[test]
    fn text_is_legible_on_the_page_and_on_the_bars_in_both_themes() {
        for mode in [Mode::Light, Mode::Dark] {
            let p = Palette::of(mode);
            for ground in [p.bg, p.surface] {
                assert!(contrast(p.fg, ground) >= 7.0, "{mode:?} text {:.2}", contrast(p.fg, ground));
                assert!(contrast(p.dim, ground) >= 4.5, "{mode:?} dim {:.2}", contrast(p.dim, ground));
                assert!(contrast(p.error, ground) >= 4.5, "{mode:?} error {:.2}", contrast(p.error, ground));
            }
        }
    }
}
