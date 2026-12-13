//! **Waking a waiting main loop** (platform-free).
//!
//! Under `ControlFlow::Wait` the loop sleeps in `ALooper_pollOnce` with no
//! timeout, so whatever a bridge or worker reports must wake it, or the
//! report waits for the next unrelated event. `run` installs the waker of
//! its `AndroidApp` here at its start and removes it at its end; every
//! `Mailbox::push`, `Latest::set` and finished `Workers::spawn` task calls
//! [`wake`]. See docs/design/20261213_01_REDRAW_AND_CONTROL_FLOW_PLAN.md,
//! section 3.5.

use std::sync::Mutex;

type Waker = Box<dyn Fn() + Send + Sync>;

static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

/// Wake the main loop if it is waiting. A no-op off Android and before
/// `run` starts. Callable from any thread.
pub(crate) fn wake() {
    if let Some(waker) = WAKER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        waker();
    }
}

/// Set by `run` at its start, cleared at its end.
// Unused on Android until `run` sets it (the redraw plan's step 2).
#[allow(dead_code)]
pub(crate) fn set_waker(waker: Option<Waker>) {
    *WAKER.lock().unwrap_or_else(|e| e.into_inner()) = waker;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mailbox::{Latest, Mailbox};
    use crate::worker::Workers;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // One test, since the waker is process-wide: the reports that must
    // wake the loop do, and nothing wakes once it is cleared. Other tests
    // pushing in parallel can only add wakes, so counts are lower bounds.
    #[test]
    fn reports_wake_the_loop() {
        let count = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&count);
        set_waker(Some(Box::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })));

        let mailbox = Mailbox::new();
        let before = count.load(Ordering::SeqCst);
        mailbox.push(1);
        assert!(count.load(Ordering::SeqCst) > before);

        let latest = Latest::new();
        let before = count.load(Ordering::SeqCst);
        latest.set(1);
        assert!(count.load(Ordering::SeqCst) > before);

        let mut workers = Workers::new();
        let before = count.load(Ordering::SeqCst);
        workers.spawn("wake", || 1).unwrap().join().unwrap();
        assert!(count.load(Ordering::SeqCst) > before);
        assert_eq!(workers.drain(), vec![1]);

        set_waker(None);
        wake();
    }
}
