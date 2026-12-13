//! The NativeActivity side (target_os = "android" only).
//!
//! [`run`] is the main loop: an android-activity poll on the `android_main`
//! thread that never blocks on anything but the poll itself. Each iteration it
//!
//! 1. polls lifecycle events, waiting as the app's [`MobileApp::control_flow`]
//!    says (delivering `WindowDestroyed` synchronously — see
//!    [`MobileEvent::WindowDestroyed`] — and everything else after the poll
//!    returns, because `AndroidApp::native_window()` takes the same internal
//!    lock the poll callback holds);
//! 2. drains the Kotlin bridges' mailboxes — insets, intents, IME text, and
//!    permission answers, memory-trim levels, service and alert events and the feature results (the camera's among them) — as [`MobileEvent`]s, *before* input, so a tap that
//!    lands in the same tick as a rotation is resolved against the new insets;
//! 3. pumps input events to [`MobileApp::input`];
//! 4. calls [`MobileApp::tick`], where the app drains its own
//!    [`Workers`](crate::worker::Workers) and advances its state;
//! 5. calls [`MobileApp::redraw_requested`] when a redraw is due: after
//!    [`request_redraw`], at the next vsync, as winit's `RedrawRequested`.
//!
//! An app that asks for redraws only when something changed and returns
//! [`ControlFlow::Wait`] sleeps until input, a lifecycle event, a bridge
//! report, a finished [`Workers::spawn`](crate::worker::Workers::spawn) task
//! or a redraw it asked for.
//!
//! The JNI bridges themselves live in the submodules; each JNI export is a
//! thin shim that converts arguments and pushes into a
//! [`Mailbox`](crate::mailbox::Mailbox), so no Java thread ever touches app
//! state.

#[cfg(feature = "all-files-access")]
pub mod all_files_access;
mod appearance;
#[cfg(feature = "cpal")]
pub mod audio_capture;
#[cfg(feature = "google-auth")]
pub mod auth;
#[cfg(feature = "battery")]
pub mod battery;
mod build_info;
#[cfg(feature = "camera")]
pub mod camera;
#[cfg(feature = "camera-intent")]
pub mod camera_intent;
#[cfg(feature = "clipboard")]
pub mod clipboard;
pub mod dirs;
#[cfg(feature = "disk-space")]
pub mod disk_space;
#[cfg(feature = "image-codec")]
pub mod image_codec;
mod insets;
mod intent;
mod jni_util;
pub mod link;
#[cfg(feature = "media-request")]
pub mod media;
#[cfg(feature = "media-scan")]
pub mod media_scan;
#[cfg(any(feature = "foreground-service", feature = "notifications"))]
mod notification;
#[cfg(feature = "notifications")]
pub mod notify;
mod permission;
mod permission_gate;
pub mod pointer;
pub mod secure_store;
#[cfg(feature = "foreground-service")]
pub mod service;
pub mod surface;
#[cfg(feature = "system-events")]
pub(crate) mod system_events;
pub mod text_input;
mod trim_memory;
mod vsync;

// Re-exported whole so an app reaches input types, `ndk::native_window`, etc.
// (and, under `cpal`, cpal's AAudio backend) through the exact versions
// libmobile links (one `JavaVM`, one `NativeWindow`).
pub use crate::control_flow::{ControlFlow, Vsync};
pub use android_activity;
pub use android_activity::input::InputEvent;
pub use android_activity::{AndroidApp, InputStatus};
pub use appearance::{night_mode, set_system_bar_icons};
#[cfg(feature = "cpal")]
pub use audio_capture::CaptureStream;
#[cfg(feature = "google-auth")]
pub use auth::start_google_login;
pub use build_info::{BuildInfo, build_info};
#[cfg(feature = "camera-intent")]
pub use camera_intent::capture_photo;
#[cfg(feature = "cpal")]
pub use cpal;
pub use link::open_app_settings;
pub use ndk;
pub use permission::{permission_granted, request_permissions, should_show_rationale};
pub use surface::SurfaceTarget;
pub use text_input::{set_text_input, set_text_input_with};
pub use vsync::{request_redraw, vsync_period};

use crate::MobileEvent;
use android_activity::{MainEvent, PollEvent};
use jni::{jni_sig, jni_str};
use std::time::{Duration, Instant};

/// Poll timeout when the app does not ask for another, for the deprecated
/// [`MobileApp::poll_timeout`].
pub const DEFAULT_POLL_TIMEOUT: Duration = Duration::from_millis(100);

/// The app side of [`run`].
pub trait MobileApp {
    /// A lifecycle change or a bridge report.
    fn event(&mut self, app: &AndroidApp, event: MobileEvent);

    /// A touch/key event. Return [`InputStatus::Handled`] to consume it.
    fn input(&mut self, app: &AndroidApp, event: &InputEvent<'_>) -> InputStatus {
        let _ = (app, event);
        InputStatus::Unhandled
    }

    /// Once per loop iteration, after events and input: drain workers,
    /// advance state. No longer the place to draw: an app that draws here
    /// draws whether or not anything changed. Draw in
    /// [`redraw_requested`](Self::redraw_requested).
    fn tick(&mut self, app: &AndroidApp) {
        let _ = app;
    }

    /// A redraw is due: acquire the surface image, draw, present. Called
    /// after `tick`, at most once per vsync, only while a window exists and
    /// the activity is resumed, and only after [`request_redraw`] (by the
    /// app, or by libmobile on `WindowCreated`, `WindowResized`,
    /// `RedrawNeeded` and `Resume`). Call [`request_redraw`] from here to
    /// draw the next frame too.
    fn redraw_requested(&mut self, app: &AndroidApp, vsync: Vsync) {
        let _ = (app, vsync);
    }

    /// How the loop waits after this iteration, read after
    /// `redraw_requested`. A pending redraw wakes the loop at the next vsync
    /// whatever this returns. The default is
    /// `ControlFlow::from_poll_timeout(self.poll_timeout(), now)`, so an app
    /// written for 0.5.12 waits as it did.
    fn control_flow(&self) -> ControlFlow {
        #[allow(deprecated)] // The default stands on the deprecated method.
        let timeout = self.poll_timeout();
        ControlFlow::from_poll_timeout(timeout, Instant::now())
    }

    /// How long the next poll may wait for an event. `Some(Duration::ZERO)`
    /// spins; `None` waits indefinitely. Read only by the default
    /// [`control_flow`](Self::control_flow).
    #[deprecated(
        since = "0.5.13",
        note = "implement `control_flow`; draw in `redraw_requested`"
    )]
    fn poll_timeout(&self) -> Option<Duration> {
        Some(DEFAULT_POLL_TIMEOUT)
    }
}

/// Ask the activity to finish (`Activity.finish()`), as the system Back
/// action would. The normal teardown follows through [`run`]: `Pause`,
/// `Stop`, `WindowDestroyed`, then `Destroy`, after which the loop returns.
/// Callable from the `android_main` thread; a failure is logged.
pub fn finish(app: &AndroidApp) {
    let result = jni_util::with_activity(app, |env, activity| {
        env.call_method(activity, jni_str!("finish"), jni_sig!("()V"), &[])?;
        Ok(())
    });
    if let Err(err) = result {
        log::error!("libmobile: finishing the activity failed: {err}");
    }
}

/// Run the main loop until the activity is destroyed. Call from the app's
/// `android_main`.
pub fn run<A: MobileApp>(app: AndroidApp, mut handler: A) {
    log::info!("libmobile: main loop start");
    #[cfg(feature = "media-request")]
    media::begin_run();
    let waker = app.create_waker();
    crate::wake::set_waker(Some(Box::new(move || waker.wake())));
    vsync::update(|redraw| {
        redraw.reset(false);
        false
    });
    vsync::start();
    let mut stats = vsync::Stats::default();
    let mut flow = handler.control_flow();
    loop {
        let mut deferred: Vec<MobileEvent> = Vec::new();
        let mut destroy = false;
        let mut woken = false;
        app.poll_events(poll_timeout(flow, &stats), |event| match event {
            PollEvent::Wake => woken = true,
            PollEvent::Main(MainEvent::TerminateWindow { .. }) => {
                vsync::state().window_destroyed();
                handler.event(&app, MobileEvent::WindowDestroyed)
            }
            PollEvent::Main(MainEvent::Destroy) => destroy = true,
            PollEvent::Main(other) => deferred.extend(map_main_event(&other)),
            _ => {}
        });
        if woken {
            stats.wake(Instant::now());
        }

        for event in deferred {
            redraw_lifecycle(&event);
            #[cfg(feature = "camera")]
            camera::lifecycle(&app, &event);
            handler.event(&app, event);
        }
        pump_bridges(&app, &mut handler);
        pump_input(&app, &mut handler);
        handler.tick(&app);

        let due = vsync::state().take_due();
        if let Some(vsync) = due {
            stats.redraw(Instant::now());
            handler.redraw_requested(&app, vsync);
        }
        flow = handler.control_flow();
        stats.flush(Instant::now());

        if destroy {
            #[cfg(feature = "camera")]
            camera::lifecycle(&app, &MobileEvent::Destroy);
            handler.event(&app, MobileEvent::Destroy);
            break;
        }
    }
    // The vsync thread stays, idle: with no window and nothing pending it
    // posts nothing.
    vsync::state().reset(true);
    crate::wake::set_waker(None);
    discard_stale_commands();
    log::info!("libmobile: main loop exit");
}

/// The next poll's timeout: the app's flow, no later than the end of the
/// redraw count's 5 s, and no wait at all when a redraw is already due.
fn poll_timeout(flow: ControlFlow, stats: &vsync::Stats) -> Option<Duration> {
    if vsync::state().has_due() {
        return Some(Duration::ZERO);
    }
    let now = Instant::now();
    let app = flow.poll_timeout(now);
    let stats = stats
        .deadline()
        .and_then(|deadline| ControlFlow::WaitUntil(deadline).poll_timeout(now));
    match (app, stats) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// The redraws libmobile requests itself, as winit does on Android, and the
/// window and pause state the redraw state keeps.
fn redraw_lifecycle(event: &MobileEvent) {
    match event {
        MobileEvent::WindowCreated => vsync::update(|redraw| {
            let posted = redraw.window_created();
            redraw.request() || posted
        }),
        MobileEvent::WindowResized | MobileEvent::RedrawNeeded => {
            vsync::update(|redraw| redraw.request())
        }
        MobileEvent::Resume => vsync::update(|redraw| {
            let posted = redraw.resumed();
            redraw.request() || posted
        }),
        MobileEvent::Pause => vsync::state().paused(),
        _ => {}
    }
}

/// The lifecycle events delivered after the poll returns.
fn map_main_event(event: &MainEvent<'_>) -> Option<MobileEvent> {
    Some(match event {
        MainEvent::Start => MobileEvent::Start,
        MainEvent::Resume { .. } => MobileEvent::Resume,
        MainEvent::Pause => MobileEvent::Pause,
        MainEvent::Stop => MobileEvent::Stop,
        MainEvent::InitWindow { .. } => MobileEvent::WindowCreated,
        MainEvent::WindowResized { .. } => MobileEvent::WindowResized,
        MainEvent::RedrawNeeded { .. } => MobileEvent::RedrawNeeded,
        MainEvent::GainedFocus => MobileEvent::FocusChanged(true),
        MainEvent::LostFocus => MobileEvent::FocusChanged(false),
        MainEvent::ConfigChanged { .. } => MobileEvent::ConfigChanged,
        MainEvent::LowMemory => MobileEvent::LowMemory,
        // InputAvailable: input is pumped every tick regardless.
        _ => return None,
    })
}

fn pump_bridges<A: MobileApp>(app: &AndroidApp, handler: &mut A) {
    if let Some(insets) = insets::take_pending() {
        let dismissed = text_input::ime_inset(insets.ime_bottom);
        handler.event(app, MobileEvent::Insets(insets));
        if dismissed {
            handler.event(app, MobileEvent::TextInputDismissed);
        }
    }
    for intent in intent::take_pending() {
        handler.event(app, MobileEvent::Intent(intent));
    }
    for update in text_input::take_pending() {
        let event = match update {
            text_input::Update::Changed(text) => MobileEvent::TextChanged(text),
            text_input::Update::Action(action) => MobileEvent::TextAction(action),
        };
        handler.event(app, event);
    }
    for level in trim_memory::take_pending() {
        handler.event(app, MobileEvent::TrimMemory(level));
    }
    #[cfg(feature = "google-auth")]
    for outcome in auth::take_results() {
        handler.event(app, MobileEvent::GoogleLogin(outcome));
    }
    #[cfg(feature = "camera-intent")]
    for outcome in camera_intent::take_results() {
        handler.event(app, MobileEvent::Capture(outcome));
    }
    for outcome in permission::take_results() {
        // A feature's own request (the camera's or a media request's CAMERA)
        // is answered to its waiter at the gate, not to the app.
        let Some(outcome) = permission_gate::offer(app, outcome) else {
            continue;
        };
        handler.event(app, MobileEvent::Permissions(outcome));
    }
    #[cfg(feature = "media-request")]
    for response in media::take_results() {
        handler.event(app, MobileEvent::Media(response));
    }
    #[cfg(feature = "camera")]
    for event in camera::take_events() {
        handler.event(app, MobileEvent::Camera(event));
    }
    #[cfg(feature = "foreground-service")]
    for event in service::take_events() {
        handler.event(app, MobileEvent::Service(event));
    }
    #[cfg(feature = "notifications")]
    for event in notify::take_events() {
        handler.event(app, MobileEvent::Notify(event));
    }
    #[cfg(feature = "disk-space")]
    if let Some(space) = disk_space::take_pending() {
        handler.event(app, MobileEvent::DiskSpace(space));
    }
}

/// Drain every pending input event. Called every iteration: android-activity
/// does not resend `InputAvailable` for events left in the queue.
fn pump_input<A: MobileApp>(app: &AndroidApp, handler: &mut A) {
    let mut iter = match app.input_events_iter() {
        Ok(iter) => iter,
        Err(err) => {
            log::error!("libmobile: no input iterator: {err:?}");
            return;
        }
    };
    while iter.next(|event| handler.input(app, event)) {}
}

/// `android_main` can run more than once per process (the activity is
/// destroyed and recreated). Queued *commands* from this run must not replay
/// into the next one, so they are dropped on the way out. The safe area is a
/// current value, not a command, and is kept (see `insets`).
fn discard_stale_commands() {
    let _ = intent::take_pending();
    let _ = text_input::take_pending();
    text_input::reset();
    let _ = trim_memory::take_pending();
    #[cfg(feature = "google-auth")]
    let _ = auth::take_results();
    #[cfg(feature = "camera-intent")]
    let _ = camera_intent::take_results();
    #[cfg(feature = "camera")]
    let _ = camera::take_events();
    let _ = permission::take_results();
    #[cfg(feature = "media-request")]
    {
        media::end_run();
        let _ = media::take_results();
    }
    permission_gate::clear();
    #[cfg(feature = "foreground-service")]
    let _ = service::take_events();
    #[cfg(feature = "notifications")]
    let _ = notify::take_events();
}
