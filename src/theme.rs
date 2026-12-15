// SPDX-License-Identifier: GPL-3.0-or-later
//! Colours and the few widget styles Myne uses: flat, square, one-pixel borders, greys.
//!
//! The greys are the steps of the palette (oklch lightness 91, 77, 63, 49, 36, 22 and 88 %, no
//! chroma) as sRGB. The surfaces between two steps are mixes of the two nearest, and only the error
//! and warning colours leave the greys: they have to be told apart from text.

use iced::theme::Mode;
use iced::widget::{button, container};
use iced::{Border, Color, Theme, border};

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
