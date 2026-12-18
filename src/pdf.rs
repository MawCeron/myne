// SPDX-License-Identifier: GPL-3.0-or-later
//! PDF pages through pdfium. The library is loaded once, from the folder of the executable first
//! and then from the system; a document is opened for each call, which is cheap for the documents
//! groff makes.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use pdfium_render::prelude::*;

/// Pixels per PDF point at 100 % zoom: a 96 dpi screen.
pub const PX_PER_POINT: f32 = 96.0 / 72.0;

/// pdfium is not safe to use from several threads at once, not even on different documents, and the
/// binding only locks each call, not a whole open-and-draw. One job at a time.
static BUSY: Mutex<()> = Mutex::new(());

static PDFIUM: OnceLock<Result<Pdfium, String>> = OnceLock::new();

fn pdfium() -> Result<&'static Pdfium, String> {
    PDFIUM
        .get_or_init(|| {
            // beside the executable (a build or the archive), then where the .deb and .rpm put it
            let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
            beside
                .into_iter()
                .chain([PathBuf::from("/usr/lib/myne")])
                .find_map(|dir| Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&dir)).ok())
                .map(Ok)
                .unwrap_or_else(Pdfium::bind_to_system_library)
                .map(Pdfium::new)
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Width and height of every page, in PDF points.
pub fn page_sizes(path: &Path) -> Result<Vec<(f32, f32)>, String> {
    let _one_at_a_time = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let doc = pdfium()?.load_pdf_from_file(path, None).map_err(|e| e.to_string())?;
    // The sizes by index: the pages themselves are not loaded, which is what makes `iter` slow.
    let sizes = doc.pages().page_sizes().map_err(|e| e.to_string())?;
    Ok(sizes.iter().map(|r| (r.width().value, r.height().value)).collect())
}

/// One page drawn `width` pixels wide: `(width, height, RGBA bytes)`.
pub fn render(path: &Path, index: usize, width: u32) -> Result<(u32, u32, Vec<u8>), String> {
    let _one_at_a_time = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let doc = pdfium()?.load_pdf_from_file(path, None).map_err(|e| e.to_string())?;
    let index = u16::try_from(index).map_err(|e| e.to_string())?;
    let page = doc.pages().get(index).map_err(|e| e.to_string())?;
    let config = PdfRenderConfig::new().set_target_width(width as i32);
    let bitmap = page.render_with_config(&config).map_err(|e| e.to_string())?;
    Ok((bitmap.width() as u32, bitmap.height() as u32, bitmap.as_rgba_bytes()))
}
