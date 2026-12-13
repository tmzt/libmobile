# libmobile

An extended `NativeActivity` framework for Rust apps on Android.

Your app draws every pixel, in Rust, with whatever renderer you like. libmobile
handles the platform pieces `NativeActivity` leaves out: window insets, intents
delivered to a running instance, IME text, and optional system integrations
(Sign in with Google, camera capture). It feeds all of these into one
non-blocking main loop.

- **One crate.** The Rust core, the JNI bridges, and the Kotlin sources
  (`android/java/dev/highbay/libmobile/`) ship together. The Android package
  is `dev.highbay.libmobile`.
- **Plugins are chosen at compile time.** `build.rs` reads the active Cargo
  features and stages only the Kotlin those features need. It also writes
  `GeneratedPlugins.kt`, a static list of the active `MobileActivityPlugin`s,
  so nothing is discovered at runtime.
- **Gradle gets wired up for you.** The build script writes `libmobile.gradle`.
  It adds the staged sources to `android.sourceSets.main` and applies each
  plugin's contributions: AAR dependencies, permissions, and manifest elements.
  The app's own `build.rs` can also generate the entire Gradle project, so the
  app needs no Gradle files of its own.
- **The main loop never blocks, and sleeps when idle.** Lifecycle polling,
  bridge mailboxes, input, your `tick` and your `redraw_requested` all run
  on the main thread; redraws come on request, paced by vsync, as winit's. Background work runs on worker
  threads and sends results back over `mpsc` channels, which the loop drains
  with `try_recv`.

## Layout

```
android/java/dev/highbay/libmobile/
  MobileNativeActivity.kt   NativeActivity subclass; dispatches the lifecycle to plugins
  MobileActivityPlugin.kt   plugin interface (onCreate, onResume, onPause, onDestroy,
                            onNewIntent, onWindowAttached, onActivityResult)
  NativeLib.kt              loads the app's cdylib so JNI exports register
  bridge/                   core bridges: window insets, intents, text input
  auth/                     feature "google-auth": Credential Manager sign-in
  camera/                   feature "camera": capture through the system camera app
  service/                  feature "foreground-service": the foreground service and its notification
  battery/                  feature "battery": battery optimization and the battery settings pages
  events/                   feature "system-events": visibility, network and Doze callbacks
  image/                    feature "image-codec": ImageDecoder and Bitmap.compress
  media/                    feature "media-request": the system chooser or Photo Picker, and a provider for camera output
  all_files_access/         feature "all-files-access": All files access and its settings page
  media_scan/               feature "media-scan": MediaScannerConnection scans
  disk_space/               feature "disk-space": StorageManager's numbers and the reading timer
src/
  codegen.rs                plugin registry and rendering for GeneratedPlugins.kt and libmobile.gradle
  gradle.rs                 generates the Gradle project from the app's build.rs
  event.rs, insets.rs, intent.rs, worker.rs, mailbox.rs   platform-free, host-tested
  android/                  JNI bridges and the main loop (target_os = "android")
examples/
  bitmap/                   CPU rendering into the ANativeWindow buffer
  wgpu/                     a full-screen WGSL shader through wgpu
```

## Cargo features

| Feature       | Kotlin plugin              | Adds                                                        |
|---------------|----------------------------|-------------------------------------------------------------|
| _(always)_    | `bridge/*`                 | insets, intents, text input, opening links, and app directories |
| `google-auth` | `auth/GoogleAuthPlugin`    | `androidx.credentials` and `googleid` AARs; `MobileEvent::GoogleLogin` |
| `camera`      | `camera/CameraPlugin`      | an `IMAGE_CAPTURE` `<queries>` entry; `MobileEvent::Capture` |
| `cpal`        | none                       | cpal (AAudio), re-exported as `libmobile::android::cpal`    |
| `foreground-service` | `service/ForegroundServicePlugin` | `android::service`; `MobileEvent::Service` |
| `battery`     | `battery/BatteryPlugin`    | `android::battery`; a `<queries>` entry for Samsung's Device Care; with `system-events`, `SystemEvent::BatteryExemption` |
| `system-events` | `events/SystemEventsPlugin` | `system_events::subscribe` and `current`; `ACCESS_NETWORK_STATE` |
| `notifications` | `notify/NotifyPlugin`    | `android::notify` (alerts on the app's own channels); `MobileEvent::Notify`; `POST_NOTIFICATIONS`; with `system-events`, `SystemEvent::Notify` |
| `clipboard`   | `clipboard/ClipboardPlugin` | `android::clipboard::read_text`, `has_text` and `write_text`; no permission |
| `image-codec` | `image/ImageCodecPlugin`   | `android::image_codec::probe_image`, `decode_image` and `encode_image` through Android's own codecs; no permission or manifest entry |
| `media-request` | `media/MediaRequestPlugin` | `android::media::request_media` (the system chooser with optional camera entries, or the Photo Picker); `MobileEvent::Media`; `<queries>` for `IMAGE_CAPTURE` and `VIDEO_CAPTURE` and a private `<provider>` (`MediaFileProvider`, authority `<applicationId>.libmobile.media`); no permission of its own |
| `all-files-access` | `all_files_access/AllFilesAccessPlugin` | `android::all_files_access::state`, `open_settings` and `external_storage_dir`; the permission only with `Project::all_files_access` |
| `media-scan`  | `media_scan/MediaScanPlugin` | `android::media_scan::scan_paths` through `MediaScannerConnection`; no permission |
| `disk-space`  | `disk_space/DiskSpacePlugin` | `disk_space::statvfs_space` (any Unix host), `android::disk_space::space`, `watch` and `unwatch`; `MobileEvent::DiskSpace`; adds `libc`; no permission |
| `tokio`       | none                       | `system_events::subscribe_tokio` (turns on `system-events`) |
| `icons`       | none                       | `gradle::Icon` and `Project::icon`: the launcher icon from PNGs (build-dependency only; adds `image`) |
| `plugin-files` | none                     | `gradle::plugin_file` and `Project::plugin_root`: an app plugin described by its own `libmobile-plugin.toml` (build-dependency only; adds `toml`) |

## Usage

The app crate is a `cdylib`. List libmobile twice: once as a normal dependency
(with the features you want) and once as a build-dependency (for the Gradle
generator).

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
libmobile = { version = "0.1", features = ["camera"] }
log = "0.4"

[build-dependencies]
libmobile = "0.1"
```

### The app

```rust
use libmobile::MobileEvent;
use libmobile::android::{AndroidApp, InputEvent, InputStatus, MobileApp, run};
use libmobile::worker::Workers;

struct App {
    jobs: Workers<String>,
}

impl MobileApp for App {
    fn event(&mut self, app: &AndroidApp, event: MobileEvent) {
        match event {
            MobileEvent::WindowCreated => { /* build the swapchain */ }
            // Delivered synchronously, before Android reclaims the window:
            // drop anything that borrows it here.
            MobileEvent::WindowDestroyed => { /* drop the swapchain */ }
            MobileEvent::Insets(insets) => { /* lay out inside the safe area */ }
            MobileEvent::Intent(intent) => { /* e.g. `am start ... --es cmd clear` */ }
            _ => {}
        }
    }

    fn input(&mut self, _app: &AndroidApp, _event: &InputEvent<'_>) -> InputStatus {
        InputStatus::Unhandled
    }

    fn tick(&mut self, _app: &AndroidApp) {
        for result in self.jobs.drain() { // try_recv: never blocks
            log::info!("worker finished: {result}");
        }
        // Advance state here; draw in `redraw_requested` (below).
    }
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let jobs = Workers::new();
    jobs.spawn("fetch", || "done".to_string()).unwrap();
    run(app, App { jobs });
}
```

`android::SurfaceTarget` wraps the current `ANativeWindow` as a
`raw-window-handle` 0.6 target, so wgpu's safe `create_surface` accepts it.
`android_activity` and `ndk` are re-exported, so the app uses the same versions
libmobile links against.

### Drawing on request

The loop follows winit's redraw and control-flow API, so an app draws only
when a frame is needed and sleeps otherwise:

- `android::request_redraw()`, from any thread, asks for one redraw, as
  winit's `Window::request_redraw`. Several requests before the next vsync
  are one redraw.
- `MobileApp::redraw_requested(app, vsync)` is called after `tick` when the
  redraw is due: at the first iteration after the next vsync, only while a
  window exists and the activity is resumed. Acquire the surface image,
  draw and present there, and present every image you acquire. To keep
  animating, call `request_redraw()` from it: the next call comes at the
  following vsync. `vsync` carries the frame's time and the display's
  refresh period (`period_nanos`); `android::vsync_period()` gives the
  last known period between frames.
- `MobileApp::control_flow()` says how the loop waits after an iteration:
  `ControlFlow::Poll` (not at all), `Wait` (until input, a lifecycle
  event, a bridge report, a finished `Workers::spawn` task or a due
  redraw) or `WaitUntil(instant)` (for a timer). A pending redraw wakes
  the loop whatever it returns.

libmobile requests a redraw itself on `WindowCreated`, `WindowResized`,
`RedrawNeeded` and `Resume`; anything else that changes what the app shows
is the app's to request. A request made with no window or while paused
waits for the next window or `Resume`. Redraws are paced by Android's
vsync: libmobile posts an `AChoreographer` frame callback, on a
`libmobile-vsync` thread of its own, only while a redraw is pending, so an
idle app gets no callbacks and no wakes. At debug level libmobile logs
`libmobile: 5 s: <n> redraws, <m> wakes` every 5 s while any happen, and
nothing while idle (target `libmobile::android::vsync`).

```rust
use libmobile::android::{AndroidApp, ControlFlow, MobileApp, Vsync, request_redraw};

impl MobileApp for App {
    // event, input, tick as above; request_redraw() when state changes.
    fn redraw_requested(&mut self, _app: &AndroidApp, _vsync: Vsync) {
        // acquire, draw, present
        if self.animating {
            request_redraw();
        }
    }

    fn control_flow(&self) -> ControlFlow {
        ControlFlow::Wait
    }
}
```

`MobileApp::poll_timeout` is deprecated: the default `control_flow` is
derived from it (100 ms by default), so an app written for 0.5.12, drawing
in `tick`, waits as it did. A send through `Workers::sender()` does not
wake the loop by itself; under `Wait`, wake it after sending with
`AndroidApp::create_waker`.

### Gradle: generated

```rust
// build.rs
fn main() {
    libmobile::gradle::Project::new("com.example.app")
        .label("Example")
        .permission("android.permission.INTERNET")       // optional
        .url_scheme("example")                            // optional: open on example:// links
        .extra_script("android/extra.gradle.kts")         // optional, applied last
        .generate()
        .expect("gradle project");
}
```

On host builds `generate()` does nothing, so `cargo test` on the app is
unaffected. For an Android target it writes a complete project (settings, root
and app build scripts, manifest, and `local.properties` from `ANDROID_HOME`)
that packages the `.so` cargo just built:

```sh
cargo build --release --target aarch64-linux-android --lib
gradle -p target/aarch64-linux-android/release/gradle/<package> assembleDebug
```

### The app's own plugins

An app can add `MobileActivityPlugin`s of its own, for the Android it needs
that libmobile does not ship. Register each one from the build script:

```rust
use libmobile::gradle::{AppPlugin, Project};

Project::new("dev.tmzt.shottoss")
    .plugin(
        AppPlugin::new("dev.tmzt.shottoss.media.MediaStorePlugin")
            .sources("android/java")                     // relative to the crate root
            .permission("android.permission.READ_MEDIA_IMAGES")
            .manifest("<queries><package android:name=\"com.google.android.apps.photos\" /></queries>")
            .application("<meta-data android:name=\"k\" android:value=\"v\" />")
            .dependency("androidx.exifinterface:exifinterface:1.3.7"),
    )
    .generate()
    .expect("gradle project");
```

```kotlin
// android/java/dev/tmzt/shottoss/media/MediaStorePlugin.kt
package dev.tmzt.shottoss.media

object MediaStorePlugin : dev.highbay.libmobile.MobileActivityPlugin {
    override fun onResume(activity: android.app.Activity) = nativeResumed()
    private external fun nativeResumed()   // exported by the app's own cdylib
}
```

- **The class** is a Kotlin `object`, fully qualified. It may not be in
  `dev.highbay.libmobile` or a package libmobile ships Kotlin in; use the
  app's own package.
- **Sources** are source roots, relative to the crate root (or absolute),
  compiled in place. `generate()` fails, naming the path, if a root is
  missing or no root has `<package as dirs>/<Class>.kt` declaring
  `object <Class>`. A plugin with no sources comes from an AAR.
- **Order:** every hook reaches libmobile's plugins first, then the app's,
  in the order of the `plugin` calls. The generated project lists them in
  `GeneratedAppPlugins.kt`; with no app plugins it is unchanged.
- **Natives:** the plugin's `external fun`s are exported by the app's
  cdylib (`Java_dev_tmzt_shottoss_media_MediaStorePlugin_nativeResumed`),
  which is registered before the first `onCreate`.
- **What it may use from libmobile's Kotlin:** `MobileActivityPlugin`,
  `MobileNativeActivity`, `GeneratedPlugins.activePlugins` and
  `GeneratedAppPlugins.plugins`. The rest (`NativeLib`, the `bridge`
  objects, the feature plugins) is internal and may change in any release;
  reach libmobile's capabilities through the app's own native method and
  libmobile's Rust API. Activity and permission request codes `0x4000` to
  `0x7FFF` are libmobile's.

A plugin that ships in a crate of its own can describe itself in a
`libmobile-plugin.toml` at its root (feature `plugin-files`), so the app
names only where it is:

```toml
schema = 1

[group.main]
plugins = ["dev.tmzt.adsim.AdsimPlugin"]
sources = ["android/java"]          # relative to this file
application = ['<activity android:name="dev.tmzt.adsim.AdsimActivity" />']
# also: permissions, manifest, dependencies
```

```rust
Project::new("dev.example.app")
    .plugin_root(adsim::build::root(), None)       // group "main"
    .generate()?;
```

`plugin_root` takes a folder holding `libmobile-plugin.toml`, or a
companion `.toml` file (no `sources`; for a plugin compiled into an AAR
named in its `dependencies`), and a group name, `None` meaning `main`.
`generate()` reads the file and checks every value as the builder would,
failing with the file and group named; unknown keys are refused. AAR and
JAR files and catalogs come later
([plan](docs/design/20261212_01_PLUGIN_FILES_PLAN.md)).

In your own Gradle project, subclass `MobileNativeActivity` with
`override val plugins = GeneratedPlugins.activePlugins + GeneratedAppPlugins.plugins + MyPlugin`,
or set the project property `LIBMOBILE_APP_PLUGINS_ROOT` to a source root
holding your own `dev/highbay/libmobile/GeneratedAppPlugins.kt` before
applying `libmobile.gradle`.

### App icon

With the `icons` feature on the build-dependency, the build script makes
the launcher icon from PNGs:

```toml
[build-dependencies]
libmobile = { version = "0.2", features = ["icons"] }
```

```rust
use libmobile::gradle::{Icon, Project};

Project::new("com.example.app")
    .icon(
        Icon::png("icon/icon-1024.png")          // square, at least 432 px
            .background_color([0x20, 0x24, 0x2c]) // or .background_png(...); default white
            .monochrome_png("icon/mono-1024.png"), // optional: themed icons (Android 13+)
    )
    .generate()
    .expect("gradle project");
```

The master is scaled (Lanczos3) into the centre 66 dp of the 108 dp
adaptive icon; `.full_bleed()` uses artwork already made for that canvas
unchanged, and `Icon::pngs(&[(size, path), ...])` takes PNGs at known
sizes. The project gets the adaptive icon (`mipmap-anydpi-v26`), its
foreground, background and monochrome layers at every density, legacy
square and round `ic_launcher` PNGs (48 to 192 px), and `android:icon` /
`android:roundIcon` in the manifest. A source that is not a square PNG
fails `generate()` with an error naming it. Without `icon()`, nothing
changes. The feature stays off the app's normal dependency: nothing is
added to the APK's native code.

### Foreground service

With the `foreground-service` feature, a foreground service keeps the
process from being frozen in the background, so the app's own threads keep
running with the screen off. Declare it with its types in the build script:

```rust
use libmobile::gradle::ServiceType;

libmobile::gradle::Project::new("com.example.app")
    .foreground_service(&[ServiceType::SpecialUse("a link to the user's own server")])
    .generate()
    .expect("gradle project");
```

This adds the `<service>` element and its permissions (`FOREGROUND_SERVICE`,
`FOREGROUND_SERVICE_<TYPE>`, `POST_NOTIFICATIONS`, `WAKE_LOCK`). By default,
swiping the app away from Recents stops the service;
`.foreground_service_keeps_running()` changes that.

Start it while the app is visible, from any thread. Ask for
`POST_NOTIFICATIONS` first, or the notification is hidden:

```rust
use libmobile::android::service::{self, NotificationAction, NotificationContent, ServiceOptions};

let mut content = NotificationContent::new("Example", "connected");
content.actions.push(NotificationAction::new("ping", "Ping"));
let mut options = ServiceOptions::new(vec![ServiceType::SpecialUse("")], content);
options.controls.ongoing = true; // posted again if dismissed
options.controls.exit = true; // an Exit button
options.controls.wake_lock_toggle = true; // a wake-lock button
service::start(&options)?;
service::update_text("3 messages")?;
```

Button taps, Exit and the service's own changes arrive as
`MobileEvent::Service(ServiceEvent::…)`. Exit stops the service, delivers
`Exited` and finishes the activity; the app's threads end themselves.

`update` (title, text, buttons and tag) and `update_text` work from any
thread while the service runs, also with the activity stopped and no
frames drawn; each is posted at once, without sound or heads-up. A tap on
the notification's body opens the app and arrives as
`ServiceEvent::Tapped(tag)`, with `NotificationContent::tag` from the
latest `start` or `update`.

### Alert notifications

With the `notifications` feature, `android::notify` posts dismissable
alerts on the app's own channels, apart from the service's, from any
thread. The app asks for `POST_NOTIFICATIONS` itself; without it `post`
gives `NotifyError::PermissionDenied`.

```rust
use libmobile::android::notify::{self, Channel, Importance, NotificationAction, NotificationContent};

let channel = Channel::new("questions", "Questions", Importance::High);
let mut content = NotificationContent::new("Agent 3", "needs an approval");
content.tag = Some("agent-3".into()); // returned on a tap, at most 256 bytes
content.actions.push(NotificationAction::new("approve", "Approve"));
notify::post("agent-3", &content, &channel)?; // the same id replaces it
notify::cancel("agent-3")?;
```

The channel is created on its first post, and Android keeps its
importance and sound from then on: a different importance needs a new
channel id. A tap on the body opens the app, removes the alert and arrives
as `MobileEvent::Notify(NotifyEvent::Tapped { id, tag })`, also when it
starts the app; a button arrives as `NotifyEvent::Action { id, action }`.
`cancel_all()` removes the app's alerts, not the service's notification.

### Battery optimization

With the `battery` feature, `android::battery` reads the app's battery
settings and opens the pages where the user changes them. Call it when the
app decides to, from any thread, while the app is visible:

```rust
use libmobile::android::battery;

let state = battery::state()?; // ignoring_optimizations, background_restricted, manufacturer
if !state.ignoring_optimizations {
    // The Allow/Deny dialog. Needs `.request_ignore_battery_optimizations()`
    // in the build script. Not for apps on Google Play: use open_settings().
    battery::request_ignore_optimizations()?;
}
// On Samsung, the battery page where app sleeping is set; elsewhere, or if
// it is not found, the app's own settings page. Returns which opened.
let page = battery::open_vendor_battery()?;
```

`open_settings()` opens the list of every app's setting and
`open_app_details()` the app's own settings page. Android does not report
the answer: with `system-events`, `SystemEvent::BatteryExemption(bool)`
arrives when the exemption has changed, checked each time the app becomes
visible or focused.

### Opening a link

`android::link::open_link` asks Android to open an http or https link in
the app that handles it, normally the browser. Any thread, while the app is
visible:

```rust
use libmobile::android::link::{self, OpenLinkError};

match link::open_link("https://example.com/a?k=v") {
    Ok(()) => {}                           // sent; it does not wait for the browser
    Err(OpenLinkError::NoHandler) => {}    // no app takes it
    Err(OpenLinkError::NotVisible) => {}   // the app is hidden
    Err(err) => log::warn!("{err}"),       // BadUrl: not http or https
}
```

Other schemes (`file:`, `intent:`, `mailto:` and the rest) are refused.
`link::check_link` makes the same check without opening anything. The link
is logged at debug level without its query or fragment.

### App directories

`android::dirs::files_dir()` and `cache_dir()` give the app's private
directories (`Context.getFilesDir()` and `getCacheDir()`) from any thread,
with no `AndroidApp`. The files directory is kept until the app is
uninstalled or its data cleared, and is the same as
`AndroidApp::internal_data_path()`; Android may delete the cache
directory's files when storage is low. Both exist when returned. `None`
only if the JNI call fails, which is logged.

```rust
use libmobile::android::dirs;

let files = dirs::files_dir();   // Some("/data/user/0/<package>/files")
let cache = dirs::cache_dir();   // Some("/data/user/0/<package>/cache")
```

### Memory trim levels

`MobileEvent::TrimMemory(TrimLevel)` reports each
`ComponentCallbacks2.onTrimMemory` call, through the main loop like the
other bridges. Levels are ordered by pressure (`RunningModerate` up to
`Complete`); from API 34 Android sends only `UiHidden` and `Background`.
A level Android adds later maps to the nearest lower known one.
`MobileEvent::LowMemory` is unchanged. With `system-events`,
`SystemEvent::TrimMemory` also reaches subscribers on other threads.

```rust
use libmobile::{MobileEvent, TrimLevel};

match event {
    MobileEvent::TrimMemory(level) if level >= TrimLevel::Background => { /* drop caches */ }
    _ => {}
}
```

### Night mode and the system bars

`android::night_mode(&app)` reads the system's night (dark) mode from the
configuration: `Some(true)`, `Some(false)`, or `None` when undefined. A
change arrives as `MobileEvent::ConfigChanged`, without recreating the
activity; read it again then.

The app draws behind the status and navigation bars (libmobile makes every
app edge-to-edge), so it paints their background itself, in its own frame.
`android::set_system_bar_icons(status_dark, navigation_dark)` picks dark or
light icons to go on top, from any thread. From its first call the
system's contrast scrims are off and the bars' own colours transparent, so
only what the app draws shows behind them; the choice is applied again to
each new window.

```rust
use libmobile::android::{night_mode, set_system_bar_icons};

let dark = night_mode(app).unwrap_or(false);
set_system_bar_icons(!dark, !dark); // dark icons over a light theme
```

### Build info

`android::build_info()` gives the device's manufacturer, brand and model
(`Build.MANUFACTURER`, `BRAND` and `MODEL`) from any thread, read once and
kept. Only those three: libmobile never reads the serial, `ANDROID_ID`,
the IMEI, the advertising ID, the fingerprint, or anything else that
identifies the unit or its owner. A missing value is empty; `None` only if
the JNI call fails, which is logged.

```rust
if let Some(info) = libmobile::android::build_info() {
    // "samsung", "samsung", "SM-S918U"
    log::info!("{} {} {}", info.manufacturer, info.brand, info.model);
}
```

### Clipboard

Feature `clipboard`. `android::clipboard::read_text(&app)` gives the plain
text of the clipboard's first item, for an app's own Paste button:
`Ok(None)` when it is empty or holds no text (an image), and
`Err(ClipboardError::NotFocused)` while the app's window does not have
focus, since from Android 10 only the app in front may read the
clipboard. `has_text(&app)` says whether there is text from the clip's
description only. From Android 12 the system shows a "pasted from your
clipboard" toast when `read_text` reads a clip another app copied, so read
it on the user's tap and use `has_text` to enable the button.
`write_text(&app, text)` puts plain text on the clipboard, labelled with
the app's name, for an app's own Copy button; it needs no permission and
no focus. It gives `Ok(Copied { system_notice })`: `true` on Android 13
and later, where the system confirms the copy itself (One UI with a
toast), so the app shows nothing; `false` on older versions, where the
app may show its own short "Copied". Any thread; libmobile never logs the
text.

```rust
use libmobile::android::clipboard;

if clipboard::has_text(&app).unwrap_or(false) {
    // On the user's Paste tap:
    if let Ok(Some(text)) = clipboard::read_text(&app) {
        insert(&text);
    }
}

// On the user's Copy tap:
if let Ok(copied) = clipboard::write_text(&app, &question) {
    if !copied.system_notice {
        show_copied_notice();
    }
}
```

### All files access and media scans

Feature `all-files-access`, for an app that works on the phone's shared
storage through POSIX paths, as a file manager or gallery does. All files
access (`MANAGE_EXTERNAL_STORAGE`, Android 11 and later) is not a runtime
permission: the build script declares it with `Project::all_files_access()`
(the feature alone does not), and the user turns it on in a settings page.
`android::all_files_access::state()` answers `Granted` or `Missing`, or
`Err(NotDeclared)` when the manifest lacks the permission and
`Err(Unsupported)` below API 30. `open_settings()` opens the app's own page
(`AccessPage::App`), or the list of apps where the vendor has no per-app
page (`List`); the app must be visible. Android reports nothing back, so
read `state()` again on `MobileEvent::Resume`. `external_storage_dir()` is
the primary shared volume (`/storage/emulated/0`), so the app need not
write `/sdcard` by hand. Google Play allows the permission only for apps
whose core purpose needs it; sideloaded apps are not bound by that.

Feature `media-scan`, no permission: `android::media_scan::scan_paths(&[path])`
asks MediaStore to scan absolute paths (at most 1 024 per call), so new,
changed and deleted files show up in other apps (Google Photos, Files)
without waiting for the next full scan. It returns once the scan is
queued. Any thread, both features.

```rust
use libmobile::android::{all_files_access, media_scan};
use libmobile::all_files_access::AllFilesAccess;

// In MobileEvent::Resume, and on the user's "Allow" tap:
match all_files_access::state() {
    Ok(AllFilesAccess::Granted) => browse(all_files_access::external_storage_dir()?),
    Ok(_) => { all_files_access::open_settings()?; }
    Err(err) => log::warn!("all files access: {err}"),
}

// After deleting a photo through POSIX:
media_scan::scan_paths(&[photo.as_path()])?;
```

```rust
// build.rs
libmobile::gradle::Project::new("com.example.files")
    .all_files_access()
    .generate()?;
```

### Free space and the cache quota

Feature `disk-space`. `disk_space::statvfs_space(path)` gives `free` (the
bytes an unprivileged process may write now) and `total` for the volume
holding a path, on any Unix host, in microseconds.
`android::disk_space::space(path)` adds `allocatable` (Android's
`getAllocatableBytes`: what it could give the app by also clearing other
apps' caches) and `cache_quota` (`getCacheQuotaBytes`: how much cached
data this app may keep before its cache is cleared first); those two are
`None` when Android cannot say, and the call may block for tens of
milliseconds, so keep it off the frame path. Android sends nothing when
storage runs low, so `watch(path, interval)` (the files directory when
`path` is `None`) reads `statvfs` on resume and every `interval` (at
least 1 s) while the activity is resumed, from a `Handler` on the main
looper, and posts each reading as `MobileEvent::DiskSpace`; a paused app
has no timer. libmobile does not grade the readings: deciding when space
is short is the app's (libmorph's) job. `unwatch()` stops it.

```rust
use libmobile::android::disk_space;
use std::time::Duration;

disk_space::watch(None, Duration::from_secs(60))?;
// In MobileApp::event:
if let MobileEvent::DiskSpace(space) = event {
    if space.free < 1 << 30 {
        trim_caches();
    }
}
// Before a large write, off the loop thread:
let room = disk_space::space(&dirs::cache_dir().unwrap())?;
```

### Text input

`android::set_text_input(&app, Some(value))` focuses an invisible field
holding `value` and shows the soft keyboard; `None` hides it. The field
owns the IME connection, so composition, autocorrect and voice input
work while the app draws every pixel. `MobileEvent::TextChanged` carries
the field's whole text after each edit, and `Insets::ime_bottom` the
keyboard's height.

`set_text_input_with(&app, value, &options)` asks for a keyboard with
`libmobile::TextInputOptions`: `multiline`, `kind` (`TextKind::Text`,
`Url`, `Email`, `Number`, `Password`), `action` (`TextAction::Done`,
`Send`, `Go`, `Search`, or `None` for an Enter key) and `autocorrect`
(`false` also turns suggestions off). The default is one line of text
with Done and autocorrect; `set_text_input` uses it. New options while
the keyboard is up are applied at once. The full-screen editor of a
landscape keyboard is never used.

- `MobileEvent::TextAction(action)`: the action key, or Enter on one line
  (also with `TextAction::None` and from a hardware keyboard). The
  keyboard stays up; the app hides it if it wants to. On many lines with
  `TextAction::None`, Enter is a newline in `TextChanged` instead.
- `MobileEvent::TextInputDismissed`: the user (Back, the keyboard's hide
  key) or the system closed the keyboard while the field was active,
  reported once. The field keeps its text and focus, so
  `set_text_input_with(&app, Some(..), ..)` shows it again. Hiding it with
  `None` reports nothing.

```rust
use libmobile::{MobileEvent, TextAction, TextInputOptions};
use libmobile::android::set_text_input_with;

// A terminal's keyboard: one line, Enter, no suggestions.
let mut options = TextInputOptions::default();
options.action = TextAction::None;
options.autocorrect = false;
set_text_input_with(&app, Some(""), &options);

// In MobileApp::event:
match event {
    MobileEvent::TextChanged(text) => edited(&text),
    MobileEvent::TextAction(_) => enter(),
    MobileEvent::TextInputDismissed => keyboard_closed(),
    _ => {}
}
```

### Images

Feature `image-codec`: decoding and encoding through Android's own codecs,
with no image crate in the app. `android::image_codec::decode_image(&bytes,
max_side)` goes through `ImageDecoder`: it applies the EXIF orientation of
a JPEG or HEIF, reads HEIC/HEIF, PNG, JPEG, WebP, GIF, BMP and DNG (the
first frame of an animation), and gives `Rgba`: sRGB, straight alpha, rows
packed, the long side at most `max_side` (0 keeps the full size; never
enlarged; `fit_within` gives the size). `encode_image(&rgba, Encoding::Jpeg
{ quality } | Encoding::Png)` goes through `Bitmap.compress`; JPEG has no
alpha, so encode an image that is not `is_opaque()` as PNG. `probe_image`
reads the MIME type, the stored size and the EXIF orientation from the
headers only. Errors say why (`Unsupported`, `Malformed`, `Incomplete`,
`TooLarge` over 64 Mi pixels, `BadInput`, `OutOfMemory`).

All three block (a 12 MP HEIC takes some hundreds of milliseconds) and may
run on any thread **except** the main loop's; they need no `AndroidApp`.

```rust
use libmobile::android::image_codec::{self, Encoding};

// On a worker thread:
let info = image_codec::probe_image(&bytes)?;
let thumb = image_codec::decode_image(&bytes, 192)?;
let image = image_codec::decode_image(&bytes, 2048)?;
let encoding = if image.is_opaque() { Encoding::Jpeg { quality: 90 } } else { Encoding::Png };
let upload = image_codec::encode_image(&image, encoding)?;
```

### Asking for a photo or video

Feature `media-request`: one call opens Android's own chooser for media
(`ACTION_GET_CONTENT` in `Intent.createChooser`: the gallery, Files,
Drive...) with optional camera entries, or the system Photo Picker. No
AndroidX: a content provider of libmobile's own lets the camera app write a
full-size photo or video into `cache_dir()/libmobile-media/`.

`android::media::request_media(&app, &request)` returns a `MediaRequestId`
at once; the answer is `MobileEvent::Media(MediaResponse)`. A
`MediaRequest` (start from `MediaRequest::default()`) sets the `kind`
(`Images` by default, `Videos`, `ImagesAndVideos`, `Any`, `Mime(list)`),
the `camera` entry (`None`, `Photo`, `Video`, `PhotoAndVideo`), the
`picker` (`Chooser`, or `PhotoPicker` when there is no camera entry, the kind
is images and/or videos and the device has it, API 33+ or API 30+ with the
SDK extension; otherwise the chooser, and `MediaReply::picker` says which),
`max_items` (1 to 100), `max_bytes` per item (32 MiB by default) and the
`delivery`: `Bytes` in memory, or a `File` in the cache for the app to move
(left-over files are deleted after 24 hours). Each `MediaItem` carries its
`source` (`Picked` or `Camera`), URI, MIME type, display name, size, JPEG
EXIF orientation (the pixels are not rotated) and `data` (`Bytes`, `File`,
`TooLarge`, `Unreadable`). Errors: `Cancelled`, `Busy` (one request at a
time), `NoApp`, `NotVisible`, `PermissionDenied { settings_only }`,
`Failed`. An answer after the activity or the process was recreated has
`request: None`.

The manifest gets no permission. When the app's manifest declares CAMERA
(the in-process `camera` feature does), Android refuses the camera app
until it is granted, so a request with a camera entry asks for CAMERA first
(`CameraPermission::Ask`; a refusal fails the request and no chooser
opens), or leaves the camera entry out (`IfGranted`, `camera_left_out`).
The answer to that dialog is not delivered as `MobileEvent::Permissions`.

```rust
use libmobile::android::media::{self, CameraEntry, MediaData, MediaRequest};

let mut request = MediaRequest::default();
request.camera = CameraEntry::Photo;
let id = media::request_media(&app, &request);
// Later, in `MobileApp::event`:
// MobileEvent::Media(response) if response.request == Some(id) => {
//     for item in response.result?.items { if let MediaData::Bytes(jpeg) = item.data { ... } }
// }
```

### System events

With the `system-events` feature, any thread can follow what happens to the
app, without the main loop or an async runtime:

```rust
use libmobile::system_events::{self, SystemEvent};

let events = system_events::subscribe();
std::thread::spawn(move || loop {
    match events.next_blocking() {
        SystemEvent::Visible(seen) => log::info!("visible: {seen}"),
        SystemEvent::Network(None) => log::info!("no network"),
        SystemEvent::DeviceIdle(false) => { /* Doze ended: reconnect */ }
        _ => {}
    }
});
```

Events are visibility, focus, the foreground service, the default network,
Doze and, with `battery`, the battery exemption. Each subscriber gets every event after it subscribes, in order.
`system_events::current()` gives the latest of each kind. With the `tokio`
feature, `subscribe_tokio()` returns a tokio `UnboundedReceiver` instead.

### Gradle: your own project

Skip `gradle::Project`. Apply the generated script from your app module
instead:

```kotlin
apply(from = "<target>/aarch64-linux-android/release/libmobile-gradle/libmobile.gradle")
```

In your manifest, set the activity to `dev.highbay.libmobile.MobileNativeActivity`
(or a subclass), point the `android.app.lib_name` meta-data at your cdylib, and
set `android:launchMode="singleTop"` so `onNewIntent` reaches the running
instance. Plugin permissions and manifest entries are still merged in by
`libmobile.gradle`.

To open the app from `myapp://` links (what `Project::url_scheme("myapp")`
generates), add a filter to the activity:

```xml
<intent-filter>
    <action android:name="android.intent.action.VIEW" />
    <category android:name="android.intent.category.DEFAULT" />
    <category android:name="android.intent.category.BROWSABLE" />
    <data android:scheme="myapp" />
</intent-filter>
```

The link arrives as a `MobileEvent::Intent` whose `data` is the URL.
libmobile logs it only up to its path (`intent::redact_url`).

### Gradle: through a wrapper crate

Cargo hands libmobile's `links` metadata (`DEP_LIBMOBILE_GRADLE_SCRIPT`) only
to crates that depend on libmobile directly. A crate that wraps libmobile
declares its own `links` key and republishes the metadata from its build
script:

```rust
// the wrapper's build.rs (libmobile is also one of its build-dependencies)
fn main() {
    libmobile::gradle::forward_metadata();
}
```

The app then depends on the wrapper alone. It keeps libmobile only as a
build-dependency, and reads the wrapper's key:

```rust
// the app's build.rs
libmobile::gradle::Project::new("com.example.app")
    .env_prefix("libmorph") // the wrapper's `links`: DEP_LIBMORPH_GRADLE_SCRIPT
    .generate()
    .expect("gradle project");
```

## Examples

Both examples have no Gradle files of their own: each one's `build.rs` generates
the project. `examples/build.sh` runs both stages:

```sh
examples/build.sh bitmap             # build the APK
examples/build.sh wgpu --install     # build, install with adb, and launch
```

The script needs the `aarch64-linux-android` rustup target, an Android SDK
(platform 35) with an NDK, Gradle 9.x, and JDK 17 or 21. If it can't find
them, set `ANDROID_HOME`, `ANDROID_NDK_ROOT`, and `JAVA_HOME`.

### `bitmap`

No GPU at all. Each frame is computed on the CPU and written straight into the
window's locked buffer at about 30 fps. It shows the plumbing in its plainest
form:

- hatched edges mark the system bars and cutout reported by the insets bridge,
  and a bouncing box stays inside them;
- touches leave white dots;
- an intent to the running instance clears the dots:

  ```sh
  adb shell am start -n dev.highbay.libmobile.example.bitmap/dev.highbay.libmobile.MobileNativeActivity --es cmd clear
  ```

The scene renderer is platform-free, so `cargo test -p libmobile-example-bitmap`
runs on the host.

### `wgpu`

A full-screen WGSL fragment shader (`src/shader.wgsl`). Its uniforms carry the
surface size, the time, the safe area, and the last touch. The part worth
copying is the surface lifecycle:

- the device and pipeline are built once and survive backgrounding;
- `WindowCreated` builds a swapchain from `SurfaceTarget`;
- `WindowDestroyed` drops it synchronously, inside the poll callback, before
  Android takes the window back.

It draws only on request, with `ControlFlow::Wait`: a still screen costs
nothing. A tap turns the animation on or off (off at start); it logs
`android::vsync_period` at each tap and every 600 frames, and libmobile's
5 s redraw line at debug. `--es cmd open-link` opens
`https://example.com/a?k=secret` in the browser; `--es cmd open-link-later` tries again from a thread after
5 s, so a call while the app is hidden can be tried after Home.
At start it logs the files and cache directories (`android::dirs`) and
whether the files directory is `internal_data_path()`, and the build info
(`android::build_info`). It logs each `MobileEvent::TrimMemory`
(`adb shell am send-trim-memory dev.highbay.libmobile.example.wgpu UI_HIDDEN`).
`--es cmd clipboard` logs `android::clipboard::has_text` and the length
of `read_text`'s text, never the text; `--es cmd clipboard-write` writes
the fixed text `libmobile-clipboard-check-29Q` and logs only the
`Result`. `--es cmd image-codec` probes,
decodes (full size and at 2048, timed) and re-encodes as JPEG 90 and PNG
every file in the app's `cache/codec-test/` (copied in with `adb push` and
`run-as ... cp`), logging each result. `--es cmd media-pick`,
`media-multi`, `media-camera`, `media-video`, `media-photo-picker` and
`media-small` each make one `android::media::request_media` call, and each
`MobileEvent::Media` is logged without its URIs or names. A still long
press opens the keyboard with the next of nine options (text with Done, a
URL with Go, the number pad, email with Send, a password, Search without
autocorrect, one line with Enter, many lines, many lines with Send) and
logs its name, each `TextChanged` (length and newlines, never the text),
`TextAction` and `TextInputDismissed`; `--es cmd keyboard-close` hides it.
`--es cmd files-access` logs `all_files_access::state()` and
`external_storage_dir()` (also logged on each resume), `files-access-open`
opens the All files access page and logs which, and
`--es cmd media-scan --es path <path>` scans one path. Built with
`LIBMOBILE_WGPU_NO_ALL_FILES=1`, the manifest leaves the permission out and
`files-access` logs `NotDeclared`. `--es cmd disk-space` logs
`disk_space::space` of the files directory and of `/storage/emulated/0`
with each call's time; `disk-watch` (optionally `--es interval <seconds>`)
watches the files directory and logs each `MobileEvent::DiskSpace`, and
`disk-unwatch` stops it. Its own app plugin, `ResumeLogPlugin`
(`examples/wgpu/android/java/`, registered with `Project::plugin`), logs
each resume and reports it to a native in the example's cdylib.

## Development

```sh
cargo test --workspace                     # host: codegen, gradle, platform-free types
cargo test -p libmobile --all-features
cargo clippy --target aarch64-linux-android --workspace --all-features
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

## Architectural decisions

| Document | Date | Status | Decision |
|---|---|---|---|
| [cpal on Android](docs/design/20261016_01_CPAL_FEATURE_PLAN.md) | 2026-10-16 | Implemented | An optional `cpal` feature adds cpal as an Android-only dependency, re-exported as `libmobile::android::cpal`. All steps are done. |
| [Runtime permission requests](docs/design/20261022_01_RUNTIME_PERMISSIONS_PLAN.md) | 2026-10-22 | In implementation | A core `PermissionPlugin` asks for dangerous permissions at runtime: `request_permissions` (with request ids, one at a time), `permission_granted`, `should_show_rationale` and `MobileEvent::Permissions`. Being built on the owner's instruction. |
| [Audio capture with input presets](docs/design/20261022_02_AUDIO_CAPTURE_PLAN.md) | 2026-10-22 | In implementation | A capture stream on AAudio with the input preset cpal cannot set, a platform-free `InputPreset`, and an `audiocapture` example. Being built on the owner's instruction. |
| [Secure blob store backed by Android Keystore](docs/design/20261022_03_SECURE_STORE_PLAN.md) | 2026-10-22 | Implemented | A `secure-store` feature: named byte blobs under envelope encryption with a non-exportable Keystore key (StrongBox when present), in no-backup storage. All steps are done. |
| [Key store for adapter-defined keys](docs/design/20261022_04_KEY_STORE_PLAN.md) | 2026-10-22 | Superseded (by libmorph 20261022_05_KEY_STORE_PLAN.md) | Adapter-defined key types with handles and a separate key space; replaced before implementation by libmorph's simpler key store plan. |
| [Declaring URL schemes, and redacting the intent log](docs/design/20261022_05_URL_SCHEMES_PLAN.md) | 2026-10-22 | Implemented | `Project::url_scheme` adds VIEW intent filters for custom schemes, and the intent log never shows a URL's query or fragment. All steps are done. |
| [Foreground service, notification controls and system events](docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md) | 2026-10-23 | In implementation | A generated foreground service controlled from Rust on any thread, with Termux-style notification controls, and system events from any thread with no async runtime. Released in 0.2.3; a device step is still open. |
| [Exempting the app from battery optimization and app sleeping](docs/design/20261023_02_BATTERY_EXEMPTION_PLAN.md) | 2026-10-23 | In implementation | A `battery` feature: the exemption dialog, the settings pages (Samsung's included) and `SystemEvent::BatteryExemption`. Released in 0.2.3; a device step is still open. |
| [Opening a link in another app](docs/design/20261023_03_OPEN_LINK_PLAN.md) | 2026-10-23 | Implemented | `open_link(url)` opens an http or https URL in the app that handles it, after checking it, with a redacted log line. All steps are done. |
| [The app's files and cache directories](docs/design/20261023_04_APP_DIRECTORIES_PLAN.md) | 2026-10-23 | Implemented | `android::dirs::files_dir()` and `cache_dir()`, from any thread. All steps are done. |
| [Android's memory-trim levels](docs/design/20261024_01_TRIM_MEMORY_PLAN.md) | 2026-10-24 | Implemented | `MobileEvent::TrimMemory(TrimLevel)` from `ComponentCallbacks2.onTrimMemory`. All steps are done. |
| [The device's vendor, make and model](docs/design/20261024_02_BUILD_INFO_PLAN.md) | 2026-10-24 | Implemented | `android::build_info()` gives the manufacturer, brand and model, and nothing that identifies the person or the unit. All steps are done. |
| [App icons from PNGs, made into Android resources](docs/design/20261024_03_APP_ICON_PLAN.md) | 2026-10-24 | In implementation | A host-only `icons` feature: `gradle::Icon` and `Project::icon` make the launcher, round, adaptive and monochrome icons from PNGs. Released in 0.2.5; a step is still open. |
| [Alert notifications, tap tags, and updating the ongoing notification](docs/design/20261024_04_NOTIFICATIONS_PLAN.md) | 2026-10-24 | In implementation | A `notifications` feature posts alerts on the app's own channels and reports taps by tag; the ongoing notification updates from any thread while suspended. Released in 0.2.6; the device step is still open. |
| [The system's night mode](docs/design/20261024_05_NIGHT_MODE_PLAN.md) | 2026-10-24 | In implementation | `android::night_mode` from the configuration's `uiMode`, and the system bars' icons set from Rust. Released in 0.2.6; the device checks are still open. |
| [Soft keyboard options, the action key and dismissal](docs/design/20261024_06_TEXT_INPUT_OPTIONS_PLAN.md) | 2026-10-24 | In implementation | `TextInputOptions` for the hidden field, `MobileEvent::TextAction` and `MobileEvent::TextInputDismissed`. Being built on the owner's word of 2026-11-03, for flankr's terminal keyboard, whose key must send Enter. |
| [Single-frame camera capture and QR scanning with auto zoom](docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md) | 2026-10-28 | In implementation | An in-process NDK camera that asks for CAMERA only on first use, one still frame (`camera-capture`), and QR scanning with rqrr, auto zoom around the app's pinch zoom, and exposure that steps down for screens (`camera-qr`); `camera` is the in-process base and the system camera app hand-off becomes `camera-intent` (0.3.0, breaking). Approved; in implementation. |
| [Asking the user for a photo or video through Android's own chooser](docs/design/20261028_02_MEDIA_REQUEST_PLAN.md) | 2026-10-28 | In implementation | A `media-request` feature: `ACTION_GET_CONTENT` in the system chooser with optional camera entries writing full size through libmobile's own content provider (no AndroidX), or the Photo Picker; the items' bytes or cache files in `MobileEvent::Media`; CAMERA asked for only when the manifest declares it and the camera entry is wanted, through a core permission gate the camera now shares. Approved; built as 0.3.4, its S23 checks open. |
| [Reading the clipboard's text](docs/design/20261028_03_CLIPBOARD_PLAN.md) | 2026-10-28 | In implementation | A `clipboard` feature: `android::clipboard::read_text` (the first item's text, `NotFocused` when Android 10's focus rule would hide it) and `has_text` (no Android 12 toast), read only. Being built on the owner's approval. |
| [Viewing and sharing the app's files, receiving shares, and decoding images through Android](docs/design/20261028_04_SHARE_AND_VIEW_PLAN.md) | 2026-10-28 | In implementation | Three features, no permissions and no Jetpack: `share-out` (a read-only provider of libmobile's own for `cache_dir()/libmobile-share/`, `view_file` and `share_file` in the system chooser, `prune`), `share-target` (the app as an `ACTION_SEND`/`SEND_MULTIPLE` target for `image/*` and `text/plain`, a translucent receiver copying the streams under a cap while it holds the grant, `MobileEvent::Shared`) and `image-codec` (`decode_image` through `ImageDecoder` with EXIF rotation and HEIC, `encode_image` through `Bitmap.compress`, `probe_image`). Approved; `image-codec` built on its own first (0.3.3), the two sharing features wait for the owner. |
| [Writing text to the clipboard](docs/design/20261029_01_CLIPBOARD_WRITE_PLAN.md) | 2026-10-29 | In implementation | The `clipboard` feature gains `android::clipboard::write_text` (`setPrimaryClip` of a plain-text clip labelled with the app's name; any thread, no permission), returning `Copied { system_notice }` so the app shows its own "Copied" only below Android 13; the same feature, since the write adds no permission or manifest entry. Requested for RoundTwo's Copy buttons. Released in 0.3.5 and checked over adb on the S23; pasting into another app is still to be seen on the phone. |
| [All files access, the shared storage root, and telling MediaStore about changed files](docs/design/20261119_01_ALL_FILES_ACCESS_PLAN.md) | 2026-11-19 | In implementation | Two features: `all-files-access` (`android::all_files_access::state`, `open_settings` to the app's own page with the list as a fallback, `external_storage_dir`) and `media-scan` (`android::media_scan::scan_paths` through `MediaScannerConnection`), with `Project::all_files_access()` declaring `MANAGE_EXTERNAL_STORAGE`; re-read on resume, `Unsupported` below API 30; additive (0.5.3). Requested by ShotToss in place of its own JNI; released in 0.5.3, its S23 checks open. |
| [Free space, the cache quota, and disk pressure reported when it changes](docs/design/20261119_02_DISK_SPACE_PLAN.md) | 2026-11-19 | In implementation | Low-level only, by its amendment of the same day: a `disk-space` feature with `statvfs_space` on any host and `android::disk_space::space` adding `getAllocatableBytes` and `getCacheQuotaBytes` (no storage-low broadcast exists for API 30+), and `watch(path, interval)`, a Kotlin `Handler` reading statvfs on resume and every interval only while resumed, never per tick, posting each reading as `MobileEvent::DiskSpace` through a `mailbox::Latest` slot; grading, thresholds and the default interval are libmorph's; additive patch. Requested by ShotToss; released in 0.5.4, its S23 checks open. |
| [Plugins contributed by the app itself](docs/design/20261120_01_APP_PLUGINS_PLAN.md) | 2026-11-20 | Implemented | `gradle::AppPlugin` and `Project::plugin`: the app's build.rs registers its own `MobileActivityPlugin` objects (fully qualified, outside libmobile's packages) with sources found relative to the crate root and optional permissions, manifest and `<application>` elements and AARs; written to a `GeneratedAppPlugins` object in the generated project and dispatched after libmobile's plugins; no earlier design existed; additive (0.5.5). Requested by the owner; released in 0.5.5 and taken up by libmorph 0.10.1 and libmorph-build 0.5.5. |
| [Releasing the microphone, a capture stream closed until it is reopened](docs/design/20261207_01_CAPTURE_RELEASE_PLAN.md) | 2026-12-07 | In implementation | `CaptureStream::release()` stops and closes the AAudio input stream so Android no longer counts the app as recording, keeping the callback, its clock, the format and the preset, and `is_open()`; reopening is the existing `set_preset`; additive (0.5.10). Asked for by the owner, for libmorph's `pause_capture`; Released in 0.5.10 (renumbered from 0.5.9, which the unmerged `textcode` branch holds) and checked on the S23: each release ends Android's recording, and a reopen starts it again. |
| [Plugin files, an app plugin described by its own TOML and registered by its root](docs/design/20261212_01_PLUGIN_FILES_PLAN.md) | 2026-12-12 | In implementation | Feature `plugin-files`: a TOML schema naming an app plugin's objects and contributions in groups (`main` by default), found as `libmobile-plugin.toml` at a source root, `META-INF/dev.highbay.libmobile/plugin.toml` inside an AAR or JAR, or a companion `<name>.libmobile.toml`, all searched by one call, `Project::plugin_root(path, group)`; local AARs and JARs added with `files(...)`; additive (0.5.12). Asked for by the owner after adsim's three constants; source-root and companion files and `plugin_root` being built first, for first-party plugins such as adsim. |
| [Redraws on request, paced by vsync, and winit's control flow for the main loop](docs/design/20261213_01_REDRAW_AND_CONTROL_FLOW_PLAN.md) | 2026-12-13 | In implementation | `android::request_redraw()`, `MobileApp::redraw_requested(app, vsync)` and `ControlFlow { Poll, Wait, WaitUntil }` from `MobileApp::control_flow()`, as winit's, with redraws paced by AChoreographer frame callbacks posted only while one is pending, and bridge reports waking a waiting loop; `poll_timeout` deprecated as the default; additive (0.5.13). Asked for by the owner so idle apps sleep; approved with its amendment (0.5.13, redraws stop at `Pause`, `Vsync` gives the period) and released in 0.5.13, its phone checks open; libmorph's frames-on-request plan depends on it. |
