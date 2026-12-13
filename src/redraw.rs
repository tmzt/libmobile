//! **When a redraw is due** (platform-free, so its rules are host tests).
//!
//! The Android loop keeps one [`RedrawState`] for the process, behind a
//! `Mutex`: `android::request_redraw` (any thread), the choreographer's
//! frame callback (the `libmobile-vsync` thread) and the main loop all
//! reach it there. It answers two questions: must a frame callback be
//! posted now, and must the app's `redraw_requested` be called now.
//!
//! The rules (docs/design/20261213_01_REDRAW_AND_CONTROL_FLOW_PLAN.md,
//! sections 2 and 3.1, and its amendment of 2026-12-13 01:16 EST):
//!
//! * a frame callback is posted only while a redraw is pending, a window
//!   exists and the activity is resumed, and never while one is
//!   outstanding, so several requests before a vsync are one redraw;
//! * a redraw is due once a callback has fired for a pending request;
//!   delivering it clears the request and the vsync, so a request made
//!   inside `redraw_requested` waits for the following vsync;
//! * a request made with no window, or while paused, stays pending and
//!   posts at `WindowCreated` or `Resume`; a window going, or a `Pause`,
//!   drops a vsync not yet used, never the request, and forgets the
//!   outstanding callback: Android may hold a hidden app's callbacks, and a
//!   second callback later is harmless (a stray one is ignored, and two for
//!   one frame are one interval of zero, not counted);
//! * the refresh period is the median of the last 8 intervals between
//!   callbacks, or before 8 have come the period the display reported,
//!   else 60 Hz.

use crate::control_flow::Vsync;

/// The refresh period assumed before any is known: 60 Hz.
pub(crate) const DEFAULT_PERIOD_NANOS: i64 = 16_666_667;

/// How many intervals the period's median is taken over.
const INTERVALS: usize = 8;

/// An interval longer than this is not between two successive vsyncs (the
/// callbacks are posted only on request, so an idle gap can be seconds)
/// and is not counted.
const MAX_INTERVAL_NANOS: i64 = 100_000_000;

/// The redraw state machine; see the module documentation.
#[derive(Debug)]
pub(crate) struct RedrawState {
    /// `request` since the last delivery.
    pending: bool,
    /// A frame callback is outstanding.
    posted: bool,
    /// A callback has fired for a pending request and not yet been used.
    vsync: Option<Vsync>,
    /// Between `WindowCreated` and `WindowDestroyed`.
    window: bool,
    /// Between `Resume` and `Pause`.
    resumed: bool,
    period: Period,
}

impl RedrawState {
    pub(crate) const fn new() -> Self {
        RedrawState {
            pending: false,
            posted: false,
            vsync: None,
            window: false,
            resumed: false,
            period: Period::new(),
        }
    }

    /// Whether a frame callback may be posted for a pending request.
    fn live(&self) -> bool {
        self.window && self.resumed
    }

    /// Post a frame callback if one is wanted and none is outstanding.
    fn want_post(&mut self) -> bool {
        if self.pending && self.live() && !self.posted && self.vsync.is_none() {
            self.posted = true;
            true
        } else {
            false
        }
    }

    /// A request: `true` when a frame callback must now be posted (pending,
    /// a window, resumed, and none outstanding).
    pub(crate) fn request(&mut self) -> bool {
        self.pending = true;
        self.want_post()
    }

    /// The frame callback fired at `frame_time_nanos`. Returns `true` when
    /// it made a redraw due, so the main loop must be woken; a stray
    /// callback (nothing pending, no window, paused) returns `false`.
    pub(crate) fn vsync(&mut self, frame_time_nanos: i64) -> bool {
        self.posted = false;
        self.period.frame(frame_time_nanos);
        if self.pending && self.live() {
            self.vsync = Some(Vsync {
                frame_time_nanos,
                period_nanos: self.period.nanos(),
            });
            true
        } else {
            false
        }
    }

    /// The display reported its refresh period (API 30's refresh-rate
    /// callback), used until 8 intervals have been measured.
    pub(crate) fn display_period(&mut self, nanos: i64) {
        self.period.display = (nanos > 0).then_some(nanos);
    }

    /// The last known refresh period, in nanoseconds.
    pub(crate) fn period_nanos(&self) -> i64 {
        self.period.nanos()
    }

    /// `WindowCreated`: as [`request`](Self::request) for a request made
    /// with no window.
    pub(crate) fn window_created(&mut self) -> bool {
        self.window = true;
        self.want_post()
    }

    /// `WindowDestroyed`: drops a vsync not yet used, keeps the request.
    pub(crate) fn window_destroyed(&mut self) {
        self.window = false;
        self.vsync = None;
        self.posted = false;
    }

    /// `Resume`: as [`window_created`](Self::window_created) for a request
    /// made while paused.
    pub(crate) fn resumed(&mut self) -> bool {
        self.resumed = true;
        self.want_post()
    }

    /// `Pause`: drops a vsync not yet used, keeps the request.
    pub(crate) fn paused(&mut self) {
        self.resumed = false;
        self.vsync = None;
        self.posted = false;
    }

    /// The start or end of a run of the main loop: no window, not resumed,
    /// and the old run's vsync dropped. A request made before the run keeps
    /// its place at the start; `clear_pending` drops it at the end. The
    /// measured period stays, since the display has not changed.
    pub(crate) fn reset(&mut self, clear_pending: bool) {
        self.window = false;
        self.resumed = false;
        self.vsync = None;
        self.posted = false;
        if clear_pending {
            self.pending = false;
        }
    }

    /// A redraw is due now: the next poll must not wait.
    pub(crate) fn has_due(&self) -> bool {
        self.pending && self.live() && self.vsync.is_some()
    }

    /// At the end of an iteration: `Some(vsync)` when the app's
    /// `redraw_requested` must be called now (pending, a window, resumed, a
    /// vsync seen). Clears `pending` and `vsync`.
    pub(crate) fn take_due(&mut self) -> Option<Vsync> {
        if !self.has_due() {
            return None;
        }
        self.pending = false;
        self.vsync.take()
    }
}

/// The refresh period: the median of the last [`INTERVALS`] intervals
/// between frame callbacks.
#[derive(Debug)]
struct Period {
    last: Option<i64>,
    intervals: [i64; INTERVALS],
    /// How many of `intervals` are filled (up to `INTERVALS`).
    count: usize,
    /// Where the next interval goes.
    next: usize,
    /// What the display reported, if it did.
    display: Option<i64>,
}

impl Period {
    const fn new() -> Self {
        Period {
            last: None,
            intervals: [0; INTERVALS],
            count: 0,
            next: 0,
            display: None,
        }
    }

    fn frame(&mut self, frame_time_nanos: i64) {
        if let Some(last) = self.last.replace(frame_time_nanos) {
            let interval = frame_time_nanos.saturating_sub(last);
            if interval > 0 && interval <= MAX_INTERVAL_NANOS {
                self.intervals[self.next] = interval;
                self.next = (self.next + 1) % INTERVALS;
                self.count = (self.count + 1).min(INTERVALS);
            }
        }
    }

    fn nanos(&self) -> i64 {
        if self.count < INTERVALS {
            return self.display.unwrap_or(DEFAULT_PERIOD_NANOS);
        }
        let mut sorted = self.intervals;
        sorted.sort_unstable();
        // The median of an even count: the mean of the middle two.
        (sorted[INTERVALS / 2 - 1] + sorted[INTERVALS / 2]) / 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A state with a window, resumed.
    fn live() -> RedrawState {
        let mut state = RedrawState::new();
        assert!(!state.window_created());
        assert!(!state.resumed());
        state
    }

    #[test]
    fn three_requests_post_once() {
        let mut state = live();
        assert!(state.request());
        assert!(!state.request());
        assert!(!state.request());
        assert!(state.vsync(1_000));
        assert!(state.take_due().is_some());
        assert!(state.take_due().is_none());
    }

    #[test]
    fn nothing_is_due_before_the_vsync() {
        let mut state = live();
        assert!(state.request());
        assert!(!state.has_due());
        assert!(state.take_due().is_none());
    }

    #[test]
    fn no_post_without_a_window() {
        let mut state = RedrawState::new();
        assert!(!state.resumed());
        assert!(!state.request());
        assert!(!state.request());
        assert!(state.take_due().is_none());
    }

    #[test]
    fn a_request_with_no_window_is_delivered_after_window_created() {
        let mut state = RedrawState::new();
        assert!(!state.resumed());
        assert!(!state.request());
        assert!(state.window_created());
        assert!(state.vsync(1_000));
        assert_eq!(state.take_due().map(|v| v.frame_time_nanos), Some(1_000));
    }

    #[test]
    fn a_vsync_is_used_once() {
        let mut state = live();
        assert!(state.request());
        assert!(state.vsync(1_000));
        assert!(state.take_due().is_some());
        // A request inside redraw_requested posts again and waits for the
        // following vsync.
        assert!(state.request());
        assert!(state.take_due().is_none());
        assert!(state.vsync(2_000));
        assert_eq!(state.take_due().map(|v| v.frame_time_nanos), Some(2_000));
    }

    #[test]
    fn a_stray_vsync_is_ignored() {
        let mut state = live();
        assert!(!state.vsync(1_000));
        assert!(state.take_due().is_none());
        // And a request after it still posts.
        assert!(state.request());
    }

    #[test]
    fn window_destroyed_keeps_a_pending_request() {
        let mut state = live();
        assert!(state.request());
        assert!(state.vsync(1_000));
        state.window_destroyed();
        assert!(state.take_due().is_none());
        assert!(state.window_created());
        assert!(state.vsync(2_000));
        assert_eq!(state.take_due().map(|v| v.frame_time_nanos), Some(2_000));
    }

    #[test]
    fn a_new_window_posts_again_and_the_old_callback_is_harmless() {
        let mut state = live();
        assert!(state.request());
        state.window_destroyed();
        // The callback posted for the old window may never fire: post again.
        assert!(state.window_created());
        assert!(state.vsync(1_000));
        assert!(state.take_due().is_some());
        // The second callback, for the same frame, finds nothing pending.
        assert!(!state.vsync(1_000));
        assert!(state.take_due().is_none());
    }

    #[test]
    fn redraws_stop_at_pause_and_a_request_waits_for_resume() {
        let mut state = live();
        state.paused();
        assert!(!state.request());
        assert!(state.take_due().is_none());
        assert!(state.resumed());
        assert!(state.vsync(1_000));
        assert!(state.take_due().is_some());
    }

    #[test]
    fn pause_drops_an_unused_vsync() {
        let mut state = live();
        assert!(state.request());
        assert!(state.vsync(1_000));
        state.paused();
        assert!(!state.has_due());
        assert!(state.resumed());
        assert!(state.vsync(2_000));
        assert_eq!(state.take_due().map(|v| v.frame_time_nanos), Some(2_000));
    }

    #[test]
    fn reset_keeps_or_drops_the_request() {
        let mut state = live();
        assert!(state.request());
        state.reset(false);
        assert!(!state.has_due());
        assert!(!state.window_created());
        assert!(state.resumed());
        state.reset(true);
        assert!(!state.window_created());
        assert!(!state.resumed());
        assert!(!state.vsync(2_000));
    }

    /// Callbacks at `period`, each delivered, starting at `start`.
    fn frames(state: &mut RedrawState, start: i64, period: i64, n: usize) -> Vsync {
        let mut last = None;
        for i in 0..n {
            state.request();
            assert!(state.vsync(start + period * i as i64));
            last = state.take_due();
        }
        last.unwrap()
    }

    #[test]
    fn the_period_is_60_hz_before_any_is_known() {
        let mut state = live();
        let vsync = frames(&mut state, 0, 8_333_333, 8);
        // 7 intervals so far: not yet measured.
        assert_eq!(vsync.period_nanos, DEFAULT_PERIOD_NANOS);
    }

    #[test]
    fn the_display_period_is_used_until_8_intervals() {
        let mut state = live();
        state.display_period(8_333_333);
        assert_eq!(state.period_nanos(), 8_333_333);
        let vsync = frames(&mut state, 0, 8_300_000, 8);
        assert_eq!(vsync.period_nanos, 8_333_333);
        let vsync = frames(&mut state, 8 * 8_300_000, 8_300_000, 1);
        assert_eq!(vsync.period_nanos, 8_300_000);
    }

    #[test]
    fn the_period_is_the_median_of_the_last_8_intervals() {
        let mut state = live();
        // 9 callbacks, 8 intervals: six at 8.3 ms, one skipped frame at
        // 16.6 ms and one early at 8.0 ms. The median ignores both.
        let times = [
            0, 8_300_000, 16_600_000, 33_200_000, 41_500_000, 49_500_000, 57_800_000, 66_100_000,
            74_400_000,
        ];
        let mut last = None;
        for t in times {
            state.request();
            assert!(state.vsync(t));
            last = state.take_due();
        }
        assert_eq!(last.unwrap().period_nanos, 8_300_000);
    }

    #[test]
    fn the_median_of_an_even_count_is_the_mean_of_the_middle_two() {
        let mut state = live();
        let mut t = 0;
        state.request();
        state.vsync(t);
        for interval in [10, 10, 10, 10, 20, 20, 20, 20] {
            t += interval;
            state.request();
            state.vsync(t);
        }
        assert_eq!(state.period_nanos(), 15);
    }

    #[test]
    fn an_idle_gap_is_not_an_interval() {
        let mut state = live();
        frames(&mut state, 0, 16_666_667, 9);
        assert_eq!(state.period_nanos(), 16_666_667);
        // Three seconds idle, then the next callback.
        state.request();
        assert!(state.vsync(8 * 16_666_667 + 3_000_000_000));
        assert_eq!(state.period_nanos(), 16_666_667);
    }

    #[test]
    fn the_last_8_intervals_replace_older_ones() {
        let mut state = live();
        let end = frames(&mut state, 0, 16_666_667, 9);
        assert_eq!(end.period_nanos, 16_666_667);
        // The display moves to 120 Hz: after 8 more intervals only the new
        // period counts.
        let start = 8 * 16_666_667 + 8_333_333;
        let vsync = frames(&mut state, start, 8_333_333, 8);
        assert_eq!(vsync.period_nanos, 8_333_333);
    }
}
