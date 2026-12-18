// SPDX-License-Identifier: GPL-3.0-or-later
//! User preferences, stored as TOML in `~/.config/myne/config.toml`.

use std::fs;
use std::path::PathBuf;

use anyhow::Context;
use crate::i18n::{self, Key};
use serde::{Deserialize, Serialize};

use crate::compiler::CompileOptions;

/// Which colours the window uses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeSetting {
    /// The ones the system asks for, as they change.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub compile_on_save: bool,
    pub command: String,
    /// Folders with fonts for groff besides the project's own (`GROFF_FONT_PATH`), separated as `PATH` is.
    pub font_path: String,
    pub tbl: bool,
    pub eqn: bool,
    pub pic: bool,
    pub refer: bool,
    pub show_log_on_error: bool,
    /// Long lines wrap at the edge of the editor instead of running past it.
    pub wrap: bool,
    pub theme: ThemeSetting,
    /// Interface language code, such as `es`; empty follows the system.
    pub language: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            compile_on_save: true,
            command: "pdfmom".into(),
            font_path: String::new(),
            tbl: false,
            eqn: false,
            pic: false,
            refer: false,
            show_log_on_error: true,
            wrap: true,
            theme: ThemeSetting::System,
            language: String::new(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        dirs::config_dir().unwrap_or_default().join("myne").join("config.toml")
    }

    /// Loads the configuration. A missing file gives the defaults; an
    /// unreadable one gives the defaults plus the error, to be shown.
    pub fn load() -> (Self, Option<anyhow::Error>) {
        let path = Self::path();
        match fs::read_to_string(&path) {
            Ok(text) => match toml::from_str(&text) {
                Ok(config) => (config, None),
                Err(err) => (
                    Self::default(),
                    Some(
                        anyhow::Error::new(err).context(
                            i18n::fill(Key::ConfigInvalid, &[("path", &path.display().to_string())]),
                        ),
                    ),
                ),
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => (Self::default(), None),
            Err(err) => (
                Self::default(),
                Some(anyhow::Error::new(err).context(
                    i18n::fill(Key::ConfigRead, &[("path", &path.display().to_string())]),
                )),
            ),
        }
    }

    /// Writes the configuration atomically (temporary file + rename).
    #[allow(dead_code)] // the preferences dialog saves it
    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).with_context(|| {
                i18n::fill(Key::ConfigCreate, &[("path", &dir.display().to_string())])
            })?;
        }
        let text = toml::to_string_pretty(self)
            .context(i18n::t(Key::ConfigSerialize))?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, text).with_context(|| {
            i18n::fill(Key::ConfigWrite, &[("path", &tmp.display().to_string())])
        })?;
        fs::rename(&tmp, &path).with_context(|| {
            i18n::fill(Key::ConfigWrite, &[("path", &path.display().to_string())])
        })?;
        Ok(())
    }

    pub fn compile_options(&self) -> CompileOptions {
        CompileOptions {
            command: self.command.clone(),
            font_path: self.font_path.clone(),
            tbl: self.tbl,
            eqn: self.eqn,
            pic: self.pic,
            refer: self.refer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file_uses_defaults() {
        let config: Config = toml::from_str("tbl = true\n").expect("parse");
        assert!(config.tbl);
        assert!(config.compile_on_save);
        assert_eq!(config.command, "pdfmom");
    }

    #[test]
    fn language_defaults_to_system() {
        let config: Config = toml::from_str("tbl = true\n").expect("parse");
        assert!(config.language.is_empty());
    }

    #[test]
    fn round_trip() {
        let config = Config {
            eqn: true,
            command: "pdfmom -wall".into(),
            ..Config::default()
        };
        let text = toml::to_string_pretty(&config).expect("serialize");
        assert_eq!(toml::from_str::<Config>(&text).expect("parse"), config);
    }
}
