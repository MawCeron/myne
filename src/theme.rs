// SPDX-License-Identifier: GPL-3.0-or-later
//! Colours: a neutral grey scale, light and dark.

use iced::Color;
use iced::theme::Mode;

/// The grey steps of the palette (oklch lightness 91, 77, 63, 49, 36, 22 and 88 %, no chroma) as sRGB.
const G10: u8 = 0xe1;
const G20: u8 = 0xb4;
const G30: u8 = 0x89;
const G40: u8 = 0x60;
const G50: u8 = 0x3d;
const G60: u8 = 0x1b;
const SOURCE: u8 = 0xd7;

fn grey(v: u8) -> Color {
    Color::from_rgb8(v, v, v)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub bg: Color,
    pub surface: Color,
    pub fg: Color,
    pub dim: Color,
    pub selection: Color,
}

impl Palette {
    /// `Mode::None` (the system gave no answer) is dark.
    pub fn of(mode: Mode) -> Palette {
        match mode {
            Mode::Light => Palette {
                bg: grey(G10),
                surface: grey(SOURCE),
                fg: grey(G60),
                dim: grey(G40),
                selection: grey(G20),
            },
            Mode::Dark | Mode::None => Palette {
                bg: grey(G60),
                surface: grey(G50),
                fg: grey(G10),
                dim: grey(G30),
                selection: grey(G40),
            },
        }
    }
}

pub fn theme(mode: Mode) -> iced::Theme {
    if mode == Mode::Light { iced::Theme::Light } else { iced::Theme::Dark }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_and_dark_differ_and_text_contrasts_with_the_background() {
        let (light, dark) = (Palette::of(Mode::Light), Palette::of(Mode::Dark));
        assert_ne!(light, dark);
        assert_eq!(Palette::of(Mode::None), dark);
        for p in [light, dark] {
            assert_ne!(p.fg, p.bg);
        }
    }
}
