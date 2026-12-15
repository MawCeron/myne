// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences screen: what the config file holds, edited in place.

use iced::widget::{button, checkbox, column, container, pick_list, text, text_input};
use iced::{Center, Element, Fill};

use crate::config::Config;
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

#[derive(Debug, Clone)]
pub enum Message {
    CompileOnSave(bool),
    Command(String),
    Tables(bool),
    Equations(bool),
    Diagrams(bool),
    Bibliography(bool),
    ShowLogOnError(bool),
    Language(Choice),
    Back,
}

/// Applies a change to the config. `Back` changes nothing in it.
pub fn apply(config: &mut Config, message: Message) {
    match message {
        Message::CompileOnSave(v) => config.compile_on_save = v,
        Message::Command(v) => config.command = v,
        Message::Tables(v) => config.tbl = v,
        Message::Equations(v) => config.eqn = v,
        Message::Diagrams(v) => config.pic = v,
        Message::Bibliography(v) => config.refer = v,
        Message::ShowLogOnError(v) => config.show_log_on_error = v,
        Message::Language(choice) => config.language = choice.0.map_or_else(String::new, |l| l.code().into()),
        Message::Back => {}
    }
}

pub fn view<'a>(config: &'a Config, p: &Palette) -> Element<'a, Message> {
    let p = *p;
    let languages: Vec<Choice> =
        std::iter::once(Choice(None)).chain(Lang::ALL.into_iter().map(|l| Choice(Some(l)))).collect();
    let selected = Choice(Lang::from_code(&config.language));
    let heading = |key| text(i18n::t(key)).size(13).color(p.dim);
    let top = container(
        iced::widget::row![
            button(text(format!("←  {}", i18n::t(Key::Back))).size(13))
                .padding([0, 10])
                .on_press(Message::Back)
                .style(theme::link(p)),
            text(i18n::t(Key::Preferences)).size(13).color(p.dim),
        ]
        .spacing(12)
        .align_y(Center),
    )
    .height(32)
    .center_y(32)
    .width(Fill)
    .style(theme::bar(p));
    let form = column![
        heading(Key::Language),
        pick_list(languages, Some(selected), Message::Language),
        heading(Key::CompileCommand),
        text_input("pdfmom", &config.command).on_input(Message::Command),
        checkbox(config.compile_on_save).label(i18n::t(Key::CompileOnSave)).on_toggle(Message::CompileOnSave),
        heading(Key::Preprocessors),
        checkbox(config.tbl).label(i18n::t(Key::Tables)).on_toggle(Message::Tables),
        checkbox(config.eqn).label(i18n::t(Key::Equations)).on_toggle(Message::Equations),
        checkbox(config.pic).label(i18n::t(Key::Diagrams)).on_toggle(Message::Diagrams),
        checkbox(config.refer).label(i18n::t(Key::Bibliography)).on_toggle(Message::Bibliography),
        heading(Key::Log),
        checkbox(config.show_log_on_error).label(i18n::t(Key::ShowLogOnError)).on_toggle(Message::ShowLogOnError),
    ]
    .spacing(10)
    .width(420);
    column![top, container(form).padding(24).width(Fill).height(Fill)].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_lands_in_its_field_and_back_changes_nothing() {
        let mut config = Config::default();
        apply(&mut config, Message::Tables(true));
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
