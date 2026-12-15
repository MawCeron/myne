// SPDX-License-Identifier: GPL-3.0-or-later
//! Myne: editor for groff documents written with the mom macros.

mod app;
mod blocking;
mod code_view;
mod compiler;
mod config;
mod editor;
mod pdf;
mod preview;
mod syntax;
mod theme;

use iced::window;

pub const APP_ID: &str = "dev.calmecac.Myne";

/// Loads the translations for the user's language from the first data
/// directory that has Myne's.
// ponytail: gettext for now; step 5 of the iced migration replaces it.
fn init_locale() {
    use gettextrs::{
        bind_textdomain_codeset, bindtextdomain, setlocale, textdomain, LocaleCategory,
    };
    // SAFETY: called first thing in main, before any other thread exists.
    unsafe {
        let language = config::Config::load().0.language;
        if !language.is_empty() {
            std::env::set_var("LANGUAGE", language);
        }
        setlocale(LocaleCategory::LcAll, "");
    }
    let dir = dirs::data_dir()
        .into_iter()
        .chain(["/usr/local/share".into(), "/usr/share".into()])
        .map(|d| d.join("locale"))
        .find(|d| {
            std::fs::read_dir(d).is_ok_and(|langs| {
                langs
                    .flatten()
                    .any(|l| l.path().join("LC_MESSAGES/myne.mo").exists())
            })
        });
    if let Some(dir) = dir {
        let _ = bindtextdomain("myne", dir);
    }
    let _ = bind_textdomain_codeset("myne", "UTF-8");
    let _ = textdomain("myne");
}

/// Page bitmaps are megabytes, made and dropped on pool threads. With glibc's default, after the first
/// free of one the allocator starts serving such sizes from per-thread heaps that never give the
/// memory back, and the resident size grows with every page seen. A fixed threshold keeps them in
/// `mmap`, returned at once.
// ponytail: glibc only; Windows and macOS have other allocators, measure there before adding anything.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn fix_big_allocations() {
    // SAFETY: plain call at the start of main, before any thread exists.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 128 * 1024);
    }
}

fn main() -> iced::Result {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    fix_big_allocations();
    init_locale();
    let path = std::env::args_os().nth(1).map(Into::into);
    iced::application(move || app::App::new(path.clone()), app::App::update, app::App::view)
        .title(app::App::title)
        .theme(app::App::theme)
        .subscription(app::App::subscription)
        .font(include_bytes!("../assets/fonts/FiraCode-Regular.ttf").as_slice())
        .window(window::Settings {
            size: iced::Size::new(960.0, 640.0),
            min_size: Some(iced::Size::new(480.0, 320.0)),
            position: window::Position::Centered,
            platform_specific: window::settings::PlatformSpecific {
                application_id: APP_ID.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .run()
}
