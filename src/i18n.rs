// SPDX-License-Identifier: GPL-3.0-or-later
//! The interface's language: English or Spanish. The config picks one; without it the system's locale
//! does, and anything that is not Spanish is English.
//!
//! Texts are a table over every `(Key, Lang)` pair, so a missing translation does not compile. The
//! language in use is one process-wide setting: error messages and the window read it without
//! being handed it.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Es,
}

impl Lang {
    /// Every language Myne has, in the order the preferences list them.
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Es];

    /// The language's own name for itself, so it can be found whatever language is current.
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Es => "Español",
        }
    }

    /// The code the config file keeps: `en` or `es`.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Es => "es",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == code)
    }

    /// The language a locale name such as `es_ES.UTF-8` or `en_US` is in, if Myne has one.
    fn from_locale(locale: &str) -> Option<Lang> {
        Lang::from_code(locale.split(['_', '.', '@']).next().unwrap_or(""))
    }

    /// The language the environment asks for: `LC_ALL`, then `LC_MESSAGES`, then `LANG`, the first
    /// that is set. English when none names a language Myne has.
    // ponytail: environment variables only; Windows and macOS do not set them. A crate that reads
    // the system's locale fixes that when someone needs it.
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Lang {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|name| var(name).filter(|v| !v.is_empty()))
            .and_then(|locale| Lang::from_locale(&locale))
            .unwrap_or(Lang::En)
    }

    /// The language the config asks for: its code, or the system's when it is empty or unknown.
    pub fn configured(code: &str) -> Lang {
        Lang::from_code(code).unwrap_or_else(|| Lang::from_env(|n| std::env::var(n).ok()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Untitled,
    New,
    Open,
    Save,
    Compile,
    Log,
    ClearLog,
    CopyLog,
    Appearance,
    ThemeSystem,
    ThemeLight,
    ThemeDark,
    WrapLines,
    PreviousPage,
    NextPage,
    LogCopied,
    Preferences,
    Back,
    Language,
    SystemLanguage,
    CompileOnSave,
    CompileCommand,
    FontPath,
    ChooseFolder,
    Tables,
    Equations,
    Diagrams,
    Bibliography,
    ShowLogOnError,
    Compiling,
    Cancelled,
    CompiledIn,
    Counts,
    FailedKept,
    NoPdf,
    ExitCode,
    Signal,
    CompilerNotFound,
    LineIn,
    OneError,
    Errors,
    OneWarning,
    Warnings,
    CouldNotRead,
    NotText,
    AboutMyne,
    AboutText,
    Version,
    Developer,
    General,
    EditorAndCompilation,
    PreprocessorsAndLog,
    FontFolders,
    Website,
    MomDocs,
    ReportIssue,
    SectionFiles,
    SectionEditing,
    SectionSearch,
    SectionOutput,
    SectionApp,
    Undo,
    Redo,
    SelectAll,
    Copy,
    Cut,
    Paste,
    MoveByWord,
    DeleteWord,
    DocumentEnds,
    PressToCompile,
    SaveAs,
    CloseTab,
    NextTab,
    PreviousTab,
    Find,
    FindNext,
    FindPrevious,
    GoToLine,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Quit,
    Shortcuts,
    Line,
    NoMatches,
    Cancel,
    Discard,
    Close,
    SaveChangesTitle,
    SaveChangesBody,
    CouldNotOpenTitle,
    CouldNotSaveTitle,
    PlainText,
    AllFiles,
    CouldNotWrite,
    PrefsNotSaved,
    ConfigInvalid,
    ConfigRead,
    ConfigCreate,
    ConfigSerialize,
    ConfigWrite,
    EmptyCommand,
    InvalidCommand,
    InvalidSource,
    SpawnFailed,
    WaitFailed,
    PutPdf,
}

#[cfg(test)]
const ALL_KEYS: &[Key] = &[Key::Untitled, Key::New, Key::Open, Key::Save, Key::Compile, Key::Log, Key::ClearLog, Key::CopyLog, Key::Appearance, Key::ThemeSystem, Key::ThemeLight, Key::ThemeDark, Key::WrapLines, Key::PreviousPage, Key::NextPage, Key::LogCopied, Key::Preferences, Key::Back, Key::Language, Key::SystemLanguage, Key::CompileOnSave, Key::CompileCommand, Key::FontPath, Key::ChooseFolder, Key::Tables, Key::Equations, Key::Diagrams, Key::Bibliography, Key::ShowLogOnError, Key::Compiling, Key::Cancelled, Key::CompiledIn, Key::Counts, Key::FailedKept, Key::NoPdf, Key::ExitCode, Key::Signal, Key::CompilerNotFound, Key::LineIn, Key::OneError, Key::Errors, Key::OneWarning, Key::Warnings, Key::CouldNotRead, Key::NotText, Key::AboutMyne, Key::AboutText, Key::Version, Key::Developer, Key::General, Key::EditorAndCompilation, Key::PreprocessorsAndLog, Key::FontFolders, Key::Website, Key::MomDocs, Key::ReportIssue, Key::SectionFiles, Key::SectionEditing, Key::SectionSearch, Key::SectionOutput, Key::SectionApp, Key::Undo, Key::Redo, Key::SelectAll, Key::Copy, Key::Cut, Key::Paste, Key::MoveByWord, Key::DeleteWord, Key::DocumentEnds, Key::PressToCompile, Key::SaveAs, Key::CloseTab, Key::NextTab, Key::PreviousTab, Key::Find, Key::FindNext, Key::FindPrevious, Key::GoToLine, Key::ZoomIn, Key::ZoomOut, Key::ZoomFit, Key::Quit, Key::Shortcuts, Key::Line, Key::NoMatches, Key::Cancel, Key::Discard, Key::Close, Key::SaveChangesTitle, Key::SaveChangesBody, Key::CouldNotOpenTitle, Key::CouldNotSaveTitle, Key::PlainText, Key::AllFiles, Key::CouldNotWrite, Key::PrefsNotSaved, Key::ConfigInvalid, Key::ConfigRead, Key::ConfigCreate, Key::ConfigSerialize, Key::ConfigWrite, Key::EmptyCommand, Key::InvalidCommand, Key::InvalidSource, Key::SpawnFailed, Key::WaitFailed, Key::PutPdf];

pub fn text(lang: Lang, key: Key) -> &'static str {
    match (key, lang) {
        (Key::Untitled, Lang::En) => "Untitled",
        (Key::Untitled, Lang::Es) => "Sin título",
        (Key::New, Lang::En) => "New",
        (Key::New, Lang::Es) => "Nuevo",
        (Key::Open, Lang::En) => "Open",
        (Key::Open, Lang::Es) => "Abrir",
        (Key::Save, Lang::En) => "Save",
        (Key::Save, Lang::Es) => "Guardar",
        (Key::Compile, Lang::En) => "Compile",
        (Key::Compile, Lang::Es) => "Compilar",
        (Key::Log, Lang::En) => "Log",
        (Key::Log, Lang::Es) => "Registro",
        (Key::ClearLog, Lang::En) => "Clear",
        (Key::CopyLog, Lang::En) => "Copy the log",
        (Key::CopyLog, Lang::Es) => "Copiar el log",
        (Key::Appearance, Lang::En) => "Appearance",
        (Key::Appearance, Lang::Es) => "Apariencia",
        (Key::ThemeSystem, Lang::En) => "Same as the system",
        (Key::ThemeSystem, Lang::Es) => "Igual que el sistema",
        (Key::ThemeLight, Lang::En) => "Light",
        (Key::ThemeLight, Lang::Es) => "Claro",
        (Key::ThemeDark, Lang::En) => "Dark",
        (Key::ThemeDark, Lang::Es) => "Oscuro",
        (Key::WrapLines, Lang::En) => "Wrap long lines",
        (Key::WrapLines, Lang::Es) => "Ajustar las líneas largas",
        (Key::PreviousPage, Lang::En) => "Previous page",
        (Key::PreviousPage, Lang::Es) => "Página anterior",
        (Key::NextPage, Lang::En) => "Next page",
        (Key::NextPage, Lang::Es) => "Página siguiente",
        (Key::LogCopied, Lang::En) => "Log copied to the clipboard",
        (Key::LogCopied, Lang::Es) => "Log copiado al portapapeles",
        (Key::ClearLog, Lang::Es) => "Limpiar",
        (Key::Preferences, Lang::En) => "Preferences",
        (Key::Preferences, Lang::Es) => "Preferencias",
        (Key::Back, Lang::En) => "Back",
        (Key::Back, Lang::Es) => "Volver",
        (Key::Language, Lang::En) => "Language",
        (Key::Language, Lang::Es) => "Idioma",
        (Key::SystemLanguage, Lang::En) => "System language",
        (Key::SystemLanguage, Lang::Es) => "Idioma del sistema",
        (Key::CompileOnSave, Lang::En) => "Compile on save",
        (Key::CompileOnSave, Lang::Es) => "Compilar al guardar",
        (Key::CompileCommand, Lang::En) => "Command",
        (Key::CompileCommand, Lang::Es) => "Comando",
        (Key::FontPath, Lang::En) => "More font folders for groff (GROFF_FONT_PATH); a fonts folder next to the document is found by itself",
        (Key::ChooseFolder, Lang::En) => "Choose a folder",
        (Key::ChooseFolder, Lang::Es) => "Elegir una carpeta",
        (Key::FontPath, Lang::Es) => "Más carpetas de fuentes para groff (GROFF_FONT_PATH); una carpeta fonts junto al documento se encuentra sola",
        (Key::Tables, Lang::En) => "Tables (tbl, option -t)",
        (Key::Tables, Lang::Es) => "Tablas (tbl, opción -t)",
        (Key::Equations, Lang::En) => "Equations (eqn, option -e)",
        (Key::Equations, Lang::Es) => "Ecuaciones (eqn, opción -e)",
        (Key::Diagrams, Lang::En) => "Images and diagrams (pic, option -p)",
        (Key::Diagrams, Lang::Es) => "Imágenes y diagramas (pic, opción -p)",
        (Key::Bibliography, Lang::En) => "Bibliography (refer, option -R)",
        (Key::Bibliography, Lang::Es) => "Bibliografía (refer, opción -R)",
        (Key::ShowLogOnError, Lang::En) => "Show the log on errors",
        (Key::ShowLogOnError, Lang::Es) => "Mostrar el registro al haber errores",
        (Key::Compiling, Lang::En) => "Compiling {name}",
        (Key::Compiling, Lang::Es) => "Compilando {name}",
        (Key::Cancelled, Lang::En) => "Previous compilation cancelled",
        (Key::Cancelled, Lang::Es) => "Compilación anterior cancelada",
        (Key::CompiledIn, Lang::En) => "PDF generated in {seconds} s",
        (Key::CompiledIn, Lang::Es) => "PDF generado en {seconds} s",
        (Key::Counts, Lang::En) => "{errors}, {warnings}",
        (Key::Counts, Lang::Es) => "{errors}, {warnings}",
        (Key::FailedKept, Lang::En) => "Compilation failed; the previous PDF is kept",
        (Key::FailedKept, Lang::Es) => "La compilación falló; se conserva el PDF anterior",
        (Key::NoPdf, Lang::En) => "{counts}; pdfmom did not produce a PDF",
        (Key::NoPdf, Lang::Es) => "{counts}; pdfmom no generó ningún PDF",
        (Key::ExitCode, Lang::En) => "{counts}; pdfmom exited with code {code}",
        (Key::ExitCode, Lang::Es) => "{counts}; pdfmom terminó con código {code}",
        (Key::Signal, Lang::En) => "{counts}; pdfmom was terminated by a signal",
        (Key::Signal, Lang::Es) => "{counts}; pdfmom terminó por una señal",
        (Key::CompilerNotFound, Lang::En) => "Could not find “{program}”. Install groff to be able to compile.",
        (Key::CompilerNotFound, Lang::Es) => "No se encontró «{program}». Instala groff para poder compilar.",
        (Key::LineIn, Lang::En) => "{prog} · line {line}",
        (Key::LineIn, Lang::Es) => "{prog} · línea {line}",
        (Key::OneError, Lang::En) => "1 error",
        (Key::OneError, Lang::Es) => "1 error",
        (Key::Errors, Lang::En) => "{n} errors",
        (Key::Errors, Lang::Es) => "{n} errores",
        (Key::OneWarning, Lang::En) => "1 warning",
        (Key::OneWarning, Lang::Es) => "1 aviso",
        (Key::Warnings, Lang::En) => "{n} warnings",
        (Key::Warnings, Lang::Es) => "{n} avisos",
        (Key::CouldNotRead, Lang::En) => "could not read {path}: {error}",
        (Key::CouldNotRead, Lang::Es) => "no se pudo leer {path}: {error}",
        (Key::NotText, Lang::En) => "not a text file",
        (Key::NotText, Lang::Es) => "no es un archivo de texto",
        (Key::SaveAs, Lang::En) => "Save as",
        (Key::SaveAs, Lang::Es) => "Guardar como",
        (Key::CloseTab, Lang::En) => "Close tab",
        (Key::CloseTab, Lang::Es) => "Cerrar pestaña",
        (Key::NextTab, Lang::En) => "Next tab",
        (Key::NextTab, Lang::Es) => "Pestaña siguiente",
        (Key::PreviousTab, Lang::En) => "Previous tab",
        (Key::PreviousTab, Lang::Es) => "Pestaña anterior",
        (Key::Find, Lang::En) => "Find",
        (Key::Find, Lang::Es) => "Buscar",
        (Key::FindNext, Lang::En) => "Find next",
        (Key::FindNext, Lang::Es) => "Buscar siguiente",
        (Key::FindPrevious, Lang::En) => "Find previous",
        (Key::FindPrevious, Lang::Es) => "Buscar anterior",
        (Key::GoToLine, Lang::En) => "Go to line",
        (Key::GoToLine, Lang::Es) => "Ir a la línea",
        (Key::ZoomIn, Lang::En) => "Zoom in",
        (Key::ZoomIn, Lang::Es) => "Acercar",
        (Key::ZoomOut, Lang::En) => "Zoom out",
        (Key::ZoomOut, Lang::Es) => "Alejar",
        (Key::ZoomFit, Lang::En) => "Fit to width",
        (Key::ZoomFit, Lang::Es) => "Ajustar al ancho",
        (Key::Quit, Lang::En) => "Quit",
        (Key::Quit, Lang::Es) => "Salir",
        (Key::Shortcuts, Lang::En) => "Keyboard shortcuts",
        (Key::Shortcuts, Lang::Es) => "Atajos de teclado",
        (Key::Line, Lang::En) => "Line",
        (Key::Line, Lang::Es) => "Línea",
        (Key::NoMatches, Lang::En) => "No matches",
        (Key::NoMatches, Lang::Es) => "Sin resultados",
        (Key::Cancel, Lang::En) => "Cancel",
        (Key::Cancel, Lang::Es) => "Cancelar",
        (Key::Discard, Lang::En) => "Discard",
        (Key::Discard, Lang::Es) => "Descartar",
        (Key::Close, Lang::En) => "Close",
        (Key::Close, Lang::Es) => "Cerrar",
        (Key::SaveChangesTitle, Lang::En) => "Save changes?",
        (Key::SaveChangesTitle, Lang::Es) => "¿Guardar los cambios?",
        (Key::SaveChangesBody, Lang::En) => "If you don't save “{name}”, the changes will be lost.",
        (Key::SaveChangesBody, Lang::Es) => "Si no guardas «{name}», los cambios se perderán.",
        (Key::CouldNotOpenTitle, Lang::En) => "Could not open the file",
        (Key::CouldNotOpenTitle, Lang::Es) => "No se pudo abrir el archivo",
        (Key::CouldNotSaveTitle, Lang::En) => "Could not save the file",
        (Key::CouldNotSaveTitle, Lang::Es) => "No se pudo guardar el archivo",
        (Key::PressToCompile, Lang::En) => "Press F5 to compile",
        (Key::PressToCompile, Lang::Es) => "Pulsa F5 para compilar",
        (Key::SectionFiles, Lang::En) => "Files",
        (Key::SectionFiles, Lang::Es) => "Archivos",
        (Key::SectionEditing, Lang::En) => "Editing",
        (Key::SectionEditing, Lang::Es) => "Edición",
        (Key::SectionSearch, Lang::En) => "Search",
        (Key::SectionSearch, Lang::Es) => "Búsqueda",
        (Key::SectionOutput, Lang::En) => "Output",
        (Key::SectionOutput, Lang::Es) => "Salida",
        (Key::SectionApp, Lang::En) => "Application",
        (Key::SectionApp, Lang::Es) => "Aplicación",
        (Key::Undo, Lang::En) => "Undo",
        (Key::Undo, Lang::Es) => "Deshacer",
        (Key::Redo, Lang::En) => "Redo",
        (Key::Redo, Lang::Es) => "Rehacer",
        (Key::SelectAll, Lang::En) => "Select all",
        (Key::SelectAll, Lang::Es) => "Seleccionar todo",
        (Key::Copy, Lang::En) => "Copy",
        (Key::Copy, Lang::Es) => "Copiar",
        (Key::Cut, Lang::En) => "Cut",
        (Key::Cut, Lang::Es) => "Cortar",
        (Key::Paste, Lang::En) => "Paste",
        (Key::Paste, Lang::Es) => "Pegar",
        (Key::MoveByWord, Lang::En) => "Move by word",
        (Key::MoveByWord, Lang::Es) => "Moverse por palabras",
        (Key::DeleteWord, Lang::En) => "Delete a word",
        (Key::DeleteWord, Lang::Es) => "Borrar una palabra",
        (Key::DocumentEnds, Lang::En) => "Start or end of the document",
        (Key::DocumentEnds, Lang::Es) => "Inicio o fin del documento",
        (Key::AboutMyne, Lang::En) => "About Myne",
        (Key::AboutMyne, Lang::Es) => "Acerca de Myne",
        (Key::AboutText, Lang::En) => "An editor for groff documents written with the mom macros, with a live PDF preview.",
        (Key::AboutText, Lang::Es) => "Un editor de documentos groff escritos con las macros mom, con vista previa del PDF en vivo.",
        (Key::Version, Lang::En) => "Version",
        (Key::Version, Lang::Es) => "Versión",
        (Key::General, Lang::En) => "General",
        (Key::General, Lang::Es) => "General",
        (Key::EditorAndCompilation, Lang::En) => "Editor and compilation",
        (Key::EditorAndCompilation, Lang::Es) => "Editor y compilación",
        (Key::PreprocessorsAndLog, Lang::En) => "Preprocessors and log",
        (Key::PreprocessorsAndLog, Lang::Es) => "Preprocesadores y registro",
        (Key::FontFolders, Lang::En) => "Extra font folders",
        (Key::FontFolders, Lang::Es) => "Carpetas de fuentes extra",
        (Key::Developer, Lang::En) => "Developed by",
        (Key::Developer, Lang::Es) => "Desarrollado por",
        (Key::Website, Lang::En) => "Website",
        (Key::Website, Lang::Es) => "Sitio web",
        (Key::MomDocs, Lang::En) => "mom documentation",
        (Key::MomDocs, Lang::Es) => "Documentación de mom",
        (Key::ReportIssue, Lang::En) => "Report an issue",
        (Key::ReportIssue, Lang::Es) => "Reportar un problema",
        (Key::PlainText, Lang::En) => "Plain text",
        (Key::PlainText, Lang::Es) => "Texto plano",
        (Key::AllFiles, Lang::En) => "All files",
        (Key::AllFiles, Lang::Es) => "Todos los archivos",
        (Key::CouldNotWrite, Lang::En) => "could not write {path}: {error}",
        (Key::CouldNotWrite, Lang::Es) => "no se pudo escribir {path}: {error}",
        (Key::PrefsNotSaved, Lang::En) => "Could not save the preferences: {error}",
        (Key::PrefsNotSaved, Lang::Es) => "No se pudieron guardar las preferencias: {error}",
        (Key::ConfigInvalid, Lang::En) => "{path} is not valid",
        (Key::ConfigInvalid, Lang::Es) => "{path} no es válido",
        (Key::ConfigRead, Lang::En) => "could not read {path}",
        (Key::ConfigRead, Lang::Es) => "no se pudo leer {path}",
        (Key::ConfigCreate, Lang::En) => "could not create {path}",
        (Key::ConfigCreate, Lang::Es) => "no se pudo crear {path}",
        (Key::ConfigSerialize, Lang::En) => "could not serialize the configuration",
        (Key::ConfigSerialize, Lang::Es) => "no se pudo serializar la configuración",
        (Key::ConfigWrite, Lang::En) => "could not write {path}",
        (Key::ConfigWrite, Lang::Es) => "no se pudo escribir {path}",
        (Key::EmptyCommand, Lang::En) => "the compile command is empty",
        (Key::EmptyCommand, Lang::Es) => "el comando de compilación está vacío",
        (Key::InvalidCommand, Lang::En) => "the compile command is not valid: {error}",
        (Key::InvalidCommand, Lang::Es) => "el comando de compilación no es válido: {error}",
        (Key::InvalidSource, Lang::En) => "the document path is not valid: {path}",
        (Key::InvalidSource, Lang::Es) => "la ruta del documento no es válida: {path}",
        (Key::SpawnFailed, Lang::En) => "could not run the compiler: {error}",
        (Key::SpawnFailed, Lang::Es) => "no se pudo ejecutar el compilador: {error}",
        (Key::WaitFailed, Lang::En) => "error while waiting for the compiler: {error}",
        (Key::WaitFailed, Lang::Es) => "error al esperar al compilador: {error}",
        (Key::PutPdf, Lang::En) => "could not put the PDF in place: {error}",
        (Key::PutPdf, Lang::Es) => "no se pudo colocar el PDF: {error}",
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == Lang::Es as u8 { Lang::Es } else { Lang::En }
}

/// The text of `key` in the current language.
pub fn t(key: Key) -> &'static str {
    text(lang(), key)
}

/// The text of `key` with each `{name}` replaced.
pub fn fill(key: Key, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(t(key).to_owned(), |text, (name, value)| text.replace(&format!("{{{name}}}"), value))
}

/// "1 error" or "3 errors".
pub fn errors(n: usize) -> String {
    if n == 1 { t(Key::OneError).to_owned() } else { fill(Key::Errors, &[("n", &n.to_string())]) }
}

/// "1 warning" or "3 warnings".
pub fn warnings(n: usize) -> String {
    if n == 1 { t(Key::OneWarning).to_owned() } else { fill(Key::Warnings, &[("n", &n.to_string())]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(text: &str) -> Vec<&str> {
        let mut found: Vec<&str> = text.split('{').skip(1).filter_map(|s| s.split('}').next()).collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn every_text_exists_and_both_languages_use_the_same_placeholders() {
        for &key in ALL_KEYS {
            let (en, es) = (text(Lang::En, key), text(Lang::Es, key));
            assert!(!en.is_empty() && !es.is_empty(), "{key:?}");
            assert_eq!(placeholders(en), placeholders(es), "{key:?}");
        }
    }

    #[test]
    fn the_environment_picks_a_language() {
        let env = |value: &'static str| move |name: &str| (name == "LANG").then(|| value.to_owned());
        assert_eq!(Lang::from_env(env("es_MX.UTF-8")), Lang::Es);
        assert_eq!(Lang::from_env(env("fr_FR")), Lang::En);
        assert_eq!(Lang::from_env(|_| None), Lang::En);
        // LC_ALL wins over LANG
        let both = |name: &str| Some(if name == "LC_ALL" { "es_ES" } else { "en_US" }.to_owned());
        assert_eq!(Lang::from_env(both), Lang::Es);
    }

    #[test]
    fn config_code_wins_and_filling_replaces_every_name() {
        assert_eq!(Lang::configured("es"), Lang::Es);
        assert_eq!(Lang::configured("en"), Lang::En);
        set(Lang::En);
        assert_eq!(
            fill(Key::CouldNotRead, &[("path", "a.mom"), ("error", "denied")]),
            "could not read a.mom: denied"
        );
        assert_eq!(errors(1), "1 error");
        assert_eq!(warnings(3), "3 warnings");
    }
}
