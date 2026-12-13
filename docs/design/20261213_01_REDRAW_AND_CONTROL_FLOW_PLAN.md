---
title: Redraws on request, paced by vsync, and winit's control flow for the main loop
date: 2026-12-13
status: In implementation
covers:
  - "`android::request_redraw()`: ask for one redraw, from any thread, as winit's `Window::request_redraw`"
  - "`MobileApp::redraw_requested(app, vsync)`: the redraw callback, as winit's `WindowEvent::RedrawRequested`, called at most once per vsync and only while a redraw is pending and a window exists"
  - "`ControlFlow { Poll, Wait, WaitUntil(Instant) }` and `MobileApp::control_flow()`, as winit's, in place of `poll_timeout` (kept, deprecated, as the default)"
  - "Vsync pacing from AChoreographer frame callbacks on a small thread of libmobile's own, posted only while a redraw is pending"
  - "Every Kotlin bridge's mailbox, the camera's and `Workers::spawn` waking the main loop, so `Wait` never leaves a report undelivered"
  - "The `wgpu` example drawing only on request, and libmobile 0.5.13"
sources:
  - "The owner, 2026-12-13 (in Felt's session): draw only when a frame is needed, scheduled the way winit does it - the app asks for a redraw when something changes, the loop waits (`Wait`, or `WaitUntil(time)` for timers), and a redraw event comes; only then is a surface image acquired, drawn and presented; every acquired image is presented"
  - "The owner, 2026-12-13: libmobile was meant as a winit-style replacement for android-activity, so its Android API should match winit's redraw and control-flow API (a request-redraw call, a redraw-requested event or callback, Wait / WaitUntil / Poll); redraws are paced by Android's vsync (AChoreographer frame callbacks), requested only while a redraw is pending, so an idle app sleeps until input, a lifecycle event or a timer"
  - "libmobile 0.5.12, src/android/mod.rs: `run` polls `AndroidApp::poll_events(handler.poll_timeout(), ..)`, then delivers deferred lifecycle events, `pump_bridges`, `pump_input` and `MobileApp::tick`; `DEFAULT_POLL_TIMEOUT` is 100 ms; `poll_timeout` documents `Some(Duration::ZERO)` as continuous rendering"
  - "libmobile 0.5.12, src/mailbox.rs: `Mailbox::push` and `Latest::set` only store; the bridges are drained once per tick. Only the camera worker (src/android/camera/worker.rs, `WAKER` and `wake()`) wakes the loop with `AndroidApp::create_waker()`"
  - "android-activity 0.6.1, src/native_activity/mod.rs, `poll_events`: `ALooper_pollOnce` returning `ALOOPER_POLL_CALLBACK` is logged at `error!` as \"Spurious ALOOPER_POLL_CALLBACK\"; `ALOOPER_POLL_WAKE` is passed on as `PollEvent::Wake`"
  - "ndk-sys 0.6.0: `AChoreographer_getInstance`, `AChoreographer_postFrameCallback64` (API 29), `AChoreographer_postVsyncCallback` (API 33), `AChoreographer_registerRefreshRateCallback` (API 30); libmobile's generated project has `min_sdk` 29 (src/codegen.rs)"
  - "winit 0.30.13: `Window::request_redraw`, `WindowEvent::RedrawRequested`, `ActiveEventLoop::set_control_flow(ControlFlow::{Poll, Wait, WaitUntil(Instant)})`; on Android winit requests a redraw itself on `InitWindow`, `WindowResized` and `RedrawNeeded`"
related:
  - "libmorph docs/design/20261213_01_FRAMES_ON_REQUEST_PLAN.md (depends on this plan: `MorphContext::request_frame` and `request_frame_at` over it on Android)"
  - "libmorph-build (re-exports `libmobile::gradle`; unaffected, nothing in `gradle` changes)"
depends_on: []
living_sections: []
---

# Redraws on request, paced by vsync, and winit's control flow

## 1. What it is

libmobile's main loop today runs as fast as the app's `poll_timeout`
lets it. An app that draws (libmorph, the `wgpu` example) returns
`Some(Duration::ZERO)` while it has a window, so `tick` runs and draws
every iteration and `Fifo` presentation is the only thing that stops the
loop spinning. A still screen costs as much as an animated one.

winit solves this with three pieces, and libmobile, which was meant as a
winit-style replacement for android-activity, takes the same three:

1. **`request_redraw()`**: the app asks for a redraw when something it
   shows has changed.
2. **A redraw-requested callback**: the loop calls it when a redraw is
   due. Only there does the app acquire a surface image, draw and present.
3. **Control flow**: after each iteration the app says how the loop
   waits: `Poll` (do not wait), `Wait` (until something happens) or
   `WaitUntil(t)` (until something happens or `t`).

On Android "when a redraw is due" means the next vsync. libmobile asks
the system's `AChoreographer` for one frame callback each time a redraw
becomes pending, and for none otherwise, so an idle app sleeps in
`ALooper_pollOnce` until input, a lifecycle event, a bridge report or a
timer it asked for.

## 2. Decisions

1. **The API matches winit's** in names and meaning, adapted only where
   libmobile has no window object. `request_redraw` is a free function in
   `libmobile::android` (Android has one window per activity), the
   callback is a `MobileApp` method, and the control flow is the return
   value of a `MobileApp` method, as `poll_timeout` is today, rather than
   a setter on an event-loop object.
2. **Redraws are paced by vsync.** A pending redraw is delivered at the
   first iteration after the next AChoreographer frame callback, never
   sooner. Several `request_redraw` calls before that vsync are one
   redraw. A request made inside `redraw_requested` is delivered at the
   following vsync, which is how an animating app keeps drawing.
3. **A frame callback is posted only while a redraw is pending and a
   window exists.** No pending redraw: no callbacks, no wakes. A request
   made with no window stays pending and is delivered after the next
   `WindowCreated`.
4. **libmobile requests a redraw itself** when Android says the window
   needs one, as winit does on Android: on `WindowCreated`,
   `WindowResized`, `RedrawNeeded` and `Resume`. Anything else that
   changes what the app shows is the app's to request (libmorph adds its
   own list; see its plan).
5. **The choreographer runs on a thread of libmobile's own**, named
   `libmobile-vsync`, with its own `ALooper`. Posting frame callbacks on
   the `android_main` thread would make `ALooper_pollOnce` there return
   `ALOOPER_POLL_CALLBACK` after each one, which android-activity 0.6.1
   logs at `error!` on every frame. The thread posts
   `AChoreographer_postFrameCallback64` (API 29, libmobile's minimum) and,
   from the callback, wakes the main looper with an `AndroidAppWaker`,
   which `poll_events` reports as `PollEvent::Wake`.
6. **`Wait` must never strand a report.** Today a report pushed by a
   Kotlin bridge is seen at the next tick, which `DEFAULT_POLL_TIMEOUT`
   bounds at 100 ms. Under `Wait` there is no such bound, so every
   `Mailbox::push` and `Latest::set` wakes the main loop, and so does a
   `Workers::spawn` task finishing.
7. **`poll_timeout` stays, deprecated, as the default.** The default
   `control_flow()` is derived from it, so an app that implements only
   `poll_timeout` behaves as it does in 0.5.12. Nothing is removed, so the
   release is a patch (section 5).
8. **libmobile acquires and presents nothing.** "Every acquired image is
   presented" is the app's rule; the `wgpu` example follows it, and
   libmorph's plan makes it libmorph's.

## 3. Interfaces

### 3.1 Platform-free (`src/control_flow.rs`, built and tested on any host)

```rust
/// How the main loop waits after an iteration, as winit's `ControlFlow`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ControlFlow {
    /// Do not wait: poll for events and run the next iteration at once.
    Poll,
    /// Wait until an event, a bridge report, a wake or a due redraw.
    #[default]
    Wait,
    /// As `Wait`, but no later than this instant.
    WaitUntil(std::time::Instant),
}

impl ControlFlow {
    /// The `ALooper_pollOnce` timeout for this flow at `now`: `Some(ZERO)`
    /// for `Poll`, `None` (infinite) for `Wait`, and for `WaitUntil(t)`
    /// the time to `t` rounded *up* to whole milliseconds (a deadline
    /// 0.4 ms away waits 1 ms rather than spinning at 0), or `Some(ZERO)`
    /// if `t` has passed.
    pub fn poll_timeout(self, now: std::time::Instant) -> Option<std::time::Duration>;

    /// The flow that waits as `timeout` did in 0.5.12, for the default
    /// `control_flow`: `Some(ZERO)` is `Poll`, `None` is `Wait`, and
    /// `Some(d)` is `WaitUntil(now + d)`.
    pub fn from_poll_timeout(timeout: Option<std::time::Duration>, now: std::time::Instant) -> Self;
}

/// One vsync, as AChoreographer reported it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Vsync {
    /// The frame's time from the choreographer, in nanoseconds of
    /// `CLOCK_MONOTONIC` (the clock `std::time::Instant` reads on Android).
    pub frame_time_nanos: i64,
}
```

Both are re-exported from the crate root (`libmobile::ControlFlow`,
`libmobile::Vsync`) and from `libmobile::android`.

The redraw state machine is platform-free too, so its rules are host
tests (`src/redraw.rs`, `pub(crate)`):

```rust
pub(crate) struct RedrawState {
    pending: bool,  // request_redraw since the last delivery
    posted: bool,   // a frame callback is outstanding
    vsync: Option<Vsync>, // a callback has fired and not yet been used
    window: bool,   // between WindowCreated and WindowDestroyed
}

impl RedrawState {
    /// A request: `true` when a frame callback must now be posted
    /// (pending, a window, and none outstanding).
    pub fn request(&mut self) -> bool;
    /// The callback fired.
    pub fn vsync(&mut self, vsync: Vsync);
    pub fn window_created(&mut self) -> bool; // as `request`
    pub fn window_destroyed(&mut self);       // drops `vsync`; keeps `pending`
    /// At the end of an iteration: `Some(vsync)` when the app's
    /// `redraw_requested` must be called now (pending, a window, a vsync
    /// seen). Clears `pending` and `vsync`.
    pub fn take_due(&mut self) -> Option<Vsync>;
}
```

### 3.2 Android (`libmobile::android`)

```rust
/// Ask for one call of `MobileApp::redraw_requested` at the next vsync,
/// as winit's `Window::request_redraw`. Callable from any thread; several
/// calls before that vsync are one redraw. With no window the request
/// waits for the next one.
pub fn request_redraw();

pub trait MobileApp {
    fn event(&mut self, app: &AndroidApp, event: MobileEvent);
    fn input(&mut self, app: &AndroidApp, event: &InputEvent<'_>) -> InputStatus { /* as 0.5.12 */ }
    /// Once per loop iteration, after events and input: drain workers,
    /// advance state. No longer the place to draw: an app that draws
    /// here draws whether or not anything changed.
    fn tick(&mut self, app: &AndroidApp) { /* as 0.5.12 */ }

    /// A redraw is due: acquire the surface image, draw, present. Called
    /// after `tick`, at most once per vsync, only while a window exists
    /// and only after `request_redraw` (by the app, or by libmobile on
    /// `WindowCreated`, `WindowResized`, `RedrawNeeded` and `Resume`).
    /// Call `request_redraw` from here to draw the next frame too.
    fn redraw_requested(&mut self, app: &AndroidApp, vsync: Vsync) {
        let _ = (app, vsync);
    }

    /// How the loop waits after this iteration, read after
    /// `redraw_requested`. A pending redraw wakes the loop at the next
    /// vsync whatever this returns. The default is
    /// `ControlFlow::from_poll_timeout(self.poll_timeout(), now)`, so an
    /// app written for 0.5.12 waits as it did.
    fn control_flow(&self) -> ControlFlow { /* the default above */ }

    #[deprecated(since = "0.5.13", note = "implement `control_flow`; draw in `redraw_requested`")]
    fn poll_timeout(&self) -> Option<Duration> { Some(DEFAULT_POLL_TIMEOUT) }
}
```

`DEFAULT_POLL_TIMEOUT` stays, with its value, for the deprecated default.
`MobileEvent::RedrawNeeded` is still delivered to `event`; libmobile has
already requested the redraw when it is.

### 3.3 The loop

`run` becomes, per iteration (new parts in **bold**):

1. `poll_events(timeout)`, with **`timeout = handler.control_flow()
   .poll_timeout(now)`** from the previous iteration, **shortened to
   `Some(ZERO)` when `RedrawState` already holds a due vsync**.
   `TerminateWindow` is delivered synchronously as today, **and calls
   `window_destroyed`**.
2. Deferred lifecycle events, **with `request()` on `WindowCreated`
   (after `window_created()`), `WindowResized`, `RedrawNeeded` and
   `Resume`**.
3. `pump_bridges`, `pump_input`, `tick` as today.
4. **`if let Some(vsync) = redraw.take_due() { handler.redraw_requested(&app, vsync) }`**.
5. **Read `handler.control_flow()` for the next poll.**
6. `Destroy` ends the loop as today, **and stops the vsync thread's
   requests** (the thread itself lives for the process, idle).

`request_redraw` and the choreographer callback reach `RedrawState`
through a process-wide `Mutex`, as the mailboxes do.

### 3.4 The vsync thread (`src/android/vsync.rs`, private)

- Started on first use by `run` (once per process; `android_main` can run
  more than once): `std::thread::Builder::new().name("libmobile-vsync")`,
  which calls `ALooper_prepare(0)`, keeps its `ALooper*` (acquired) in a
  static, takes `AChoreographer_getInstance()`, and loops on
  `ALooper_pollOnce(-1, ..)`.
- **Posting.** `request_redraw` (any thread) updates `RedrawState`; when
  `request()` returns `true` it sets an atomic `POST` flag and calls
  `ALooper_wake` on the vsync looper. Each time the vsync thread's
  `pollOnce` returns, it swaps `POST` to `false` and, if it was `true`,
  calls `AChoreographer_postFrameCallback64(choreographer, on_frame, null)`.
- **The callback** `on_frame(frame_time_nanos, _)` runs on the vsync
  thread inside `pollOnce`. It calls `RedrawState::vsync`, then wakes the
  main loop through the run's `AndroidAppWaker` (kept in a static,
  replaced at each `run`, as the camera's `WAKER` is today).
- A callback that fires after the window went, or after a `Destroy`,
  finds nothing pending or no window and is ignored. No callback is
  cancelled: AChoreographer has no cancel, and one stray wake is harmless.

### 3.5 Waking the loop for reports (`src/wake.rs`)

```rust
/// Wake the main loop if it is waiting. A no-op off Android and before
/// `run` starts. Callable from any thread.
pub(crate) fn wake();
/// Set by `run` at its start, cleared at its end.
pub(crate) fn set_waker(waker: Option<Box<dyn Fn() + Send + Sync>>);
```

`Mailbox::push` and `Latest::set` call `wake()` after storing. The
camera worker's own `WAKER` is replaced by it. `Workers::spawn` calls it
after sending its result; `Workers::sender()` is documented as needing
the sender's task to wake the loop itself (with `AndroidApp::create_waker`)
under `ControlFlow::Wait`.

## 4. Steps

1. **The platform-free types.** Add `src/control_flow.rs` (`ControlFlow`,
   `Vsync`, their two functions), `src/redraw.rs` (`RedrawState`) and
   `src/wake.rs`; `Mailbox::push`, `Latest::set` and `Workers::spawn` call
   `wake()`. Host tests: `poll_timeout` for each variant, the round up
   (0.4 ms gives 1 ms, a past deadline gives 0), `from_poll_timeout` for
   `Some(ZERO)`, `None` and 100 ms; `RedrawState` for coalescing (three
   requests, one post), no post without a window, a request with no
   window delivered after `window_created`, a vsync used once, and
   `window_destroyed` keeping a pending request.
   **Done when:** `cargo test -p libmobile --all-features` passes with
   those tests, and `cargo clippy -p libmobile --all-targets
   --all-features` adds no warning.

2. **The Android loop and the vsync thread.** Add `src/android/vsync.rs`
   and `request_redraw`; add `redraw_requested` and `control_flow` to
   `MobileApp` and deprecate `poll_timeout`; change `run` as in section
   3.3; move the camera worker to `wake()`. A `debug!` log line counts
   redraws and wakes each 5 s while any happened (`libmobile: 5 s: <n>
   redraws, <m> wakes`), and nothing while idle.
   **Done when:** `cargo build -p libmobile --all-features --target
   aarch64-linux-android` and `cargo clippy` for that target pass with no
   new warning, and an app implementing only 0.5.12's methods compiles
   unchanged (the `bitmap`, `background`, `securestore` and
   `audiocapture` examples build without edits; only the deprecation
   warning is new, allowed in each with `#[allow(deprecated)]` and a
   comment pointing here).

3. **The `wgpu` example draws on request.** `examples/wgpu` moves its
   acquire, draw and present from `tick` into `redraw_requested`,
   presents every image it acquires, returns `ControlFlow::Wait` from
   `control_flow`, and keeps its animation by calling `request_redraw`
   from `redraw_requested` while a tap-toggled `animating` flag is set
   (starting off), so one build shows both an idle and an animating
   loop.
   **Done when:** the example builds for `aarch64-linux-android`, and on
   a phone (owner's choice of device, `examples/build.sh wgpu`): (a) with
   the animation off, the 5 s log line is absent for 60 s on a still
   screen; (b) a tap toggling it on gives a log line of about one redraw
   per vsync (300 per 5 s at 60 Hz, 600 at 120 Hz, within 5%); (c)
   rotating, backgrounding and resuming, and pulling down the
   notification shade each leave the screen correct with the animation
   off. Logged in `out/redraw/LOG.md` under a dated heading, with the
   logcat excerpts in a run directory such as
   `out/redraw/YYYYMMDD_NN_wgpu_on_request/`.

4. **Release 0.5.13.** `version = "0.5.13"` in `Cargo.toml`, tagged
   `v0.5.13`, with its `VERSIONS.md` entry in the same commit: Added
   `android::request_redraw`, `MobileApp::redraw_requested`,
   `MobileApp::control_flow`, `ControlFlow`, `Vsync`; Changed (not
   breaking) `MobileApp::poll_timeout` deprecated; Changed: Kotlin bridge
   reports and `Workers::spawn` results wake a waiting loop. The README
   gains a "Drawing on request" section, and the README row for this plan
   is updated with the plan's status as its amendments set it.
   **Done when:** the tag exists on the version commit and libmorph can
   take the release by rev (libmorph's plan, step 1).

## 5. Version

libmobile is at **0.5.12**. Everything here is added: a function, two
trait methods with defaults, a new enum and a new `#[non_exhaustive]`
struct. The deprecation removes nothing. Under Rule 5.4 that is a patch,
**0.5.13**.

One change is arguable: bridge reports and finished `Workers::spawn`
tasks now wake a waiting loop, so `tick` may run sooner and more often
than the 100 ms poll let it. The order and content of what an app is
given do not change, only how soon; libmobile has never promised a tick
rate. It is counted here as not breaking; see question 1.

## 6. Open questions

1. **Is waking on reports observable enough to be breaking?** If the
   owner counts "`tick` runs sooner after a bridge report" as behaviour a
   caller can observe changing, the release is 0.6.0, not 0.5.13.
   libmorph's own bump is minor either way, but a 0.6 dependency would
   make libmorph-build's next release, when it takes it, minor too
   (Rule 5.5).
2. **`postVsyncCallback` and the refresh rate.** API 33's
   `AChoreographer_postVsyncCallback` gives frame timelines (the expected
   present time and deadline), and API 30's refresh-rate callback gives
   the vsync period. Neither is needed to pace redraws. Should `Vsync`
   gain them later, behind a runtime API-level check, for apps that want
   to time animations to the present?
3. **A vsync thread or the main looper.** Section 2.5 puts the
   choreographer on its own thread only to avoid android-activity's
   per-frame `error!` line. If android-activity changes that line to
   `trace!` upstream, the callbacks could be posted from `android_main`
   and the thread dropped. Worth proposing upstream?
4. **Redraws while paused but visible.** In split screen or a pop-up
   window an activity can be paused with its window still shown.
   libmobile delivers redraws whenever a window exists, as winit does;
   Android may slow or stop vsync for an app it considers hidden. Is that
   the wanted rule, or should redraws stop at `Pause`?

## Amendment — 2026-12-13 01:16 EST: the owner's answers; Vsync gives the period

The owner answered section 6. This replaces open questions 1, 3 and 4 and
adds to section 3's `Vsync`.

1. **0.5.13** (question 1): waking the loop on a bridge report fixes a
   delay; it is not counted as breaking.
2. **Redraws stop at `Pause`** (question 4) and resume at `Resume`,
   which requests one redraw. A request made while paused is kept and
   delivered at `Resume`.
3. **The vsync thread stays** (question 3); asking android-activity
   upstream is not part of this plan.
4. **`Vsync` gives the refresh period,** for libmorph's deadlines (its
   plan's amendment of this time): `Vsync { frame_time_nanos,
   period_nanos }`. `period_nanos` is the median of the last 8 intervals
   between frame callbacks, or, before 8 have come, the display's refresh
   rate from `ANativeWindow`/`AChoreographer` where available (API 30's
   refresh-rate callback), else 16,666,667. `Vsync` is already
   `#[non_exhaustive]`, so this is additive. The app may also read the
   last known period with `android::vsync_period()` between frames, to
   schedule a wake one period early.
5. Question 2 (frame timelines) stays open for later.

Step 1's host tests add the median of intervals; step 2's Done when adds:
`period_nanos` on the S23 matches its refresh rate (8.3 ms at 120 Hz,
16.7 ms at 60 Hz) within 0.5 ms.

## Amendment — 2026-12-13 01:22 EST: implementation started; the document is now immutable

The owner approved the plan with its amendment of 01:16 EST ("build
libmobile"). Implementation starts with this commit, step 1: the
platform-free `ControlFlow`, `Vsync` (with `period_nanos`), the redraw
state machine with the refresh period's median, and the main loop's waker,
which every mailbox push, `Latest::set` and finished `Workers::spawn` task
now calls. The document is now immutable: it changes only on the owner's
explicit instruction, and departures are recorded in CHANGES.md.
