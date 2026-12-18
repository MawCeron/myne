// SPDX-License-Identifier: GPL-3.0-or-later
//! Myne: editor for groff documents written with the mom macros.

mod about;
mod app;
mod blocking;
mod code_view;
mod compiler;
mod config;
mod doc;
mod i18n;
mod log;
mod preferences;
mod editor;
mod help;
mod pdf;
mod preview;
mod search;
mod syntax;
mod theme;

use iced::window;

pub const APP_ID: &str = "dev.calmecac.Myne";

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
    i18n::set(i18n::Lang::configured(&config::Config::load().0.language));
    let path = std::env::args_os().nth(1).map(Into::into);
    // the application id ties the window to its .desktop file; only the Linux backends have one
    #[cfg(target_os = "linux")]
    let platform_specific = window::settings::PlatformSpecific { application_id: APP_ID.into(), ..Default::default() };
    #[cfg(not(target_os = "linux"))]
    let platform_specific = window::settings::PlatformSpecific::default();
    iced::application(move || app::App::new(path.clone()), app::App::update, app::App::view)
        .title(app::App::title)
        .theme(app::App::theme)
        .subscription(app::App::subscription)
        .font(include_bytes!("../assets/fonts/FiraCode-Regular.ttf").as_slice())
        .window(window::Settings {
            size: iced::Size::new(960.0, 640.0),
            min_size: Some(iced::Size::new(480.0, 320.0)),
            position: window::Position::Centered,
            // closing asks about unsaved changes first
            exit_on_close_request: false,
            // 64x64 pixels, RGBA, drawn from data/icons/hicolor/scalable/apps/dev.calmecac.Myne.svg
            icon: window::icon::from_rgba(include_bytes!("../assets/icon-64.rgba").to_vec(), 64, 64).ok(),
            platform_specific,
            ..Default::default()
        })
        .run()
}
