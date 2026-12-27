//! Work that would hold the window: done on a thread of its own, its answer awaited without blocking the interface.
//!
//! A Saga addition, not a port. Every screen that reads a tree, asks a site or writes a file in the background goes through [`thread`] and [`answer`], instead of its own channel and its own waiting loop.

use std::sync::mpsc;
use std::time::Duration;

use gpui::AsyncApp;

/// Run `work` on a thread of its own; its answer comes on the receiver.
pub(crate) fn thread<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> mpsc::Receiver<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        // The receiver is gone when the screen that asked is closed: the answer is then for nobody.
        let _ = tx.send(work());
    });
    rx
}

/// The answer of a thread, looked for every `every`; `waiting` runs each time it is not there yet, to redraw a progress. `None` when the thread ended without an answer (it panicked).
pub(crate) async fn answer<T>(
    rx: &mpsc::Receiver<T>,
    every: Duration,
    cx: &mut AsyncApp,
    mut waiting: impl FnMut(&mut AsyncApp),
) -> Option<T> {
    loop {
        match rx.try_recv() {
            Ok(answer) => return Some(answer),
            Err(mpsc::TryRecvError::Empty) => {
                waiting(cx);
                cx.background_executor().timer(every).await;
            }
            Err(mpsc::TryRecvError::Disconnected) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    async fn an_answer_already_there_is_given_without_waiting(cx: &mut gpui::TestAppContext) {
        let (tx, rx) = mpsc::channel();
        tx.send(7).expect("the receiver is alive");
        let mut cx = cx.to_async();
        let mut waited = 0;
        let got = answer(&rx, Duration::from_secs(3600), &mut cx, |_| waited += 1).await;
        assert_eq!(got, Some(7));
        assert_eq!(waited, 0);
    }

    #[gpui::test]
    async fn a_thread_that_ended_without_an_answer_is_told(cx: &mut gpui::TestAppContext) {
        let (tx, rx) = mpsc::channel::<i32>();
        drop(tx);
        let mut cx = cx.to_async();
        let got = answer(&rx, Duration::from_secs(3600), &mut cx, |_| {}).await;
        assert_eq!(got, None);
    }

    #[gpui::test]
    async fn the_work_of_a_thread_comes_back(cx: &mut gpui::TestAppContext) {
        let rx = thread(|| 6 * 7);
        assert_eq!(rx.recv(), Ok(42));
        let _ = cx;
    }
}
