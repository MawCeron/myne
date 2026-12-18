// SPDX-License-Identifier: GPL-3.0-or-later
//! Colours and the few widget styles Myne uses: flat, one-pixel borders, neutral greys.
//!
//! Every surface has its own grey (chrome, canvas, work surface, elevated) so that the bars, the PDF
//! background and the editor are told apart by tone and a hairline. Only the error and warning colours
//! leave the greys: they have to be told apart from text.

use iced::theme::Mode;
use iced::overlay::menu;
use iced::widget::{button, checkbox, container, pick_list, scrollable, svg, text, text_input, tooltip};
use iced::{Border, Color, Element, Theme, border};

/// The bytes of one of the icons in `data/icons/hicolor/scalable/actions`.
macro_rules! action {
    ($name:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/icons/hicolor/scalable/actions/myne-", $name, "-symbolic.svg"))
    };
}
pub(crate) use action;


const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// The text area, the open tab and the fields: the surface the work is on.
    pub bg: Color,
    /// The chrome: toolbar, tab bar and status bar.
    pub surface: Color,
    /// What the PDF pages lie on, darker (dark theme) or greyer (light theme) than the chrome.
    pub canvas: Color,
    /// Cards, the floating bar and key caps, a step above the surface they sit on.
    pub elevated: Color,
    pub fg: Color,
    pub dim: Color,
    /// Hints and secondary lines: the quietest text that is still read.
    pub muted: Color,
    pub border: Color,
    /// The edge of a field under the pointer and of an empty checkbox.
    pub border_strong: Color,
    pub hover: Color,
    pub selection: Color,
    pub error: Color,
    pub warning: Color,
    /// Informational lines of the log.
    pub notice: Color,
}

impl Palette {
    /// `Mode::None` (the system gave no answer) is dark.
    pub fn of(mode: Mode) -> Palette {
        match mode {
            Mode::Light => Palette {
                bg: rgb(0xff, 0xff, 0xff),
                surface: rgb(0xea, 0xea, 0xea),
                canvas: rgb(0xdc, 0xdc, 0xdc),
                elevated: rgb(0xf5, 0xf5, 0xf5),
                fg: rgb(0x1c, 0x1c, 0x1c),
                dim: rgb(0x5c, 0x5c, 0x5c),
                muted: rgb(0x8a, 0x8a, 0x8a),
                border: rgb(0xcf, 0xcf, 0xcf),
                border_strong: rgb(0xb5, 0xb5, 0xb5),
                hover: rgb(0xdc, 0xdc, 0xdc),
                selection: rgb(0xcf, 0xcf, 0xcf),
                error: rgb(0xcf, 0x22, 0x2e),
                warning: rgb(0x9a, 0x67, 0x00),
                notice: rgb(0x5c, 0x5c, 0x5c),
            },
            Mode::Dark | Mode::None => Palette {
                bg: rgb(0x1e, 0x1e, 0x1e),
                surface: rgb(0x16, 0x16, 0x16),
                canvas: rgb(0x12, 0x12, 0x12),
                elevated: rgb(0x26, 0x26, 0x26),
                fg: rgb(0xe6, 0xe6, 0xe6),
                dim: rgb(0x9e, 0x9e, 0x9e),
                muted: rgb(0x6e, 0x6e, 0x6e),
                border: rgb(0x2e, 0x2e, 0x2e),
                border_strong: rgb(0x3d, 0x3d, 0x3d),
                hover: rgb(0x26, 0x26, 0x26),
                selection: rgb(0x3d, 0x3d, 0x3d),
                error: rgb(0xe0, 0x6c, 0x75),
                warning: rgb(0xe0, 0xaf, 0x68),
                notice: rgb(0xa0, 0xa0, 0xa0),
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
            primary: p.dim,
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
            border: Border { color: if checked || hovered { p.fg } else { p.border_strong }, width: 1.0, radius: 4.0.into() },
            text_color: Some(p.fg),
        }
    }
}

/// A text field: the page colour, a one-pixel edge that darkens on focus.
pub fn field(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let color = match status {
            text_input::Status::Focused { .. } => p.fg,
            text_input::Status::Hovered => p.border_strong,
            _ => p.border,
        };
        text_input::Style {
            background: p.bg.into(),
            border: Border { color, width: 1.0, radius: 6.0.into() },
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
            _ => p.border_strong,
        };
        pick_list::Style {
            text_color: p.fg,
            placeholder_color: p.dim,
            handle_color: p.dim,
            background: p.bg.into(),
            border: Border { color, width: 1.0, radius: 6.0.into() },
        }
    }
}

/// The list that opens from a drop-down.
pub fn choices(p: Palette) -> impl Fn(&Theme) -> menu::Style {
    move |_| menu::Style {
        background: p.bg.into(),
        border: Border { radius: 6.0.into(), ..p.edge() },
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

const SCROLLBAR: f32 = 8.0;

pub fn rail() -> scrollable::Scrollbar {
    // a margin so the thumb does not touch the divider and read as part of the preview beside it
    scrollable::Scrollbar::new().width(SCROLLBAR).scroller_width(SCROLLBAR - 3.0).margin(1)
}

/// The rail is invisible until the pointer is over the scrolled area.
pub fn thin(p: &Palette, status: scrollable::Status) -> scrollable::Style {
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

/// The accent colour of the user's GTK 4 style sheet, for desktops that do not publish one: GTK
/// programs take it from `~/.config/gtk-4.0/gtk.css` (and what it imports), so Myne looks there too.
pub fn gtk_accent() -> Option<Color> {
    css_accent(&dirs::config_dir()?.join("gtk-4.0/gtk.css"), 0)
}

fn css_accent(file: &std::path::Path, depth: u8) -> Option<Color> {
    let css = std::fs::read_to_string(file).ok()?;
    let define = regex::Regex::new(r"@define-color\s+accent_bg_color\s+#([0-9a-fA-F]{6})\b").ok()?;
    if let Some(hex) = define.captures(&css) {
        let n = u32::from_str_radix(&hex[1], 16).ok()?;
        return Some(Color::from_rgb8((n >> 16) as u8, (n >> 8) as u8, n as u8));
    }
    // the last import that defines it wins, as in the style sheet itself
    let import = regex::Regex::new(r#"@import\s+url\(\s*["']?([^"')]+)["']?\s*\)"#).ok()?;
    let imports: Vec<_> = import.captures_iter(&css).map(|c| c[1].to_owned()).collect();
    if depth >= 4 {
        return None;
    }
    imports.iter().rev().find_map(|name| css_accent(&file.parent()?.join(name), depth + 1))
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
    fn the_accent_is_found_in_an_imported_style_sheet() {
        let dir = std::env::temp_dir().join(format!("myne-css-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("gtk.css"), "@import url(\"theme.css\");\n").unwrap();
        assert_eq!(css_accent(&dir.join("gtk.css"), 0), None);
        std::fs::write(dir.join("theme.css"), "@define-color accent_color #112233;\n@define-color accent_bg_color #ff9f43;\n").unwrap();
        assert_eq!(css_accent(&dir.join("gtk.css"), 0), Some(Color::from_rgb8(0xff, 0x9f, 0x43)));
        std::fs::remove_dir_all(&dir).unwrap();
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
            for ground in [p.bg, p.surface, p.elevated] {
                assert!(contrast(p.fg, ground) >= 7.0, "{mode:?} text {:.2}", contrast(p.fg, ground));
                assert!(contrast(p.dim, ground) >= 4.5, "{mode:?} dim {:.2}", contrast(p.dim, ground));
                assert!(contrast(p.error, ground) >= 4.4, "{mode:?} error {:.2}", contrast(p.error, ground));
            }
        }
    }
}
