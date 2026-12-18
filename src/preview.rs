// SPDX-License-Identifier: GPL-3.0-or-later
//! The PDF preview: pages stacked in a scrollable, each drawn by pdfium only while it is near the
//! view. Memory follows the window and not the document: at most `KEEP` rendered pages are held,
//! the ones closest to what is on screen.

use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;
use std::time::Duration;

use iced::widget::image::Handle;
use iced::widget::{column, container, image, scrollable, text};
use iced::{Color, Element, Fill, Task};

use crate::i18n::{self, Key};
use crate::blocking;
use crate::pdf;
use crate::theme::{self, Palette};

/// Space between pages and around them, in pixels.
pub fn scroll_id() -> iced::widget::Id {
    iced::widget::Id::new("preview-scroll")
}

/// No page is drawn wider than this many pixels, whatever the zoom and the screen.
const MAX_WIDTH: f32 = 4096.0;
const GAP: f32 = 12.0;
/// Pages drawn at the same time: each holds a few copies of a bitmap while it is drawn.
const IN_FLIGHT: usize = 2;
/// Rendered pages kept; the rest is dropped, farthest from the view first.
const KEEP: usize = 8;
/// Width of the scroll bar, which the view loses to it.
const SCROLLBAR: f32 = 10.0;
const ZOOM_MIN: f32 = 0.25;
const ZOOM_MAX: f32 = 4.0;
/// How long the zoom must rest before the pages are drawn again at the new size.
const SETTLE: Duration = Duration::from_millis(150);

pub struct Preview {
    path: Option<PathBuf>,
    /// Width and height of every page, in points.
    sizes: Vec<(f32, f32)>,
    zoom: f32,
    /// The zoom the pages are drawn at. While `zoom` changes, the old images are stretched.
    drawn_zoom: f32,
    pages: Vec<Rendered>,
    /// Pages being drawn now.
    pending: HashSet<usize>,
    /// Changes with the document and with `drawn_zoom`; results of an older one are dropped.
    generation: u64,
    zoom_tick: u64,
    /// Scroll offset and height of the view, and its width.
    view: (f32, f32),
    view_width: f32,
    /// The zoom follows the width of the view, so a page always fills it.
    fit: bool,
    scale: f32,
    /// The last compilation failed: the pages shown are those of an earlier one.
    stale: bool,
    error: Option<String>,
}

struct Rendered {
    page: usize,
    generation: u64,
    handle: Handle,
}

#[derive(Debug, Clone)]
pub enum Message {
    Sizes(u64, Result<Vec<(f32, f32)>, String>),
    Drawn { generation: u64, page: usize, result: Result<(u32, u32, Vec<u8>), String> },
    Scrolled { y: f32, height: f32, width: f32 },
    /// The width the view now has, when the window or the divider moved it.
    ViewWidth(f32),
    /// The wheel turned over the view (the application decides if that is a zoom).
    Wheel(f32),
    /// The pointer moved over the view.
    Moved,
    /// The screen's scale factor: pages are drawn at it, so they stay sharp on HiDPI.
    Scale(f32),
    ZoomIn,
    ZoomOut,
    /// Zoom so the widest page fills the view, and keep doing so as the view changes.
    ZoomFit,
    ZoomSettled(u64),
}

impl Preview {
    pub fn new() -> Self {
        Self {
            path: None,
            sizes: Vec::new(),
            zoom: 1.0,
            drawn_zoom: 1.0,
            pages: Vec::new(),
            pending: HashSet::new(),
            generation: 0,
            zoom_tick: 0,
            view: (0.0, 800.0),
            view_width: 0.0,
            fit: true,
            scale: 1.0,
            stale: false,
            error: None,
        }
    }

    /// How far down the view is scrolled.
    pub fn scroll_y(&self) -> f32 {
        self.view.0
    }

    /// Marks that the pages shown are from before a failed compilation.
    pub fn set_stale(&mut self, stale: bool) {
        self.stale = stale && !self.sizes.is_empty();
    }

    pub fn page_count(&self) -> usize {
        self.sizes.len()
    }

    /// The page in the middle of the view, from 1; 0 when there is no document.
    pub fn current_page(&self) -> usize {
        if self.sizes.is_empty() {
            return 0;
        }
        let heights = self.heights();
        let tops = page_tops(&heights);
        let middle = self.view.0 + self.view.1 / 2.0;
        tops.iter().rposition(|&t| t <= middle).map_or(1, |i| i + 1)
    }

    /// Where to scroll to start the page before or after the current one, if there is one.
    pub fn page_target(&self, forward: bool) -> Option<f32> {
        let page = self.current_page();
        let target = if forward { page + 1 } else { page.checked_sub(1)? };
        if target == 0 || target > self.sizes.len() {
            return None;
        }
        Some((page_tops(&self.heights())[target - 1] - GAP).max(0.0))
    }

    pub fn zoom_percent(&self) -> u32 {
        (self.zoom * 100.0).round() as u32
    }

    /// Shows the PDF at `path`, or shows it again after it changed on disk. The images on screen
    /// stay until the new ones are drawn.
    pub fn load(&mut self, path: PathBuf) -> Task<Message> {
        self.stale = false;
        self.generation += 1;
        self.pending.clear();
        self.error = None;
        self.path = Some(path.clone());
        let generation = self.generation;
        Task::perform(blocking::run(move || pdf::page_sizes(&path)), move |r| Message::Sizes(generation, r))
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Sizes(generation, _) if generation != self.generation => Task::none(),
            Message::Sizes(_, Ok(sizes)) => {
                self.sizes = sizes;
                let count = self.sizes.len();
                self.pages.retain(|r| r.page < count);
                Task::batch([self.apply_fit(), self.request()])
            }
            Message::Sizes(_, Err(error)) => {
                self.error = Some(error);
                self.sizes.clear();
                self.pages.clear();
                Task::none()
            }
            Message::Drawn { generation, .. } if generation != self.generation => Task::none(),
            Message::Drawn { generation, page, result } => {
                self.pending.remove(&page);
                match result {
                    // the view moved on while it was drawn: not worth keeping
                    Ok(_) if !self.near_view().contains(&page) => {}
                    Ok((w, h, rgba)) => {
                        self.pages.retain(|r| r.page != page);
                        self.pages.push(Rendered { page, generation, handle: Handle::from_rgba(w, h, rgba) });
                        self.evict();
                    }
                    Err(error) => self.error = Some(error),
                }
                self.request()
            }
            Message::Scrolled { y, height, width } => {
                self.view = (y, height);
                let resized = std::mem::replace(&mut self.view_width, width) != width;
                let fit = if resized { self.apply_fit() } else { Task::none() };
                Task::batch([fit, self.request()])
            }
            Message::ViewWidth(width) => {
                if std::mem::replace(&mut self.view_width, width) != width {
                    self.apply_fit()
                } else {
                    Task::none()
                }
            }
            Message::Wheel(_) | Message::Moved => Task::none(),
            Message::Scale(scale) => {
                if (scale - self.scale).abs() < 0.01 {
                    return Task::none();
                }
                self.scale = scale;
                self.generation += 1;
                self.pending.clear();
                self.request()
            }
            Message::ZoomIn => {
                self.fit = false;
                self.set_zoom(self.zoom * 1.25)
            }
            Message::ZoomOut => {
                self.fit = false;
                self.set_zoom(self.zoom / 1.25)
            }
            Message::ZoomFit => {
                self.fit = true;
                self.apply_fit()
            }
            Message::ZoomSettled(tick) if tick == self.zoom_tick && self.zoom != self.drawn_zoom => {
                self.drawn_zoom = self.zoom;
                self.generation += 1;
                self.pending.clear();
                self.request()
            }
            Message::ZoomSettled(_) => Task::none(),
        }
    }

    /// `zooming`: the command key is held, so the wheel zooms instead of scrolling.
    pub fn view(&self, p: &Palette, zooming: bool) -> Element<'_, Message> {
        let p = *p;
        if let Some(error) = &self.error {
            return container(text(error.as_str()).size(13).color(p.dim)).padding(GAP).width(Fill).height(Fill).into();
        }
        if self.sizes.is_empty() {
            // nothing to show yet: say what to do
            return container(text(i18n::t(Key::PressToCompile)).size(13).color(p.dim)).center(Fill).into();
        }
        let mut pages = column![].spacing(GAP).padding(GAP).align_x(iced::Center);
        for (i, &(w, h)) in self.sizes.iter().enumerate() {
            let (w, h) = (w * pdf::PX_PER_POINT * self.zoom, h * pdf::PX_PER_POINT * self.zoom);
            let paper = container(match self.pages.iter().find(|r| r.page == i) {
                Some(r) => Element::from(image(r.handle.clone()).width(w).height(h)),
                None => Element::from(text("")),
            })
            .width(w)
            .height(h)
            .style(|_| container::Style { background: Some(Color::WHITE.into()), ..Default::default() });
            pages = pages.push(paper);
        }
        // as wide as the view at least, so pages narrower than it sit in the middle
        let widest = self.sizes.iter().map(|&(w, _)| w).fold(0.0, f32::max) * pdf::PX_PER_POINT * self.zoom;
        let pages = container(pages).center_x((widest + 2.0 * GAP).max(self.view_width));
        let area = scrollable(pages)
            .id(scroll_id())
            .direction(scrollable::Direction::Both {
                vertical: theme::rail(),
                horizontal: theme::rail(),
            })
            .style(move |_, status| theme::thin(&p, status))
            .on_scroll(|v| Message::Scrolled {
                y: v.absolute_offset().y,
                height: v.bounds().height,
                width: v.bounds().width,
            })
            .width(Fill)
            .height(Fill);
        // A layer over the scrollable that takes the wheel only while zooming. The scrollable does not
        // hand the wheel to what is inside it for a moment after it scrolled, so the layer goes over it,
        // and always there so that the tree does not change when the key goes down or up.
        let mut wheel = iced::widget::mouse_area(iced::widget::Space::new().width(Fill).height(Fill)).on_move(|_| Message::Moved);
        if zooming {
            wheel = wheel.on_scroll(|delta| match delta {
                iced::mouse::ScrollDelta::Lines { y, .. } | iced::mouse::ScrollDelta::Pixels { y, .. } => Message::Wheel(y),
            });
        }
        let area = iced::widget::stack![area, wheel];
        let mut body = column![].width(Fill).height(Fill);
        if self.stale {
            body = body.push(
                container(text(i18n::t(Key::FailedKept)).size(13).color(p.warning))
                    .padding([6, 12])
                    .width(Fill)
                    .style(move |_| container::Style {
                        background: Some(p.bg.into()),
                        border: p.edge(),
                        ..container::Style::default()
                    }),
            );
        }
        container(body.push(area))
            .style(move |_| container::Style { background: Some(p.canvas.into()), ..Default::default() })
            .into()
    }

    /// The zoom at which the widest page fills the view (never more than 100 %), if the view and the
    /// pages are known.
    fn fit_zoom(&self) -> Option<f32> {
        let widest = self.sizes.iter().map(|&(w, _)| w).fold(0.0, f32::max) * pdf::PX_PER_POINT;
        let room = self.view_width - 2.0 * GAP - SCROLLBAR;
        (widest > 0.0 && room > 0.0).then(|| (room / widest).clamp(ZOOM_MIN, 1.0))
    }

    fn apply_fit(&mut self) -> Task<Message> {
        match self.fit_zoom() {
            Some(zoom) if self.fit && (zoom - self.zoom).abs() > 0.002 => self.set_zoom(zoom),
            _ => Task::none(),
        }
    }

    fn set_zoom(&mut self, zoom: f32) -> Task<Message> {
        self.zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        self.zoom_tick += 1;
        let tick = self.zoom_tick;
        Task::perform(blocking::run(|| std::thread::sleep(SETTLE)), move |()| Message::ZoomSettled(tick))
    }

    fn heights(&self) -> Vec<f32> {
        self.sizes.iter().map(|&(_, h)| h * pdf::PX_PER_POINT * self.zoom).collect()
    }

    fn near_view(&self) -> Range<usize> {
        let heights = self.heights();
        visible(&page_tops(&heights), &heights, self.view.0, self.view.1)
    }

    /// Draws the pages near the view that are not drawn yet at the current generation.
    fn request(&mut self) -> Task<Message> {
        let Some(path) = self.path.clone() else { return Task::none() };
        let mut tasks = Vec::new();
        // the pages closest to the middle of the view first
        let middle = self.view.0 + self.view.1 / 2.0;
        let heights = self.heights();
        let tops = page_tops(&heights);
        let mut wanted: Vec<usize> = self.near_view().collect();
        wanted.sort_by(|&a, &b| {
            let away = |i: usize| (tops[i] + heights[i] / 2.0 - middle).abs();
            away(a).total_cmp(&away(b))
        });
        for page in wanted {
            if self.pending.len() >= IN_FLIGHT {
                break;
            }
            let current = self.pages.iter().any(|r| r.page == page && r.generation == self.generation);
            if current || !self.pending.insert(page) {
                continue;
            }
            let (generation, path) = (self.generation, path.clone());
            let width = (self.sizes[page].0 * pdf::PX_PER_POINT * self.drawn_zoom * self.scale).round().clamp(1.0, MAX_WIDTH) as u32;
            tasks.push(Task::perform(blocking::run(move || pdf::render(&path, page, width)), move |result| {
                Message::Drawn { generation, page, result }
            }));
        }
        Task::batch(tasks)
    }

    fn evict(&mut self) {
        let near = self.near_view();
        while self.pages.len() > KEEP {
            let numbers: Vec<usize> = self.pages.iter().map(|r| r.page).collect();
            match farthest(&numbers, &near) {
                Some(i) => self.pages.swap_remove(i),
                None => break,
            };
        }
    }
}

/// Where each page starts, from the top of the scrolled area.
fn page_tops(heights: &[f32]) -> Vec<f32> {
    let mut top = GAP;
    heights
        .iter()
        .map(|h| {
            let at = top;
            top += h + GAP;
            at
        })
        .collect()
}

/// The pages that show in a view `height` tall scrolled `y`, plus one more on each side so the next
/// one is ready before it is reached.
fn visible(tops: &[f32], heights: &[f32], y: f32, height: f32) -> Range<usize> {
    let shown = |i: usize| tops[i] + heights[i] > y && tops[i] < y + height;
    let Some(first) = (0..tops.len()).find(|&i| shown(i)) else {
        return 0..0;
    };
    let last = (first..tops.len()).take_while(|&i| shown(i)).last().unwrap_or(first);
    first.saturating_sub(1)..(last + 2).min(tops.len())
}

/// The index in `pages` of the page farthest from the `near` range.
fn farthest(pages: &[usize], near: &Range<usize>) -> Option<usize> {
    let distance = |p: usize| p.saturating_sub(near.end.saturating_sub(1)).max(near.start.saturating_sub(p));
    (0..pages.len()).max_by_key(|&i| distance(pages[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tops_stack_with_gaps() {
        assert_eq!(page_tops(&[100.0, 50.0, 10.0]), vec![GAP, 2.0 * GAP + 100.0, 3.0 * GAP + 150.0]);
    }

    #[test]
    fn the_view_shows_its_pages_and_a_neighbour_each_side() {
        let heights = vec![100.0; 10];
        let tops = page_tops(&heights);
        // pages are 112 apart; a view of 150 at y = 400 shows pages 3 and 4 (tops 348 and 460)
        assert_eq!(visible(&tops, &heights, 400.0, 150.0), 2..6);
        assert_eq!(visible(&tops, &heights, 0.0, 50.0), 0..2);
        assert_eq!(visible(&tops, &heights, 5000.0, 50.0), 0..0);
        assert_eq!(visible(&[], &[], 0.0, 50.0), 0..0);
    }

    #[test]
    fn the_last_pages_are_not_asked_past_the_end() {
        let heights = vec![100.0; 3];
        let tops = page_tops(&heights);
        assert_eq!(visible(&tops, &heights, 300.0, 100.0), 1..3);
    }

    #[test]
    fn the_page_farthest_from_the_view_goes_first() {
        let near = 5..8;
        assert_eq!(farthest(&[5, 7, 1, 6, 10], &near), Some(2));
        assert_eq!(farthest(&[5, 7, 6, 12, 2], &near), Some(3));
        assert_eq!(farthest(&[], &near), None);
    }

    #[test]
    fn fit_fills_the_view_but_never_enlarges_a_page() {
        let mut p = Preview::new();
        assert_eq!(p.fit_zoom(), None, "nothing is known yet");
        p.sizes = vec![(612.0, 792.0), (500.0, 700.0)];
        p.view_width = 500.0;
        let fit = p.fit_zoom().unwrap();
        // the widest page, 816 px at 100 %, has 500 - 2 * GAP - SCROLLBAR to fit in
        assert!((fit - (500.0 - 2.0 * GAP - SCROLLBAR) / 816.0).abs() < 1e-4);
        p.view_width = 3000.0;
        assert_eq!(p.fit_zoom(), Some(1.0));
    }

    #[test]
    fn zoom_stays_between_its_limits() {
        let mut p = Preview::new();
        for _ in 0..40 {
            let _ = p.update(Message::ZoomIn);
        }
        assert_eq!(p.zoom, ZOOM_MAX);
        for _ in 0..80 {
            let _ = p.update(Message::ZoomOut);
        }
        assert_eq!(p.zoom, ZOOM_MIN);
    }

    #[test]
    fn the_page_in_the_middle_is_current_and_paging_moves_by_one() {
        let mut p = Preview::new();
        p.sizes = vec![(612.0, 792.0); 3];
        p.view = (0.0, 800.0);
        assert_eq!(p.current_page(), 1);
        assert_eq!(p.page_target(false), None);
        let next = p.page_target(true).unwrap();
        p.view = (next, 800.0);
        assert_eq!(p.current_page(), 2);
        assert!(p.page_target(false).is_some());
        p.view = (1e6, 800.0);
        assert_eq!(p.current_page(), 3);
        assert_eq!(p.page_target(true), None);
    }
}
