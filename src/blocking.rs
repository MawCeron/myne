// SPDX-License-Identifier: GPL-3.0-or-later
//! Blocking work (pdfmom, pdfium, a sleep) on a thread of its own. Inside an `async` block it would
//! hold the task that polls it, and `Task::batch` polls its parts in one task, so anything batched
//! with it would wait.

use iced::futures::channel::oneshot;

pub async fn run<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> T {
    let (done, result) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = done.send(job());
    });
    result.await.expect("the worker thread ended without an answer")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_back_what_the_job_returns() {
        let answer = iced::futures::executor::block_on(run(|| 6 * 7));
        assert_eq!(answer, 42);
    }
}
