// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences screen: what the config file holds, edited in place.

use iced::widget::{checkbox, column, container, pick_list, row, scrollable, text, text_input};
use iced::{Center, Element, Fill};

use crate::config::{Config, ThemeSetting};
use crate::i18n::{self, Key, Lang};
use crate::theme::{self, Palette};

/// A language in the list: one of Myne's, or "follow the system".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice(pub Option<Lang>);

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.map_or(i18n::t(Key::SystemLanguage), Lang::name))
    }
}

impl std::fmt::Display for ThemeSetting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(i18n::t(match self {
            ThemeSetting::System => Key::ThemeSystem,
            ThemeSetting::Light => Key::ThemeLight,
            ThemeSetting::Dark => Key::ThemeDark,
        }))
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    CompileOnSave(bool),
    Command(String),
    FontPath(String),
    /// Ask for a folder to add to the font path.
    BrowseFonts,
    Tables(bool),
    Equations(bool),
    Diagrams(bool),
    Bibliography(bool),
    ShowLogOnError(bool),
    Wrap(bool),
    Theme(ThemeSetting),
    Language(Choice),
    Back,
    /// Open the About screen.
    About,
}

/// Applies a change to the config. `Back` changes nothing in it.
pub fn apply(config: &mut Config, message: Message) {
    match message {
        Message::CompileOnSave(v) => config.compile_on_save = v,
        Message::Command(v) => config.command = v,
        Message::FontPath(v) => config.font_path = v,
        Message::Tables(v) => config.tbl = v,
        Message::Equations(v) => config.eqn = v,
        Message::Diagrams(v) => config.pic = v,
        Message::Bibliography(v) => config.refer = v,
        Message::ShowLogOnError(v) => config.show_log_on_error = v,
        Message::Wrap(v) => config.wrap = v,
        Message::Theme(v) => config.theme = v,
        Message::Language(choice) => config.language = choice.0.map_or_else(String::new, |l| l.code().into()),
        Message::Back | Message::About | Message::BrowseFonts => {}
    }
}

/// `error`: what went wrong with the last change, shown under the form where it was made.
pub fn view<'a>(config: &'a Config, p: &Palette, error: Option<&'a str>) -> Element<'a, Message> {
    let p = *p;
    let languages: Vec<Choice> =
        std::iter::once(Choice(None)).chain(Lang::ALL.into_iter().map(|l| Choice(Some(l)))).collect();
    let selected = Choice(Lang::from_code(&config.language));
    let top = container(
        iced::widget::row![
            theme::icon(p, theme::action!("back"), i18n::t(Key::Back), Some(Message::Back)),
            text(i18n::t(Key::Preferences)).size(13),
            iced::widget::Space::new().width(Fill),
            iced::widget::button(text(i18n::t(Key::AboutMyne)).size(13))
                .padding([0, 12])
                .on_press(Message::About)
                .style(theme::link(p)),
        ]
        .spacing(2)
        .align_y(Center),
    )
    .height(32)
    .center_y(32)
    .width(Fill)
    .style(theme::bar(p));
    // a group: its title, small and dim, over a box of rows told apart by thin lines
    let group = |title: Key, rows: Vec<Element<'a, Message>>| {
        let mut inside = column![];
        for (at, row) in rows.into_iter().enumerate() {
            if at > 0 {
                inside = inside.push(theme::rule(p));
            }
            inside = inside.push(container(row).padding([9, 14]));
        }
        column![
            text(i18n::t(title)).size(12).color(p.dim),
            container(inside).width(Fill).style(move |_| container::Style {
                background: Some(p.elevated.into()),
                border: iced::Border { color: p.border, width: 1.0, radius: 8.0.into() },
                ..container::Style::default()
            }),
        ]
        .spacing(6)
    };
    // one option: its name on the left, what sets it on the right
    let entry = |label: Key, control: Element<'a, Message>| -> Element<'a, Message> {
        row![text(i18n::t(label)).size(13), iced::widget::Space::new().width(Fill), control]
            .align_y(Center)
            .into()
    };
    let toggle = |on: bool, key: Key, message: fn(bool) -> Message| {
        entry(key, checkbox(on).size(16).on_toggle(message).style(theme::check(p)).into())
    };
    let input = |hint: &'static str, value: &'a str, message: fn(String) -> Message| {
        text_input(hint, value).size(13).padding([5, 8]).on_input(message).style(theme::field(p)).width(240)
    };
    let form = column![
        group(
            Key::General,
            vec![
                entry(
                    Key::Language,
                    pick_list(languages, Some(selected), Message::Language)
                        .text_size(13)
                        .padding([5, 8])
                        .style(theme::choice(p))
                        .menu_style(theme::choices(p))
                        .into(),
                ),
                entry(
                    Key::Appearance,
                    pick_list(
                        [ThemeSetting::System, ThemeSetting::Light, ThemeSetting::Dark],
                        Some(config.theme),
                        Message::Theme,
                    )
                    .text_size(13)
                    .padding([5, 8])
                    .style(theme::choice(p))
                    .menu_style(theme::choices(p))
                    .into(),
                ),
            ],
        ),
        group(
            Key::EditorAndLog,
            vec![
                toggle(config.wrap, Key::WrapLines, Message::Wrap),
                toggle(config.show_log_on_error, Key::ShowLogOnError, Message::ShowLogOnError),
            ],
        ),
        group(
            Key::CompilationAndPreprocessors,
            vec![
                entry(Key::CompileCommand, input("pdfmom", &config.command, Message::Command).into()),
                column![
                    entry(
                        Key::FontFolders,
                        row![
                            theme::icon_padded(p, theme::action!("open"), i18n::t(Key::ChooseFolder), Some(Message::BrowseFonts), 6.0),
                            input("/path/to/fonts", &config.font_path, Message::FontPath),
                        ]
                        .spacing(4)
                        .align_y(Center)
                        .into(),
                    ),
                    text(i18n::t(Key::FontPath)).size(11).color(p.muted),
                ]
                .spacing(4)
                .into(),
                toggle(config.compile_on_save, Key::CompileOnSave, Message::CompileOnSave),
                toggle(config.tbl, Key::Tables, Message::Tables),
                toggle(config.eqn, Key::Equations, Message::Equations),
                toggle(config.pic, Key::Diagrams, Message::Diagrams),
                toggle(config.refer, Key::Bibliography, Message::Bibliography),
            ],
        ),
    ]
    .spacing(18)
    .max_width(540);
    let form = match error {
        Some(error) => form.push(text(error).size(13).color(p.error)),
        None => form,
    };
    column![top, scrollable(container(form).padding(32).center_x(Fill))
            .direction(scrollable::Direction::Vertical(theme::rail()))
            .style(move |_, status| theme::thin(&p, status))
            .height(Fill)].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_lands_in_its_field_and_back_changes_nothing() {
        let mut config = Config::default();
        apply(&mut config, Message::Tables(true));
        assert!(config.wrap);
        apply(&mut config, Message::Wrap(false));
        assert!(!config.wrap);
        assert_eq!(config.theme, ThemeSetting::System);
        apply(&mut config, Message::Theme(ThemeSetting::Light));
        assert_eq!(config.theme, ThemeSetting::Light);
        apply(&mut config, Message::Theme(ThemeSetting::System));
        apply(&mut config, Message::Command("pdfmom -wall".into()));
        apply(&mut config, Message::Language(Choice(Some(Lang::Es))));
        assert!(config.tbl && !config.eqn);
        assert_eq!(config.command, "pdfmom -wall");
        assert_eq!(config.language, "es");
        apply(&mut config, Message::Language(Choice(None)));
        assert_eq!(config.language, "");
        let before = config.clone();
        apply(&mut config, Message::Back);
        assert_eq!(config, before);
    }
}
