//! **Redraws paced by vsync**: the `libmobile-vsync` thread and its
//! AChoreographer.
//!
//! [`request_redraw`] marks a redraw pending in the process-wide
//! [`RedrawState`]; when that state says a frame callback is wanted, the
//! vsync thread posts one with `AChoreographer_postFrameCallback64`. The
//! callback, at the next vsync, records it and wakes the main loop, which
//! then calls `MobileApp::redraw_requested`. Nothing is posted while no
//! redraw is pending, so an idle app gets no callbacks and no wakes.
//!
//! The choreographer lives on a thread of its own, with its own `ALooper`:
//! frame callbacks posted on the `android_main` thread would make
//! android-activity's `ALooper_pollOnce` return `ALOOPER_POLL_CALLBACK`,
//! which it logs at `error!`, on every frame. The thread is started on the
//! first `run` and lives, idle, for the process.
//!
//! See docs/design/20261213_01_REDRAW_AND_CONTROL_FLOW_PLAN.md, section 3.4.

// FFI: each `unsafe` block is one AChoreographer call on the instance this
// thread took (never null once checked), made on that thread, or a `dlsym`
// lookup of a function of the documented type.
#![allow(unsafe_code)]

use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, Once, OnceLock};
use std::time::{Duration, Instant};

use ndk::looper::{ForeignLooper, ThreadLooper};

use crate::redraw::RedrawState;

/// `AChoreographer`, opaque.
#[repr(C)]
struct AChoreographer {
    _private: [u8; 0],
}

type FrameCallback64 = unsafe extern "C" fn(frame_time_nanos: i64, data: *mut c_void);
type RefreshRateCallback = unsafe extern "C" fn(vsync_period_nanos: i64, data: *mut c_void);
type RegisterRefreshRate =
    unsafe extern "C" fn(*mut AChoreographer, Option<RefreshRateCallback>, *mut c_void);

#[link(name = "android")]
unsafe extern "C" {
    fn AChoreographer_getInstance() -> *mut AChoreographer;
    /// API 29, libmobile's minimum.
    fn AChoreographer_postFrameCallback64(
        choreographer: *mut AChoreographer,
        callback: Option<FrameCallback64>,
        data: *mut c_void,
    );
}

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// The redraw state; see [`RedrawState`].
static STATE: Mutex<RedrawState> = Mutex::new(RedrawState::new());
/// A frame callback must be posted at the vsync thread's next turn.
static POST: AtomicBool = AtomicBool::new(false);
/// The vsync thread's looper, to wake it when `POST` is set.
static LOOPER: OnceLock<ForeignLooper> = OnceLock::new();
static START: Once = Once::new();

pub(super) fn state() -> MutexGuard<'static, RedrawState> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Change the redraw state; `f` returns `true` when a frame callback must
/// now be posted, and the vsync thread is told to.
pub(super) fn update(f: impl FnOnce(&mut RedrawState) -> bool) {
    let post = f(&mut state());
    if post {
        POST.store(true, Ordering::SeqCst);
        if let Some(looper) = LOOPER.get() {
            looper.wake();
        }
    }
}

/// Ask for one call of `MobileApp::redraw_requested` at the next vsync, as
/// winit's `Window::request_redraw`. Callable from any thread; several
/// calls before that vsync are one redraw. With no window, or while the
/// activity is paused, the request waits for the next window or `Resume`.
pub fn request_redraw() {
    update(RedrawState::request);
}

/// The last known refresh period of the display: the median of the last 8
/// intervals between frame callbacks, or, before 8 have come, the period
/// the display reported (API 30 and later), else 60 Hz. For an app that
/// schedules a wake one period ahead of a deadline between frames.
pub fn vsync_period() -> Duration {
    Duration::from_nanos(u64::try_from(state().period_nanos()).unwrap_or(0))
}

/// Start the vsync thread, once per process.
pub(super) fn start() {
    START.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("libmobile-vsync".into())
            .spawn(thread_main);
        if let Err(err) = spawned {
            log::error!("libmobile: vsync thread did not start: {err}");
        }
    });
}

fn thread_main() {
    let looper = ThreadLooper::prepare();
    let _ = LOOPER.set(looper.as_foreign().clone());
    // SAFETY: called on this thread, which now has a looper.
    let choreographer = unsafe { AChoreographer_getInstance() };
    if choreographer.is_null() {
        log::error!("libmobile: no AChoreographer; redraws will not be delivered");
        return;
    }
    register_refresh_rate(choreographer);
    loop {
        if POST.swap(false, Ordering::SeqCst) {
            // SAFETY: `choreographer` is this thread's instance, non-null;
            // the callback takes no data.
            unsafe {
                AChoreographer_postFrameCallback64(
                    choreographer,
                    Some(on_frame),
                    std::ptr::null_mut(),
                )
            };
        }
        if looper.poll_once().is_err() {
            log::error!("libmobile: vsync looper failed; redraws stop");
            return;
        }
    }
}

/// The display's refresh period from API 30's refresh-rate callback, looked
/// up at run time since libmobile's minimum is API 29.
fn register_refresh_rate(choreographer: *mut AChoreographer) {
    // SAFETY: a NUL-terminated name; `RTLD_DEFAULT` is null on Android.
    let symbol = unsafe {
        dlsym(
            std::ptr::null_mut(),
            c"AChoreographer_registerRefreshRateCallback".as_ptr(),
        )
    };
    if symbol.is_null() {
        log::debug!("libmobile: no refresh-rate callback (below API 30)");
        return;
    }
    // SAFETY: the NDK declares this function with exactly this type.
    let register: RegisterRefreshRate = unsafe { std::mem::transmute(symbol) };
    // SAFETY: this thread's instance; the callback takes no data and is
    // never unregistered.
    unsafe { register(choreographer, Some(on_refresh_rate), std::ptr::null_mut()) };
}

unsafe extern "C" fn on_frame(frame_time_nanos: i64, _data: *mut c_void) {
    let due = state().vsync(frame_time_nanos);
    if due {
        crate::wake::wake();
    }
}

unsafe extern "C" fn on_refresh_rate(vsync_period_nanos: i64, _data: *mut c_void) {
    log::debug!("libmobile: display refresh period {vsync_period_nanos} ns");
    state().display_period(vsync_period_nanos);
}

/// The redraws and wakes counted over 5 s, logged at `debug!` as
/// `libmobile: 5 s: <n> redraws, <m> wakes` while any happen; nothing while
/// idle.
#[derive(Default)]
pub(super) struct Stats {
    since: Option<Instant>,
    redraws: u32,
    wakes: u32,
}

const STATS_PERIOD: Duration = Duration::from_secs(5);

impl Stats {
    fn start(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    pub(super) fn redraw(&mut self, now: Instant) {
        self.start(now);
        self.redraws += 1;
    }

    pub(super) fn wake(&mut self, now: Instant) {
        self.start(now);
        self.wakes += 1;
    }

    /// When the current count must be logged, so the loop does not sleep
    /// past it.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.since.map(|since| since + STATS_PERIOD)
    }

    /// Log and restart the count if 5 s have passed.
    pub(super) fn flush(&mut self, now: Instant) {
        if self.deadline().is_some_and(|deadline| now >= deadline) {
            log::debug!(
                "libmobile: 5 s: {} redraws, {} wakes",
                self.redraws,
                self.wakes
            );
            *self = Stats::default();
        }
    }
}
