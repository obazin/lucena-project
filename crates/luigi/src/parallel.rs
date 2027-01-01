//! The parts of a large text, each looked at by one of a few threads: what opening a file does to every byte before the first game is read.

use std::num::NonZeroUsize;
use std::panic::resume_unwind;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, Builder};

/// The bytes a thread takes at a time: enough for the time to start a thread not to count.
pub(crate) const PART: usize = 4 * 1024 * 1024;

/// How many threads are worth starting for `length` bytes, `most` at most: one a part, and no more than the machine runs at once.
pub(crate) fn threads_for(length: usize, most: usize) -> usize {
    let available = thread::available_parallelism().map_or(1, NonZeroUsize::get);
    (length / PART).min(most).min(available).max(1)
}

/// Whether `is_so` answers yes for one of `parts`, asked from `threads` threads, this one among them, until one does. A thread the system refuses to start leaves its work to the others.
pub(crate) fn any<Part>(
    threads: usize,
    parts: impl Iterator<Item = Part> + Send,
    is_so: impl Fn(Part) -> bool + Sync,
) -> bool {
    let parts = Mutex::new(parts);
    let found = AtomicBool::new(false);
    let next = || parts.lock().ok().and_then(|mut parts| parts.next());
    let work = || {
        while !found.load(Ordering::Relaxed)
            && let Some(part) = next()
        {
            if is_so(part) {
                found.store(true, Ordering::Relaxed);
            }
        }
    };
    thread::scope(|scope| {
        let start = |_| Builder::new().spawn_scoped(scope, work).ok();
        let workers: Vec<_> = (1..threads).map_while(start).collect();
        work();
        // The scope waits for the work of a thread, not for its end: joined, none is left behind when many files are opened in a row.
        for worker in workers {
            if let Err(panic) = worker.join() {
                resume_unwind(panic);
            }
        }
    });
    found.into_inner()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{PART, any, threads_for};

    #[test]
    fn a_small_text_keeps_to_one_thread() {
        assert_eq!(threads_for(0, 8), 1);
        assert_eq!(threads_for(2 * PART - 1, 8), 1);
        assert!(threads_for(100 * PART, 3) <= 3);
    }

    #[test]
    fn every_part_is_asked_until_one_answers_yes() {
        for threads in [1, 4, 8] {
            let sum = AtomicUsize::new(0);
            assert!(!any(threads, 1..=100, |number| {
                sum.fetch_add(number, Ordering::Relaxed);
                false
            }));
            assert_eq!(sum.into_inner(), 5050, "{threads} threads");
            assert!(any(threads, 1..=100, |number| number == 77));
            assert!(!any(threads, std::iter::empty::<usize>(), |_| true));
        }
    }
}
