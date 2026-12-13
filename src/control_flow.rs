//! **How the main loop waits, and what a vsync carries** (platform-free).
//!
//! [`ControlFlow`] is winit's: after each iteration the app says whether the
//! loop polls on at once ([`ControlFlow::Poll`]), waits for something to
//! happen ([`ControlFlow::Wait`]) or waits no later than an instant
//! ([`ControlFlow::WaitUntil`]). [`Vsync`] is what
//! `android::MobileApp::redraw_requested` is given: the frame's time and the
//! display's refresh period, as AChoreographer reported them.
//!
//! See `docs/design/20261213_01_REDRAW_AND_CONTROL_FLOW_PLAN.md`.

use std::time::{Duration, Instant};

/// How the main loop waits after an iteration, as winit's `ControlFlow`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ControlFlow {
    /// Do not wait: poll for events and run the next iteration at once.
    Poll,
    /// Wait until an event, a bridge report, a wake or a due redraw.
    #[default]
    Wait,
    /// As `Wait`, but no later than this instant.
    WaitUntil(Instant),
}

impl ControlFlow {
    /// The `ALooper_pollOnce` timeout for this flow at `now`: `Some(ZERO)`
    /// for `Poll`, `None` (infinite) for `Wait`, and for `WaitUntil(t)` the
    /// time to `t` rounded *up* to whole milliseconds (a deadline 0.4 ms
    /// away waits 1 ms rather than spinning at 0), or `Some(ZERO)` if `t`
    /// has passed.
    pub fn poll_timeout(self, now: Instant) -> Option<Duration> {
        match self {
            ControlFlow::Poll => Some(Duration::ZERO),
            ControlFlow::Wait => None,
            ControlFlow::WaitUntil(deadline) => {
                let left = deadline.saturating_duration_since(now);
                let millis = left.as_nanos().div_ceil(1_000_000);
                Some(Duration::from_millis(
                    u64::try_from(millis).unwrap_or(u64::MAX),
                ))
            }
        }
    }

    /// The flow that waits as `timeout` did in 0.5.12, for the default
    /// `control_flow`: `Some(ZERO)` is `Poll`, `None` is `Wait`, and
    /// `Some(d)` is `WaitUntil(now + d)` (`Wait` if that instant cannot be
    /// represented).
    pub fn from_poll_timeout(timeout: Option<Duration>, now: Instant) -> Self {
        match timeout {
            None => ControlFlow::Wait,
            Some(d) if d.is_zero() => ControlFlow::Poll,
            Some(d) => now
                .checked_add(d)
                .map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
        }
    }
}

/// One vsync, as AChoreographer reported it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Vsync {
    /// The frame's time from the choreographer, in nanoseconds of
    /// `CLOCK_MONOTONIC` (the clock `std::time::Instant` reads on Android).
    pub frame_time_nanos: i64,
    /// The display's refresh period in nanoseconds: the median of the last
    /// 8 intervals between frame callbacks, or, before 8 have come, the
    /// refresh period the display reported (API 30 and later), else
    /// 16,666,667 (60 Hz).
    pub period_nanos: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_never_waits() {
        let now = Instant::now();
        assert_eq!(ControlFlow::Poll.poll_timeout(now), Some(Duration::ZERO));
    }

    #[test]
    fn wait_waits_forever() {
        let now = Instant::now();
        assert_eq!(ControlFlow::Wait.poll_timeout(now), None);
        assert_eq!(ControlFlow::default(), ControlFlow::Wait);
    }

    #[test]
    fn wait_until_waits_whole_milliseconds() {
        let now = Instant::now();
        let flow = ControlFlow::WaitUntil(now + Duration::from_millis(25));
        assert_eq!(flow.poll_timeout(now), Some(Duration::from_millis(25)));
    }

    #[test]
    fn wait_until_rounds_up() {
        let now = Instant::now();
        let flow = ControlFlow::WaitUntil(now + Duration::from_micros(400));
        assert_eq!(flow.poll_timeout(now), Some(Duration::from_millis(1)));
        let flow = ControlFlow::WaitUntil(now + Duration::from_micros(2_001));
        assert_eq!(flow.poll_timeout(now), Some(Duration::from_millis(3)));
    }

    #[test]
    fn wait_until_a_past_deadline_does_not_wait() {
        let now = Instant::now();
        let later = now + Duration::from_millis(10);
        assert_eq!(
            ControlFlow::WaitUntil(now).poll_timeout(later),
            Some(Duration::ZERO)
        );
        assert_eq!(
            ControlFlow::WaitUntil(later).poll_timeout(later),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn from_poll_timeout_keeps_0_5_12_waits() {
        let now = Instant::now();
        assert_eq!(
            ControlFlow::from_poll_timeout(Some(Duration::ZERO), now),
            ControlFlow::Poll
        );
        assert_eq!(ControlFlow::from_poll_timeout(None, now), ControlFlow::Wait);
        let hundred = Duration::from_millis(100);
        let flow = ControlFlow::from_poll_timeout(Some(hundred), now);
        assert_eq!(flow, ControlFlow::WaitUntil(now + hundred));
        assert_eq!(flow.poll_timeout(now), Some(hundred));
    }
}
