# CHANGES

Planned work, rule changes, and departures from frozen plans, appended
oldest first under timestamped headings. Entries are never edited.

## 2026-10-16 09:15 EDT — Versions and tags

- Owner's instruction (2026-10-16): apply libcontrols' versioning rules to
  libmobile, recorded here rather than in a plan. AGENTS.md gains
  "Versions and tags": the version commit is tagged `v<version>`,
  `VERSIONS.md` lists the public API changes of each version, `0.x`
  bumps the minor version for anything not strictly additive and the patch
  version otherwise, and incompatible dependency bumps propagate up to
  libmorph and libmorph-build.
- `VERSIONS.md` starts with 0.1.0, recorded retroactively, and the tag
  `v0.1.0` is added on `21938c4`, the commit that set it.
- The `cpal` feature (`docs/design/20261016_01_CPAL_FEATURE_PLAN.md`,
  `ee0f098`) is strictly additive, so it is released as 0.1.1.

## 2026-10-22 07:05 EDT — Runtime permission requests

Plan: `docs/design/20261022_01_RUNTIME_PERMISSIONS_PLAN.md` (Draft).

Requested by the owner after libmorph's audiocapture example ran on the
Galaxy S23 with `RECORD_AUDIO` granted through `adb`, since libmobile
cannot ask for a permission at runtime. A new core
`bridge.PermissionPlugin` and an `onRequestPermissionsResult` hook on
`MobileActivityPlugin` let Rust call
`android::request_permissions` and `permission_granted`, with the
answer delivered as `MobileEvent::Permissions`. libmorph's audio capture
plan depends on it. To be released as 0.1.2 (strictly additive).

## 2026-10-22 07:18 EDT — Runtime permissions on the S23, and a stale Kotlin build

Plan: `docs/design/20261022_01_RUNTIME_PERMISSIONS_PLAN.md` (In
implementation), step 3.

On the owner's Galaxy S23 Ultra the `wgpu` example showed the system
dialog on a tap and logged `permissions [("android.permission.RECORD_AUDIO",
true)]` when allowed. libmorph's audiocapture example, on this branch, saw
both answers: an interrupted request (the app reinstalled while the dialog
was up) arrived as denied, and a later one as granted. An explicit "Don't
allow" is not yet checked.

Found while building libmorph against this branch: when a build switches
to another copy of libmobile, its `OUT_DIR` and so the staged Kotlin
source root (`libmobile.gradle`'s `java.srcDir`) move. Gradle's
incremental Kotlin compile in the generated project then fails with
"Unresolved reference 'WindowInsetsPlugin'" (and the other bridges) until
`gradle clean`. Not fixed here; a fix would belong in its own plan.

## 2026-10-22 07:24 EDT — cpal feature: ndk's AAudio API

Follows `docs/design/20261016_01_CPAL_FEATURE_PLAN.md` (Implemented),
agreed with the owner in the libmorph session.

The `cpal` feature now enables `ndk/audio` itself, so
`libmobile::android::ndk::audio` (AAudio) is available whenever cpal is.
Before, it was enabled only because cpal's own ndk dependency asks for
it. libmorph opens its Android capture stream through it, to set the
AAudio input preset that cpal cannot (libmorph
`docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md`, capture modes). Released
with 0.1.2; strictly additive.

## 2026-10-22 07:28 EDT — cpal feature: ndk's API 28 calls too

Corrects the entry "cpal feature: ndk's AAudio API" above. ndk 0.9 gates
`AudioInputPreset` and `AudioStreamBuilder::input_preset` behind its
`api-level-28` feature, so `cpal` enables `ndk/api-level-28` as well as
`ndk/audio`. An app on this feature then needs API 28. The projects
`libmobile::gradle` generates target API 29.

## 2026-10-22 07:53 EDT — Runtime permissions: request ids, a queue, and the rationale check

Plan: `docs/design/20261022_01_RUNTIME_PERMISSIONS_PLAN.md` (In
implementation), amended on the owner's instruction.

Before libmorph routes permission answers to apps, each request gets an
id that its answer carries. `PermissionPlugin` queues requests so a second
one no longer interrupts the first. `should_show_rationale` lets an app
tell a request that will show a dialog from one Android will deny
silently. Changes the unreleased `request_permissions` and
`PermissionsOutcome`; still released as 0.1.2.

## 2026-10-22 07:55 EDT — Permission ids and the queue on the S23

Plan: `docs/design/20261022_01_RUNTIME_PERMISSIONS_PLAN.md`, step 4.

On the owner's Galaxy S23 Ultra, with both permissions revoked, one tap in
the `wgpu` example made two requests back to back (`RECORD_AUDIO` as
request 1, `CAMERA` as request 2). The dialogs came one after the other,
and the answers arrived in order with their own ids and names. Both were
allowed; the owner was using the phone at the same time, so the denied
answer and `should_show_rationale` are not yet checked on a device.
`PermissionsOutcome::from_result` and `denied` became crate-private.

## 2026-10-22 08:06 EDT — Audio capture with input presets

Plan: `docs/design/20261022_02_AUDIO_CAPTURE_PLAN.md` (Draft), to be
implemented now on the owner's instruction, before libmorph switches to it.

libmorph had opened AAudio capture streams itself through
`libmobile::android::ndk` to set the input preset cpal cannot. The owner
pointed out that this belongs in libmobile, which libmorph wraps. libmobile
gains `android::CaptureStream` (open with a preset, change it while
recording, stop and start) and a platform-free `InputPreset`, under the
`cpal` feature. This revises the cpal plan's "no audio API of its own"
for the one thing cpal cannot do. A new `audiocapture` example shares the
`wgpu` example's GPU code and makes its plasma respond to the microphone.
The `wgpu` example stops asking for permissions it does not use, and the
permission checks move to the new example. Released with the runtime
permissions as 0.1.2.

## 2026-10-22 08:25 EDT — 0.2.0 released, not 0.1.2

Plans: `docs/design/20261022_01_RUNTIME_PERMISSIONS_PLAN.md` and
`docs/design/20261022_02_AUDIO_CAPTURE_PLAN.md` (both In implementation).

The owner asked for the work to be merged with proper versioning. Both
plans and the entries above expected 0.1.2. But the `cpal` feature now
turns on `ndk/api-level-28`, so an app built with it needs Android 9, which
a caller can observe. Under "Versions and tags" rule 4 that is not strictly
additive, so this is 0.2.0 (tag `v0.2.0`). libmorph and libmorph-build
take it with a minor bump of their own (rule 5).

Not yet checked on a device, and left open in the plans: an explicit
"Don't allow" with the rationale and a second request, and the plasma
responding to sound.

## 2026-10-22 18:19 EDT — Secure blob store (proposed)

Plan: `docs/design/20261022_03_SECURE_STORE_PLAN.md` (Draft). Requested
by the handlr session with the owner's approval: its libmorph companion
app needs a Noise private key and a server record kept on the device and
protected at rest, with no file-based fallback. The proposal is a
`secure-store` feature that does envelope encryption under an Android
Keystore AES-256-GCM key, using StrongBox where available, with the
ciphertext in no-backup storage. Proposed only, awaiting the owner.

## 2026-10-22 19:10 EDT — Key store for adapter-defined keys (proposed)

Plan: `docs/design/20261022_04_KEY_STORE_PLAN.md` (Draft), step 1 of
libmorph's `20261022_04_OPAQUE_KEYS_PLAN.md`. An adapter defines its
private key type `K` (implementing `SecretKey`) and its public opaque
type `P`. The store generates, seals, loads and validates `K`, and hands
out a `KeyHandle`. Sealing needs a `SealToken` only libmobile can make.
Keys have their own API and storage (a second space in
`SecureStorePlugin`), separate from the blob store. libdevice will
implement the same API on the desktop, and libmorph wraps both.

## 2026-10-22 20:32 EDT — Secure store: DeviceLocked and Platform

Plans: `docs/design/20261022_03_SECURE_STORE_PLAN.md` (In implementation),
and libmorph `docs/design/20261022_06_KEY_STORE_PLAN.md`, step 1.

A departure from the secure-store plan, before any release:
- `SecureStoreError::Locked` is `DeviceLocked`, and the plugin's error
  kind `locked:` is `device-locked:`. Owner: "Locked and DeviceLocked are
  different state (like in Connectbot, where keys can be unlocked to use
  them)". `Locked` is left for the key store's app-unlock flag.
- `Jni` is `Platform`.

## 2026-10-22 20:36 EDT — Secure store: the Application context, no `&AndroidApp`

Plans: `docs/design/20261022_03_SECURE_STORE_PLAN.md` (In implementation),
and libmorph `docs/design/20261022_06_KEY_STORE_PLAN.md`, step 2.

A departure from the secure-store plan, before any release. The key store
shares `SecureStorePlugin` and needs it to work without an activity, so
the plugin now takes a `Context`. Rust passes the Application that
android-activity registers with `ndk-context`, which is a new direct
dependency so libmobile shares android-activity's copy. The blob functions
drop `&AndroidApp`, as in `secure_store::get(name)`, and
`android::SecureStore` wraps them for libdevice's shape.

On the owner's S23 Ultra:
- the key is in StrongBox;
- the counter goes from 1 to 2 across a force-stop;
- a worker thread with no `AndroidApp` wrote a blob that the main thread
  read back (5 ticks);
- with the screen locked, an `unlocked_only` put reported
  `DeviceLocked`.

Not yet checked: reading an `unlocked_only` blob written while unlocked,
which needs the owner to unlock the phone.

## 2026-10-22 20:58 EDT — Unlock-required keys and blobs on the S23

Plans: `docs/design/20261022_03_SECURE_STORE_PLAN.md` and libmorph
`docs/design/20261022_06_KEY_STORE_PLAN.md` (steps 1 and 4).

With the owner's S23 Ultra unlocked (`deviceLocked=0`), the `securestore`
example generated key `device-unlocked` (`FLAG_DEVICE_UNLOCK_REQUIRED`),
used it inside `with_key`, and wrote and read back the `unlocked_only`
blob. After the screen was turned off over adb (`deviceLocked=1`), the
worker thread's next reads of both gave `DeviceLocked`. Key `device`
(no flags) loaded with the same fingerprint as before.

## 2026-10-22 23:30 EDT — URL schemes and a redacted intent log (approved)

Plan: `docs/design/20261022_05_URL_SCHEMES_PLAN.md` (Draft, approved by
the owner with libmorph's `docs/design/20261022_07_URL_SCHEMES_PLAN.md`,
which wraps it). `gradle::Project::url_scheme` declares VIEW intent
filters, and the intent log stops showing URLs past their path, so a
pairing secret in a fragment never reaches logcat.

## 2026-10-22 23:33 EDT — URL schemes on the S23

Plan: `docs/design/20261022_05_URL_SCHEMES_PLAN.md` (steps 1 and 2).

Step 1 is `1d9efda` and `5b37af0`. The `wgpu` example's merged
manifest has the `libmobile-wgpu` VIEW filter, and `assembleDebug`
builds it.

On the owner's S23 Ultra, with `am start -a android.intent.action.VIEW`:
- `libmobile-wgpu://example.ts.net:7347/pair#secret` cold-started the
  app (`LaunchState: COLD`), and it logged
  `…/pair<redacted>` with `is_new=false`;
- a link sent while the app was in front, and one sent after Home, both
  reached the running activity through `onNewIntent` (`is_new=true`).
  `dumpsys activity activities` still showed one activity in one task
  (`t4968`).

`secret` appeared in logcat only in adbd's record of the shell command,
never from the app. `singleTop` is enough, so the plan's open question
does not arise.

## 2026-10-23 18:06 EDT — Foreground service, notification controls and system events (proposed)

Plan: `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md` (Draft). Written
at the owner's request, relayed by the handlr session, as the libmobile
half of libmorph's `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md`,
with that plan's amendments folded in. New from the owner: Termux-style
controls set at start (a notification that cannot be swiped away, an Exit
button, a wake-lock toggle). Three open questions: background capture in
the S23 check, swipe-away, and the wake lock at start.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-23 18:09 EDT — Foreground service approved

Plan: `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md` (Draft, approved).
The owner approved it; section 7's recommendations stand (background
capture is checked, swipe-away stops the service by default, the wake
lock starts released). The release after it is 0.2.3.

## 2026-10-23 18:18 EDT — Foreground service: no background microphone

Plan: `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md`. On the
owner's instruction, an amendment drops background capture: the example
starts `specialUse` only, and step 4 has no capture check. Android stops
microphone input when the app is hidden. `ServiceType::Microphone` stays
in the API. libmorph's plan was approved at the same time and wraps this
one.

## 2026-10-23 18:30 EDT — Foreground service: departures in steps 1 to 3

Plan: `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md` (In
implementation). Small departures needed to make the plan work, none of
them changing its types, calls or behaviour:

- Step 1. `NotificationAction` and `ServiceOptions` have no `Default`
  and are `#[non_exhaustive]`, so another crate could not build them at
  all, and `Controls { ongoing: true, .. }` does not compile outside the
  crate. Added `NotificationAction::new(id, label)`,
  `ServiceOptions::new(types, content)` and
  `NotificationContent::new(title, text)`; the fields stay public and are
  set after. `ControlLabels`, which the plan names but does not define, has
  `exit`, `acquire_wake_lock`, `release_wake_lock` and `wake_lock_held`,
  a `Default` with the plan's text, and is `#[non_exhaustive]` like the
  rest.
- Step 1. The platform-free types live in `libmobile::service` (as the
  secure store's do in `libmobile::secure_store`) and are re-exported from
  `libmobile::android::service`, so they build and test on the host.
  `ServiceType` is defined in `codegen`, which build.rs also compiles, and
  re-exported as `gradle::ServiceType` and `android::service::ServiceType`.
  `MAX_ACTIONS`, `EXIT_ACTION` and `WAKE_LOCK_ACTION` name the limit and
  the reserved ids.
- Step 1. `stop()` while stopped returns `Ok`; the plan lists
  `NotRunning` only for update, set_wake_lock and actions.
  `foreground_service(&[])` panics, as `url_scheme` does on a bad scheme:
  Android needs a type. Several `SpecialUse` reasons: the first is used.
- Step 1. `ServiceEvent` lives in `libmobile::system_events`, which is
  compiled under `foreground-service` or `system-events`; the subscriber
  calls are under `system-events` only, so `MobileEvent::Service` works
  without it.
- Step 2 (`88bfe52`). The activity lifecycle callbacks are registered at
  the first activity's `onCreate`, not at the first `subscribe()`, and
  report only once Rust has subscribed. Registered at subscribe time, they
  miss the current activity's `onStart`/`onResume`, and counting it from
  the process importance can be wrong. The network callback and the Doze
  receiver are still registered at the first `subscribe()`. The first
  `subscribe()` also reports the state at that moment (`Visible`,
  `Focused`, `DeviceIdle`, and the network through its callback).
- Step 3. Without the microphone, on the owner's change of scope (relayed
  by the coordinator; the plan's amendment is the coordinator's): the
  example declares and starts with `specialUse` only and opens no capture
  stream. `ServiceType::Microphone` stays in the API and the manifest code.
- Step 3. The example has no Kotlin, so there is no `am broadcast` hook.
  `--es cmd start-later [--es delay <s>]` stops the service, then starts it
  again from a thread after the delay, so a start from the background can
  be tried after Home.

## 2026-10-23 18:53 EDT — Foreground service on the S23 (step 4, partial)

Plan: `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md`, steps 3 and 4.
The `background` example (`a923b6f`, built with `88bfe52`) on the
owner's Galaxy S23 Ultra (Android 16, API 36), over adb on the tailnet.
The phone was on cellular with Wi-Fi off, so the listener was
`nc -lk 7999` on the Mac's tailnet address. Battery setting as found, not
changed: not on the Doze allowlist (`is_ignoring_optimizations` gave
`Ok(false)`), `RUN_ANY_IN_BACKGROUND` default (allow), that is Samsung's
default "Optimized".

Passed:
- Step 3: it builds, runs, asks for `POST_NOTIFICATIONS` (granted with
  `pm grant` first), and starts: `background: start: Ok(())`,
  `libmobile: service Started`, `main loop Started`.
- The notification as `dumpsys notification` shows it:
  `flags=ONGOING_EVENT|ONLY_ALERT_ONCE|NO_CLEAR|FOREGROUND_SERVICE`,
  `category=service actions=3 vis=PRIVATE`, buttons `[0] "Exit"`,
  `[1] "Acquire wake lock"`, `[2] "Ping"`, each a `startService`
  PendingIntent; the text follows `update_text`
  (`android.text=String (45 lines sent to 100.103.47.86:7999)`).
- In the background (Home, `Visible(false)`) from 18:29:16 to past
  18:52, the listener got a line every 30 s with no gap: 46 lines, intervals
  30 or 31 s with the screen on. The process was not frozen
  (`isFrozen=false`, `curProcState=5` during the run).
- With the screen off (18:40:01 to 18:43:53, power button, by the owner),
  lines kept coming, but late once the CPU slept: intervals of 39, 34, 37
  and 36 s, as section 2 expects without a wake lock.
- System events at the first `subscribe()`: `Visible(true)`,
  `Focused(true)`, `DeviceIdle(false)`,
  `Network(Some(NetworkInfo { validated: true, metered: true, transport: Vpn }))`;
  then `Focused(false)` and `Visible(false)` when the screen went off,
  and `Focused(true)` when it came on. A first version counted the
  activity from the process importance at subscribe time; `88bfe52`
  counts it from its `onCreate` (see the departures entry).

Not finished:
- The full 10-minute screen-off check. The owner was using the phone
  (Termux, handlr): the screen was on from 18:30:44 to 18:40:01 and from
  18:43:53 to 18:51:31, so neither window reached 10 minutes. A third
  window started at 18:51:31 and was still open when this was written
  (lines 45 and 46 at 30 s). Rerun with the phone left alone, on the
  default setting and on "Unrestricted".

Not checked, needing the owner's hands (the phone is locked with a secure
lock, so the shade shows no buttons and adb cannot unlock it): the
wake-lock button (labels, " (wake lock held)", `dumpsys power` listing
`libmobile:foreground`, `WakeLock(bool)`), Ping (`Action("ping")`),
Exit, swiping the notification, swiping the app from Recents, Home and
return. Not run, for lack of time in this session: `--es cmd wake-on/off`,
Wi-Fi on and off (`svc wifi`), `dumpsys deviceidle force-idle`/`unforce`,
`POST_NOTIFICATIONS` revoked (`NotificationHidden`), and
`--es cmd start-later` (`StartNotAllowed`). With and without the battery
exemption needs the owner to change the setting. Background capture is out
of scope (the owner's change).

The phone was left as found: Wi-Fi off, not in Doze, permissions as before
(`POST_NOTIFICATIONS` granted to the example only), the example
force-stopped.

## 2026-10-23 21:27 EDT — Battery exemption and app sleeping (proposed)

Plan: `docs/design/20261023_02_BATTERY_EXEMPTION_PLAN.md` (Draft). On the
owner's request, relayed by the handlr session: a separate plan to let the
user exempt the app from battery optimization, and reach Samsung's app
sleeping lists, from inside the app. It proposes a feature `battery` of
its own, taking the unreleased battery calls out of the foreground service
plan's section 5, `BatteryState`, the settings pages, and
`SystemEvent::BatteryExemption`.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-23 21:59 EDT — Opening a link in another app (proposed)

Plan: `docs/design/20261023_03_OPEN_LINK_PLAN.md` (Draft). Requested by the handlr
session for repowiki links in its agent view: an outbound call that opens
an http or https URL in the browser. libmobile builds it for Android,
libdevice for the Mac, and libmorph wraps both as
`MorphContext::open_link`.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-23 22:02 EDT — Plans approved

The owner approved, on 2026-10-23 ("approve plans"), with the
recommended answers:
- `docs/design/20261023_02_BATTERY_EXEMPTION_PLAN.md`: a feature `battery`
  of its own, shipped with the foreground service in 0.2.3; the
  foreground service plan's section 5 moves to it (amendment there).
- `docs/design/20261023_03_OPEN_LINK_PLAN.md`: core `open_link`, http and
  https only.

## 2026-10-23 22:43 EDT — Battery exemption departures in steps 1 and 3

Plan: `docs/design/20261023_02_BATTERY_EXEMPTION_PLAN.md`.
- Step 1 (`e76d8f7`). `BatteryPlugin` adds
  `<queries><package android:name="com.samsung.android.lool" /></queries>`
  to the manifest. Without it Android 11+ hides Device Care from
  `resolveActivity`, so `open_vendor_battery` could never find Samsung's
  page. A candidate is started only if it resolves and is exported.
- Step 1. The pages and the dialog count the app as visible only at
  `IMPORTANCE_FOREGROUND` or `IMPORTANCE_VISIBLE`. The code moved from
  the foreground service (`importance > IMPORTANCE_VISIBLE`) let a
  hidden app with a running service (`IMPORTANCE_FOREGROUND_SERVICE`,
  125) through, and Android then drops the start without an error.
- Step 1. `BatteryState` has no public constructor; it is only returned.
- Step 3 (`6ea2f63`). The exemption is read again on `Focused(true)` as
  well as `Visible(true)`. The Allow/Deny dialog only pauses the
  activity, so on the S23 no `Visible(true)` came after Allow and
  `BatteryExemption(true)` was not sent, which step 3 expects. The event
  is still sent only when the value changed.

## 2026-10-23 22:43 EDT — Open link departures in step 1

Plan: `docs/design/20261023_03_OPEN_LINK_PLAN.md`.
- Step 1 (`3cdec74`). `check_link` takes and refuses exactly what
  libdevice's does (`src/link.rs`, 13d4787), at the coordinator's request,
  so that libmorph can test that the two agree. The host is the text after
  `://` up to the first `/`, `?` or `#`, after any `user@`, up to
  `:port`, or inside `[...]` for IPv6. Its test cases are copied too.
  `OpenLinkError` has `Display` and `std::error::Error`, as libdevice's
  does.
- Step 1. A call from another thread starts the link from the
  Application context with `FLAG_ACTIVITY_NEW_TASK`, not from the
  activity on its UI thread. Only a call made on the UI thread uses the
  activity. On the S23, waiting for the UI thread from `android_main` at
  launch (a `cmd open-link` intent) timed out after 2 s: the UI thread was
  itself waiting for `android_main` while the activity started. Posting
  without waiting could not report `NoHandler`. The API and the errors
  are as planned. The browser opens in its own task, as Chrome's and
  Samsung Internet's starts did anyway (`flg=0x10000000`).
- Step 1. Visibility is checked by importance, as for the battery pages
  (`IMPORTANCE_FOREGROUND` or `IMPORTANCE_VISIBLE`), because Android 10+
  drops a background start without an error. The plugin's `no-handler`
  and `platform` messages leave out the exception's text, which can hold
  the URL.

## 2026-10-23 22:43 EDT — Battery exemption on the S23 (step 3)

Plan: `docs/design/20261023_02_BATTERY_EXEMPTION_PLAN.md`, steps 2 and 3.
The `background` example (`a33edb5`, with `6ea2f63`) on the owner's
Galaxy S23 Ultra (One UI on Android 16), over adb on the tailnet; the
phone unlocked, on cellular with Wi-Fi off, the listener `nc -dlk 7999`
on the Mac's tailnet address. As found: not on the Doze allowlist,
`POST_NOTIFICATIONS` granted, not in Doze.

Passed:
- Step 2: it builds (the merged manifest has
  `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` and the Device Care
  `<queries>`), runs, and on the first resume logs
  `battery Ok(BatteryState { ignoring_optimizations: false,
  background_restricted: false, manufacturer: "samsung" })`, then
  `battery request: Ok(())`. The dialog opened:
  `topResumedActivity=… com.android.settings/.fuelgauge.RequestIgnoreBatteryOptimizations`,
  "Stop optimizing battery usage?" with Deny and Allow (`uiautomator dump`).
- The first `subscribe()` reported `BatteryExemption(false)`, and
  `current()` had `battery_exemption: Some(false)`.
- Deny (`input tap`): no event, not on the allowlist.
- Allow, from `--es cmd battery`: `dumpsys deviceidle whitelist` lists
  `user,dev.highbay.libmobile.example.background,10813`, and on return
  `libmobile: system BatteryExemption(true)`. With `e76d8f7` alone it
  did not come: back from the dialog there was only `Focused(true)`, no
  `Visible(true)` (fixed in `6ea2f63`, see the departures entry).
- `--es cmd battery` while exempt: `Ok(())` and no dialog (the example
  stayed the top activity).
- `whitelist -<package>`, Home and back: `Visible(true)`, then
  `BatteryExemption(false)`.
- `battery-settings`: `Ok(OptimizationList)`; Samsung maps the intent to
  `com.android.settings/.Settings$AppBatteryUsageActivity`.
  `app-details`: `Ok(AppDetails)`,
  `com.android.settings/.applications.InstalledAppDetails`.
  `vendor-battery`: `Ok(Vendor)`, the first candidate,
  `com.samsung.android.lool/com.samsung.android.sm.battery.ui.BatteryActivity`
  (in Device Care's own task). The list needs no correction on this phone.
- Doze, forced with the screen on (`dumpsys deviceidle force-idle`,
  `mState=IDLE`, the example hidden with its service, `curProcState=4`):
  - not exempt, 22:33:22 to 22:36:04: lines 5 to 9 arrived at 22:33:58,
    22:34:28, 22:34:59, 22:35:29 and 22:35:59, 30 s apart, as before Doze;
  - exempt (`whitelist +<package>`), 22:36:06 to 22:38:30: lines 10 to 13
    at 22:36:29, 22:37:00, 22:37:30 and 22:38:00.
  So with a foreground service, forced Doze stopped nothing either way;
  this check does not show what the exemption changes.

Not checked:
- Doze with the screen off and the CPU asleep, with and without the
  exemption: turning the screen off locks the phone, and the open link
  checks still needed it unlocked. Needs the owner to leave the phone
  alone with the screen off, once on each setting.
- `NotVisible` from a page call while hidden: the example has no command
  that opens a page from a thread later.
- Samsung's app sleeping lists ("Never sleeping apps" and the rest) were
  not opened or changed; the vendor page is Device Care's battery page,
  one tap from them.

Left as found: not on the Doze allowlist, not in Doze, Wi-Fi off,
`POST_NOTIFICATIONS` as it was, the example force-stopped.

## 2026-10-23 22:43 EDT — Open link on the S23 (step 2)

Plan: `docs/design/20261023_03_OPEN_LINK_PLAN.md`, step 2. The `wgpu`
example (`2781f63`, with `3cdec74`) on the same S23 Ultra, unlocked.
Chrome was the browser role holder; six other apps also take https links
(Samsung Internet, Firefox and others, `cmd package query-activities`).

Passed:
- `--es cmd open-link` at launch, a tap, and `open-link` while in front
  all opened Chrome:
  `START u0 {act=android.intent.action.VIEW dat=https://example.com/... flg=0x10000000 … cmp=com.android.chrome/…}`,
  `topResumedActivity=… com.android.chrome/org.chromium.chrome.browser.ChromeTabbedActivity`,
  `open link: Ok(())`.
- logcat shows `D/libmobile-wgpu: libmobile: open link https://example.com/a<redacted>`;
  no line from the example or libmobile has `secret`.
- `open-link-later`, then Home: `open link: Err(NotVisible)`, and nothing
  started.
- Chrome disabled (`pm disable-user --user 0 com.android.chrome`): the
  link opened in the next handler, Samsung Internet
  (`cmp=com.sec.android.app.sbrowser/.SBrowserLauncherActivity`).
  `NoHandler` was not seen: other apps take the link.

Failed, then fixed:
- With `3cdec74`'s first version (waiting for the UI thread),
  `cmd open-link` at launch gave
  `Err(Platform("platform: the UI thread did not answer"))` and opened
  nothing. Fixed before the commit; see the departures entry.

Found:
- `cmd open-link` sent to the example while it was hidden gave
  `Err(NotVisible)`: the intent is delivered before the activity is
  visible again. A link opened in answer to an intent that brings the app
  back may need to wait for `Resume`.
- Samsung Internet logs the whole URL itself
  (`W/NativePageHandler: current tab is null. url = https://example.com/a?k=secret`).
  That is the browser's log, not libmobile's.
- Disabling Chrome took the browser role from it
  (`RoleControllerServiceImpl: Removing package that no longer qualifies`)
  and gave it to Samsung Internet, which then showed its first-run
  `HelpIntroActivity`.

Restored: Chrome enabled, the browser role given back to Chrome
(`cmd role add-role-holder --user 0 android.app.role.BROWSER com.android.chrome`,
checked: `get-role-holders` gives `com.android.chrome`, and the next
link opened in Chrome), Samsung Internet force-stopped, the example
force-stopped. The owner may want to check that Samsung Internet's
first-run screens and Chrome's default-browser setting look as before.

## 2026-10-23 23:30 EDT — App storage directories (proposed)

Plan: `docs/design/20261023_04_APP_DIRECTORIES_PLAN.md` (Draft). On the owner's request, relayed by the
handlr session: "libmorph should provide a persistent storage location on
all platforms, with mkdir_all". libmobile gives Android's files and cache
directories, libdevice the desktop paths by app id, and libmorph creates
them before `init` as `MorphContext::storage_dir()` and `cache_dir()`.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-23 23:32 EDT — App storage approved

The owner approved the app storage plans in libmobile, libdevice and
libmorph ("approved plan and start"): `data_dir()` on every host with a
filesystem, `Option` kept for the web, a new `MorphApp::APP_ID`, and a
new `cache_dir()`. libmobile and libdevice are built first.

## 2026-10-23 23:36 EDT — App directories step 1 on the S23

Plan: `docs/design/20261023_04_APP_DIRECTORIES_PLAN.md`, step 1
(`ac0f60e` library, `ffad55b` example, `82a1d9c` README). Built with
`examples/build.sh wgpu`, installed on the owner's S23
(`timothys-s23-ultra:5555`) and started. The example calls
`dirs::files_dir()` and `cache_dir()` on `android_main` before `run`, and
again from a spawned thread.

Passed:
- `I libmobile-wgpu: … wgpu example: files_dir Some("/data/user/0/dev.highbay.libmobile.example.wgpu/files")`
- `I libmobile-wgpu: … wgpu example: cache_dir Some("/data/user/0/dev.highbay.libmobile.example.wgpu/cache")`
- `I libmobile-wgpu: … wgpu example: internal_data_path Some("/data/user/0/dev.highbay.libmobile.example.wgpu/files")`
- `I libmobile-wgpu: … wgpu example: files_dir == internal_data_path: true`
- From another thread (tid 23265, `android_main` is 23264), the same two
  paths: `wgpu example: from a thread: files_dir Some("…/files"), cache_dir Some("…/cache")`.
- No libmobile warning, no crash; the example went on to
  `wgpu: up 1080x2316 Rgba8Unorm` (Vulkan, Adreno 740).

`DirsPlugin` is a `MobileActivityPlugin` with no hooks, listed in
`codegen::PLUGINS` as a core plugin like `LinkPlugin`, so it is in every
build. The example was force-stopped afterwards. Step 2 (release) waits
for the owner.

## 2026-10-23 23:36 EDT — Departures and constructors approved

The owner approved them (2026-10-23: "approve, bump versions if needed and
release"):
- `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md`: the constructors
  `ServiceOptions::new`, `NotificationAction::new` and
  `NotificationContent::new`, and the other departures of entry 9b4ca69.
- `docs/design/20261023_02_BATTERY_EXEMPTION_PLAN.md`: re-reading the
  exemption on `Focused(true)` as well, and the visibility rule, Device
  Care `<queries>` entry (entry 9c2a646).
- `docs/design/20261023_03_OPEN_LINK_PLAN.md`: links opened from a thread
  other than the UI thread start from the Application context in a new
  task (entry 9c2a646). Apps answering an intent while hidden wait for
  `Resume` before `open_link`; that is documented, not changed.

## 2026-10-23 23:37 EDT — Released libmobile 0.2.3

On the owner's word ("approve, bump versions if needed and release"):
libmobile 0.2.3 (`2c50e9d`, tag `v0.2.3`) with the foreground service,
the battery exemption, system events, `open_link` and the app
directories. Open link and app directories are Implemented. The
foreground service (step 4) and the battery exemption (step 3) stay In
implementation until the owner's S23 checks pass.

## 2026-10-24 12:17 EDT — Memory pressure (approved)

Plan: `docs/design/20261024_01_TRIM_MEMORY_PLAN.md` (Draft, approved). Requested by handlr on the
owner's instruction, and approved by the owner ("approve them, the new
hook in stages"): libmorph's `on_low_memory` first, over libmobile's
existing `MobileEvent::LowMemory`; then libmobile's
`MobileEvent::TrimMemory(TrimLevel)` and libmorph's `on_trim_memory`.

## 2026-10-24 13:03 EDT — The device's vendor, make and model (proposed)

Plan: `docs/design/20261024_02_BUILD_INFO_PLAN.md` (Draft). On the owner's request,
relayed by the handlr session: "does not expose private identifiers just
vendor, make and model". libmobile reads `Build.MANUFACTURER`, `BRAND`
and `MODEL` only; libmorph wraps them as `MorphContext::hardware()`.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-24 13:06 EDT — Build info approved; 0.2.4 planned

Plans: `docs/design/20261024_02_BUILD_INFO_PLAN.md` and
`docs/design/20261024_01_TRIM_MEMORY_PLAN.md` (both approved). On the
owner's word ("approve, plan a 0.4.0 with what we've planned"), libmobile
0.2.4 carries `build_info()` and `MobileEvent::TrimMemory`, so libmorph
0.4.0 can wrap them with the foreground service, `open_link`, the app
directories and memory pressure.

## 2026-10-24 13:12 EDT — Trim memory and build info: implementation choices

Plans: `docs/design/20261024_01_TRIM_MEMORY_PLAN.md` and
`docs/design/20261024_02_BUILD_INFO_PLAN.md`, step 1 of each
(`0586bec` and `be395e2`). Small choices the plans leave open; no
public API or behaviour beyond the plans:
- Trim memory: a level below 5 has no lower known level, so it maps to
  `RunningModerate`, the lowest, and still arrives (the plan's reason
  for the rule). Above 80 is `Complete`. Host tests cover each known
  value, values between, below 5 and above 80.
- `TrimLevel` is in `libmobile::event`, next to `MobileEvent`, and
  re-exported as `libmobile::TrimLevel`. `SystemState` is unchanged:
  `SystemEvent::TrimMemory` is an event, and `current()` does not keep
  it. The level is published to system-event subscribers from the JNI
  callback, as the service events are, and queued for the main loop.
  Queued levels are dropped when `android_main` returns, like the other
  commands.
- `TrimMemoryPlugin` registers `ComponentCallbacks2` once per process,
  at the first activity's `onCreate`; its `onLowMemory` does nothing,
  since `MobileEvent::LowMemory` keeps coming from NativeActivity.
- Build info: `BuildInfoPlugin.info()` returns the three values as one
  `String[]` (manufacturer, brand, model), read through the Application
  like `DirsPlugin`. `android::build_info()` keeps the first answer in a
  `OnceLock`; a failed call is logged at warn and tried again next time.
  `BuildInfo` is also re-exported as `android::BuildInfo`.

## 2026-10-24 13:19 EDT — Build info step 1 on the S23

Plan: `docs/design/20261024_02_BUILD_INFO_PLAN.md`, step 1 (`0586bec`
library, `2df80ad` example, `ded93e9` README). Built with
`examples/build.sh wgpu`, installed on the owner's S23
(`timothys-s23-ultra:5555`, API 36) and started. The owner was using the
phone (Termux, then handlr, in front), so the check waited until it had
been idle and unlocked for over 2 minutes.

Passed:
- `I libmobile-wgpu: … wgpu example: build_info Some(BuildInfo { manufacturer: "samsung", brand: "samsung", model: "SM-S918U" })`
- `getprop ro.product.manufacturer`, `ro.product.brand` and
  `ro.product.model` give `samsung`, `samsung`, `SM-S918U`: the same.
- No libmobile warning, no crash; the example went on to
  `wgpu: up 1080x2316 Rgba8Unorm`. The generated registry lists
  `bridge.BuildInfoPlugin` and `bridge.TrimMemoryPlugin` with the other
  core bridges.

Step 2 (release) waits for the owner.

## 2026-10-24 13:19 EDT — Trim memory step 1 on the S23

Plan: `docs/design/20261024_01_TRIM_MEMORY_PLAN.md`, step 1 (`be395e2`
library, `60f34d3` example, `fe57842` README), same build and run as
the build info check.

Passed (each line is followed by the example's
`wgpu example: TrimMemory(<level>)` on `android_main`):
- With the app in front: `am send-trim-memory <package> RUNNING_CRITICAL`
  gave `libmobile: trim memory 15 (RunningCritical)`. API 36 still
  delivers a running level sent by `am`.
- Home: the system sent `trim memory 20 (UiHidden)` by itself.
- Hidden: `HIDDEN` gave `trim memory 20 (UiHidden)`; `BACKGROUND` gave
  `trim memory 40 (Background)`; `MODERATE` gave `60 (Moderate)`;
  `COMPLETE` gave `80 (Complete)`.
- Unknown raw levels on the device: `50` gave `trim memory 50
  (Background)`, `70` gave `trim memory 70 (Moderate)`: the nearest
  lower known level.

Refused by `am`, not by libmobile:
- `UI_HIDDEN`: `Error: Unknown level option: UI_HIDDEN`. `am` names
  that level `HIDDEN` (`am help`: `HIDDEN|RUNNING_MODERATE|BACKGROUND|
  RUNNING_LOW|MODERATE|RUNNING_CRITICAL|COMPLETE`); the plan's command
  should read `HIDDEN`.
- `BACKGROUND`, `MODERATE`, `COMPLETE` while the app was in front:
  `IllegalArgumentException: Unable to set a background trim level on a
  foreground process`.
- `RUNNING_LOW` and `RUNNING_MODERATE` after `RUNNING_CRITICAL`:
  `Unable to set a higher trim level than current level` (`am` only
  raises the process's level).

The example was force-stopped afterwards (no pid left). The launcher was
then in front; Termux, which the owner had in front, was not brought back.
Step 2 (release) waits for the owner.

## 2026-10-24 13:32 EDT — Released libmobile 0.2.4

On the owner's word ("Yes, go ahead with all three"): libmobile 0.2.4
(`27f3f74`, tag `v0.2.4`) with `build_info()` and
`MobileEvent::TrimMemory`, both Implemented. libmorph 0.4.1 wraps them.

## 2026-10-24 13:51 EDT — App icons (proposed)

Plan: `docs/design/20261024_03_APP_ICON_PLAN.md` (Draft). On the owner's
request, relayed by the handlr session: icons from PNGs, made into Android
resources automatically, with vector sources and desktop use later.
libmobile generates the resources and manifest attributes behind a
host-only `icons` feature; libmorph-build turns it on.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-24 13:55 EDT — App icons approved

Plan: `docs/design/20261024_03_APP_ICON_PLAN.md` (Draft, approved). The
owner approved the icon plans in libmobile and libmorph, with the
recommended answers. PNG describes the bitmap sources; the generated
files are whatever each platform takes.

## 2026-10-24 14:13 EDT — Alert notifications and taps (proposed)

Plan: `docs/design/20261024_04_NOTIFICATIONS_PLAN.md` (Draft). Requested by
the handlr session with the owner's "yes", and the owner's "updating the
ongoing notification should be supported": alert notifications on the
app's own channels, a tag naming what was tapped, and updating the ongoing
notification from any thread while suspended, as a checked guarantee.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-24 14:16 EDT — Notifications approved

Plan: `docs/design/20261024_04_NOTIFICATIONS_PLAN.md` (Draft, approved).
The owner approved the notification plans in libmobile and libmorph
("approve both"), with the recommended answers.

## 2026-10-24 14:29 EDT — App icons step 1 built; step 2 on the S23 partly checked

Plan: `docs/design/20261024_03_APP_ICON_PLAN.md` (now In implementation),
step 1 (`1ed44b3` library and README, `2acdfc6` example).

Small departure (step 1): the rasters (`icon_images`) are in a private
`icon` module, not `codegen`, because `build.rs` compiles
`src/codegen.rs` directly and has no `image` there.
`codegen::adaptive_icon_xml` is in `codegen` as planned. Both are
crate-private: the public API is only the `icons` feature, `gradle::Icon`
and `Project::icon`, as step 3 says. Generated icon files that a later
build no longer makes are removed from the generated project.

Step 1, passed:
- `cargo fmt --all -- --check`; host `cargo clippy --workspace
  --all-targets` with no features, `--features=icons` and
  `--all-features`; `cargo clippy --target aarch64-linux-android
  --workspace --all-targets` with no features and `--all-features`: no
  warnings. `cargo test --workspace` (and with `--features icons`),
  `cargo test -p libmobile --features icons` (100 lib tests) and
  `--all-features` (131): all pass.
- `cargo tree --target aarch64-linux-android -p libmobile-example-wgpu -e
  normal,build -i image`: `image` only under `[build-dependencies]`.
- `examples/build.sh wgpu` built the APK. `aapt dump badging`
  (build-tools 36.0.0):
  `application-icon-160`, `-240`, `-320`, `-480`, `-640` and
  `-65534:'res/mipmap-anydpi-v26/ic_launcher.xml'`;
  `application: label='libmobile wgpu' icon='res/mipmap-anydpi-v26/ic_launcher.xml'`.
  `aapt2 dump resources`: `color/ic_launcher_background`,
  `mipmap/ic_launcher` (0x7f020000), `_foreground`, `_monochrome`,
  `_round`.
- The generated xxxhdpi files, looked at over a checkerboard: the legacy
  icon is the disc over #20242C with rounded, transparent corners; the
  round one is the same in a circle; the foreground and the white
  monochrome layer sit in the centre of the transparent 432 px canvas.

Step 2 on the S23 (`timothys-s23-ultra:5555`, API 36):
- Installed (`adb install -r`: Success). `cmd package resolve-activity
  -a android.intent.action.MAIN -c android.intent.category.LAUNCHER`
  gives `nonLocalizedLabel=libmobile wgpu icon=0x7f020000`, the APK's
  `mipmap/ic_launcher`.
- Not checked: the launcher. The owner had Termux in front with the screen
  on from 14:10 to 14:29, so no screenshot was taken and the app was not
  started. The launcher icon under One UI's mask, themed icons and the app
  info page need the owner.
- The example was force-stopped afterwards (no pid).

## 2026-10-24 14:30 EDT — Released libmobile 0.2.5

On the owner's word: libmobile 0.2.5 (`411ba59`, tag `v0.2.5`) with the
`icons` feature. The icon plan stays In implementation until the owner
checks the launcher on the S23.

## 2026-10-24 15:34 EDT — The system's dark mode (proposed)

Plan: `docs/design/20261024_05_NIGHT_MODE_PLAN.md` (Draft). Requested by the handlr session with the
owner's "yes", for its Appearance setting's System option: libmobile reads
Android's night mode, and libmorph offers `dark_mode()` and
`on_dark_mode` on every host, with winit's theme on the desktop and the
web.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-24 15:38 EDT — Dark mode approved; 0.2.6 and 0.4.3 planned

Plan: `docs/design/20261024_05_NIGHT_MODE_PLAN.md` (Draft, approved), with the system bars. On the
owner's word ("approve, yes"), the notification and dark mode plans are
built together and released as libmobile 0.2.6 and libmorph 0.4.3.

## 2026-10-24 16:15 EDT — Text input (proposed)

Plan: `docs/design/20261024_06_TEXT_INPUT_OPTIONS_PLAN.md` (Draft). Requested by the handlr session with the
owner's "yes": the soft keyboard with options, the action key and
dismissal (libmobile), paste on the desktop (libdevice), and one text
input API and hook in libmorph on every host.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-24 16:18 EDT — Text input approved

Plan: `docs/design/20261024_06_TEXT_INPUT_OPTIONS_PLAN.md` (Draft, approved). The owner approved the text
input plans ("yes"), with the recommended answers. Released after the
notification and dark mode work.

## 2026-10-24 16:21 EDT — Notifications steps 1 and 2 built; step 3 on the S23 partly checked

Plan: `docs/design/20261024_04_NOTIFICATIONS_PLAN.md` (now In
implementation), step 1 (`6e83eef` library and README, `bf0c356` a
dead-code fix), step 2 (`d1676ad` the `background` example).

Small departures (step 1), none changing the planned API:
- `NotificationContent`, `NotificationAction`, `LockScreenVisibility` and
  `MAX_ACTIONS` moved into a private `notification` module, compiled under
  `foreground-service` or `notifications`, so alerts can use them without
  the service. `service` re-exports them as before, and `notify` (and
  `android::notify`) re-export them too; every existing path still works.
- A tag over 256 bytes is refused before Android is asked, as
  `ServiceError::Platform` and `NotifyError::Platform` with the message
  "the notification's tag is longer than 256 bytes": the plan names the
  limit but no error for it. `NotifyError::BadId` also covers an empty
  button id. Alert button ids may start with `libmobile.` (alerts have no
  built-in controls).
- Besides `libmobile.notification` and `libmobile.tag`, the tap intents
  carry `libmobile.kind` (`service` or `alert`), since an alert may have
  any id, and `libmobile.action` for an alert's button that opens the app.
  The service's notification's id extra is `libmobile.foreground`. A host
  test checks the names against the Kotlin sources.
- The service's body tap now carries `CLEAR_TOP | SINGLE_TOP`, so a
  running activity receives it through `onNewIntent` (before, it only
  brought the task forward, and no intent was delivered). A tap reaching a
  recreated activity (`savedInstanceState` set) is not delivered again.
- An alert's button that does not open the app goes to a new
  `notify.NotifyActionReceiver` (in the manifest, not exported), which loads
  the app's library if no activity has (`NativeLib.ensureLoaded(Context)`)
  and queues `NotifyEvent::Action` for the main loop. Buttons do not
  remove the alert; the app cancels it. Each alert's and button's
  PendingIntent is kept apart with `Intent.setIdentifier` (API 29).
- `bf0c356`: `jni_util::string_array` is compiled only with a feature that
  posts a notification. `6e83eef` gave a dead-code warning when libmobile
  was built for Android alone with no features; the workspace check did not
  show it, as the `background` example turns the features on.

Step 1, passed:
- `cargo fmt --all -- --check`; host `cargo clippy --workspace
  --all-targets` with no features and `--all-features`; `cargo clippy
  --target aarch64-linux-android --workspace --all-targets` with no
  features, `--features notifications`, `--features
  foreground-service,notifications,system-events` and `--all-features`,
  and `-p libmobile` alone: no warnings. `cargo test --workspace` (112
  lib tests) and `cargo test -p libmobile --all-features` (143): all pass.
- A generated project with `notifications` builds (`examples/build.sh
  background`). `aapt dump xmltree`: `POST_NOTIFICATIONS`, and
  `<receiver android:name="dev.highbay.libmobile.notify.NotifyActionReceiver"
  android:exported=false>`; `dexdump`: `notify/NotifyPlugin` and
  `notify/NotifyActionReceiver`.

Step 2: the example builds, installs (`adb install -r`: Success) and runs
on the S23 (API 36): the service started, and `--es cmd alert` posted.

Step 3 on the S23 (`timothys-s23-ultra:5555`), passed:
- The alert is on its own channel: `dumpsys notification --noredact`:
  `NotificationRecord(... pkg=dev.highbay.libmobile.example.background
  id=27757 tag=example importance=4 ... channel=alerts ... flags=AUTO_CANCEL
  actions=2`, `android.title=String (libmobile alert example)`,
  `android.text=String (alert number 1)`, buttons `"Ack" ->
  ... broadcastIntent` and `"Open" -> ... startActivity`, and
  `stats=... isNoisy=true`. The package's channels:
  `NotificationChannel{mId='alerts', mName=Alerts, mImportance=4, ...
  mSound=content://settings/system/notification_sound` and
  `NotificationChannel{mId='libmob...', mName=Running in the background,
  mImportance=2`. Whether the phone sounded was not heard.
- Updates from the network thread while the activity was stopped
  (`Visible(false)` from 15:58:26): `update 2 (tag update-2): Ok(())` at
  15:58:41 and `update 3 (tag update-3): Ok(())` at 15:59:11; the shade
  showed `libmobile background, update 1`, then `update 2`. The ongoing
  notification's flags: `ONGOING_EVENT|ONLY_ALERT_ONCE|NO_CLEAR|FOREGROUND_SERVICE`.
  After the service stopped, `update 4 (tag update-4): Err(NotRunning)`.

Not checked:
- Tapping (the alert's body and buttons, the ongoing notification's body),
  replacing and cancelling, the cold start, the screen-off updates, and
  `PermissionDenied`. Two taps meant for the app's notification group
  in the shade (15:58 to 15:59) landed elsewhere: the shade had closed or
  moved, and the owner appears to have been using the phone at the same
  time (Google's app came forward, every notification was cleared, the
  example's task was removed at 15:59:25, which stopped its service, and
  handlr came forward). From 16:00 to 16:20 Termux or handlr was in front
  with recent touches, so the screen was not taken again.
- The battery dialog the example opens was answered while the phone was
  in use (the example was exempt at 15:59:22); the exemption was removed
  again (`dumpsys deviceidle whitelist -dev.highbay.libmobile.example.background`:
  `Removed`). Night mode, the navigation mode and `POST_NOTIFICATIONS`
  (granted) were not changed. Both examples were force-stopped (no pid).

## 2026-10-24 16:21 EDT — Night mode step 1 built; the S23 not checked

Plan: `docs/design/20261024_05_NIGHT_MODE_PLAN.md` (now In
implementation), step 1 with the system bars amendment (`20f5083` library
and README, `45097f7` the `wgpu` example).

Small departures (step 1):
- Both calls are in a private `android::appearance` module, re-exported as
  `android::night_mode` and `android::set_system_bar_icons`.
- The contrast scrims are turned off and the bars' colours made transparent
  from the first `set_system_bar_icons` call on, not for every app at
  start, so an app that never calls it keeps the bars as before. The
  amendment can be read either way; the owner may prefer always.
- `WindowInsetsPlugin` keeps the latest icons and applies them again in
  `onWindowAttached` and `onResume` (each new window, and before
  `WindowCreated` reaches Rust), and on the UI thread of the current
  activity at each call. Before an activity exists the choice is only kept.

Step 1, passed:
- The same checks as the notifications entry above (fmt; host clippy with
  no features and `--all-features`; Android clippy with no features,
  `--features notifications`, `--features
  foreground-service,notifications,system-events`, `--all-features` and
  `-p libmobile`; `cargo test --workspace` and `-p libmobile
  --all-features`): no warnings, all pass.
- `examples/build.sh wgpu` builds (the Kotlin compiles); installed on the
  S23 (`adb install -r`: Success).

Not checked on the S23: `cmd uimode night yes`/`no` logging
`Some(true)`/`Some(false)` on `ConfigChanged`, and the bar icons
(`dumpsys window` appearance flags and screenshots, 3-button and gesture
navigation, the scrim). From 16:00 to 16:20 Termux or handlr was in front
with recent touches, and switching night mode or the navigation mode
changes what the owner sees. Night mode (`yes`) and the navigation mode
(`0`, 3-button) were read and left unchanged. The example was
force-stopped.

## 2026-10-24 16:22 EDT — Released libmobile 0.2.6

On the owner's word ("approve, yes"): libmobile 0.2.6 (`f7954ed`, tag
`v0.2.6`) with alert notifications, tap tags, night mode and the bar
icons. Both plans stay In implementation until their S23 checks pass.

## 2026-10-28 13:19 EDT — Camera capture and QR scanning (proposed)

Plan: `docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md` (Draft).
Requested by the owner through the flankr session: single-frame capture,
a QR mode with auto zoom, exposure for codes on screens and zoom for a
pinch, a Cargo feature per part, and the CAMERA permission asked for only
when the app uses the camera. libmorph's companion plan wraps it.

The README gains its `## Architectural decisions` table, which it did not
have, with a row for every plan in `docs/design/`.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-28 13:43 EDT — Media request: the system chooser with a camera entry (proposed)

Plan: `docs/design/20261028_02_MEDIA_REQUEST_PLAN.md` (Draft). Requested
by the owner through the flankr session: "im thinking of media-request as
open the media selector which has a camera option", then "you can plan
the media request in a new plan, we'll need it soon anyway". A
`media-request` feature beside `camera-intent` and the in-process
`camera`; libmorph's companion plan of the same name wraps it.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-28 15:13 EDT — camera capture and QR plan, steps 1-4: departures

Plan: docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md (with its
2026-10-28 14:46 EDT amendment). Steps 1-4 in `de66d72`'s successor tagged
`v0.3.0`. Not yet run on a phone; linked for aarch64 (NDK 28.1, API 29) and
packaged with Gradle in a scratch app.

1. **Preview frames** are `latest_preview(SessionId) ->
   Option<Arc<PreviewFrame>>` with I420 planes for the wgpu viewfinder, not
   the body's Gray8/Rgba8 `Frame`; with `upright: false` the planes are
   unrotated and `quarter_turns` is left to the shader.
2. **Modules** are `src/camera*` and `src/android/camera/` (the body's
   `camera_device`); the gate's pure logic is `src/camera/gate.rs`.
3. **Kotlin:** `CameraPlugin.displayInfo(activity) -> [rotation, width,
   height]` instead of `displayRotation` (the display's aspect picks the
   analysis size, 5.2).
4. **Raw `ndk-sys` bindings** rather than `ndk/media`, so image-reader
   listeners carry an integer context, not a boxed closure; one
   module-level `#![allow(unsafe_code)]` in `src/android/camera/ndk.rs`.
5. **Captures** are served one at a time, oldest first; a Gray8/Rgba8
   capture from a running preview is scaled down by a whole factor; a zoom
   set before `Opened` is applied on opening; `Jpeg` frames report the
   `AImage` size even with `JPEG_ORIENTATION` set (risk in section 10).
6. **A camera event in flight** when the activity is destroyed could reach
   the next `android_main` run (minor).
7. **The README** (step 7) is not yet updated for the rename; `src/gradle.rs`
   docs still say `features = ["camera"]`, now the in-process camera.

## 2026-10-28 15:34 EDT — camera capture and QR plan, step 5: departures

Plan: docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md. Step 5 in the
commit tagged `v0.3.1`. Not yet run on a phone.

1. rqrr 0.11 also brings `lru` 0.18 (with `hashbrown`, `foldhash`).
2. Constants beyond section 11: `QR_ZOOM_MIN_STEP` 1.1, `QR_SAT_LEVEL` 245,
   `QR_RETRY_MODULE_PX` 8, `QR_FINE_ZOOM_MIN` 1.02, `QR_FINE_AIM` 1.05 (the
   fine finish lands at 4.0-4.2 px per module on API 30+; API 29 keeps the
   coarse steps).
3. `k_fit` is worked out per axis; the code still stays within 90%.
4. `QR_DECODE_BUDGET_MS` is only logged; the analysis stream is not shrunk
   to 960x540 automatically.
5. The AF trigger is a CANCEL+START burst; loss sends a CANCEL.
6. Each ladder rung re-meters on the code's current box; held windows at
   the floor last `QR_AE_SETTLE_MS`; loss resets only a ladder a code
   started, to the mode's start; AE's early settle needs AE to leave and
   return to CONVERGED/LOCKED.
7. Codes are reported as soon as read; in `Continuous` every distinct
   payload in a frame is reported.
8. `zoom_by` during auto zoom multiplies the ratio shown (user x auto),
   then resets auto (visible to the app).
9. The example (step 6) and the README (step 7) are not done yet.

## 2026-10-28 23:42 EDT — Reading the clipboard's text (approved)

Plan: `docs/design/20261028_03_CLIPBOARD_PLAN.md` (Draft). Requested
through the flankr session for its bottom bar plan's Paste text: a
`clipboard` feature with `android::clipboard::read_text` and `has_text`,
read only, with Android 10's focus rule and Android 12's toast documented.
Approved by the owner ("plan those in appropriate repos with subagent,
then impl"); libmorph's plan of the same name wraps it. For libmobile
0.3.2.

## 2026-10-28 23:52 EDT — clipboard plan, steps 1 and 2: departures

Plan: docs/design/20261028_03_CLIPBOARD_PLAN.md. Built on the branch
`wt-clipboard`. Not yet run on a phone.

1. Steps 1 and 2 are built together (0.3.2, the README section and the
   `VERSIONS.md` entry), on the owner's approval to plan and implement;
   step 1's S23 check is still open.
2. The Kotlin doc comments do not spell the MIME pattern as `text/*`: in
   Kotlin `/*` opens a nested comment inside a KDoc, and the file would
   not compile.
3. `examples/build.sh wgpu` builds; `dexdump` shows
   `clipboard/ClipboardPlugin` with `readText` and `hasText` as public
   static methods of the signatures the Rust side calls.

## 2026-10-28 23:59 EDT — Share and view: Open in…, Share, Share → the app, and image decoding (proposed)

Plan: `docs/design/20261028_04_SHARE_AND_VIEW_PLAN.md` (Draft). Requested
by the owner through the flankr session: "plan the libmobile
share-and-view plan", the dependency named in flankr's binary files plan
(10.6, and its 21:29 EDT amendment, item 6). Three features: `share-out`,
`share-target` and `image-codec`; libmorph's later plan of the same name
wraps them. For the next libmobile patch after 0.3.2.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-29 00:23 EDT — share and view plan, step 1 (image-codec) and its release: departures

Plan: docs/design/20261028_04_SHARE_AND_VIEW_PLAN.md (its approval
amendment: image-codec only). Built as 0.3.3 (tag `v0.3.3`). Not yet run on
a phone; step 1's S23 checks are open. share-out and share-target are not
started.

1. Step 1 and the part of step 5 that covers image-codec (README, VERSIONS,
   0.3.3) are built together; the rest of step 5 waits with steps 2-4. The
   README's `--es cmd image-codec` line is in the release commit, its code in
   the example's commit after it.
2. An unknown format reaches Kotlin as `DecodeException.SOURCE_MALFORMED_DATA`
   with Skia's "unimplemented" message (there is no code of its own); the
   plugin maps that message to `unsupported`, other malformed data to
   `malformed`. To be confirmed on the S23 with a text file.
3. Padded bitmap rows are packed in place in the output `Vec` (Rust copies
   `rowBytes * height` and truncates), not through a separate scratch buffer.
4. `probe` answers `[IntArray(width, height, orientation), mime]` or
   `[null, error]`; `encode`'s format is 0 (JPEG) or 1 (PNG).
   `IMAGE_MAX_PIXELS` is public; `ImageError::from_message` is crate-private,
   as in the other modules.
5. `examples/build.sh wgpu` builds; `dexdump` shows `image/ImageCodecPlugin`
   with `decode`, `copyOut`, `probe` and `encode` as public static methods
   of the signatures the Rust side calls.

## 2026-10-29 02:11 EDT — media request plan, steps 1-5 and 7 and its release: departures

Plan: docs/design/20261028_02_MEDIA_REQUEST_PLAN.md (approved 2026-10-29
01:53 EDT). Built as 0.3.4 (tag `v0.3.4`) on the branch `wt-next`. Not
yet run on a phone; every S23 check is open.

1. Steps 1 to 5 and step 7 (README) are built together with the release,
   in one commit. Step 6's own example (`examples/mediarequest`) is not
   built: `examples/wgpu` gains `--es cmd media-pick`, `media-multi`,
   `media-camera`, `media-video`, `media-photo-picker` and `media-small`
   instead, in the example's own commit, as for `clipboard` and
   `image-codec`. Step 1's Gradle check holds on that APK: its manifest has
   the provider with the authority
   `dev.highbay.libmobile.example.wgpu.libmobile.media` and both
   `<queries>`.
2. The core gate (4.3) is in two parts: the platform-free table in
   `src/permission_gate.rs` (host-tested) and the Android side in
   `src/android/permission_gate.rs` (boxed waiters, run on the main loop
   after the table's lock is released). The camera keeps its own queue of
   waiting calls (`src/camera/gate.rs`); only the routing of its request
   (the `GATE_REQUEST` slot and `camera::offer_permission`) moved to the
   core gate. `Gate::in_flight` is no longer test-only. The table is
   cleared at the end of each run.
   For the camera plan (docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md,
   3.2, frozen) this is a departure: the CAMERA answer is routed by the core
   gate, not by the camera's own `offer_permission`; behaviour is
   unchanged. That plan's amendment recording it waits for the owner.
3. Rust makes every decision of 2 and 4.2 (`media::spec`: the screen, the
   types, the limits, the camera bits); the plugin only applies them. Its
   `request` takes `(Activity, id, int[] {photoPicker, maxItems, delivery,
   camera bits, cameraLeftOut}, maxBytes, type, mimes, title)`.
4. `nativeMediaResult` also carries `picker` and `delivery` (Rust has no
   request after a process restart): `(id, restored, error, picker,
   delivery, cameraLeftOut, truncated, sources[], uris[], mimes[],
   names[], sizes[], paths[], itemErrors[], exif[])`.
5. The pending record also holds `picker` and `camera_left_out`. It is
   read and deleted on the UI thread in `onActivityResult`, so a request
   made before the copy ends keeps its own. The Kotlin parser's rules are
   mirrored in Rust (`media::parse_pending`) for step 5's host test, as
   `file_name_ok` mirrors the provider's check; on the phone only Kotlin
   reads it.
6. 4.4 step 3 is narrowed: a returned URI is `MediaSource::Camera` only
   when it is the only one, no camera file was written, a video entry was
   offered and its MIME type is `video/*`. As written, any gallery pick
   would be `Camera` whenever a video entry was offered.
7. A camera item over `max_bytes` is `TooLarge` (its file deleted), and
   camera items count toward `max_items`.
8. "Busy" is held in Rust from `request_media` to its answer, across runs,
   and in Kotlin while the chooser is up; Kotlin's `busy` maps to `Busy`.
   At the end of a run, a request still waiting at the CAMERA gate is
   dropped with no answer (`PermissionPlugin` drops its queue with the
   activity).
9. Additions beyond 5: `MediaRequestId::id()` (as `PermissionRequest::id`),
   the constants are public (`MEDIA_CACHE_MAX_AGE` as a `Duration`, and
   `MEDIA_DIR`), `MediaError` has `Display` and `Error`;
   `MediaKind::Mime(vec![])` is `Any` and a `max_bytes` of 0 is taken as 1.
   `MediaRequest` is `#[non_exhaustive]`, so other crates set its fields on
   `MediaRequest::default()`.
10. `getPickImagesMaxLimit` is called in a `try`; if it is missing the limit
    is `max_items`.
11. `examples/build.sh wgpu` builds; `dexdump` shows
    `media/MediaRequestPlugin` with `request`, `declares` and
    `photoPickerAvailable` as public static methods and the native
    `nativeMediaResult` of the signatures the Rust side uses, and
    `media/MediaFileProvider`.

## 2026-10-29 17:31 EDT — Writing text to the clipboard (proposed)

Plan: `docs/design/20261029_01_CLIPBOARD_WRITE_PLAN.md` (Draft). Requested
through the RoundTwo session for Copy buttons on its mock interview
results; the owner chose to "Plan it in the libraries: write a plan in
libmobile for writing the clipboard (Android's ClipboardManager) [...]
each under its own rules and version". The existing `clipboard` feature
gains `android::clipboard::write_text(&AndroidApp, &str) -> Result<Copied,
ClipboardError>` through `setPrimaryClip(ClipData.newPlainText(...))`;
`Copied::system_notice` is true from Android 13, where the system confirms
the copy itself. The read plan (`20261028_03`) is frozen and not edited.
libmorph's plan of the same name wraps it. For libmobile 0.3.5, or the
next free patch.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-29 17:38 EDT — Clipboard write: the S23 check (step 3)

Plan: `docs/design/20261029_01_CLIPBOARD_WRITE_PLAN.md`, step 3. On the
owner's Samsung S23 Ultra (SM-S918U, Android 16, API 36, One UI), over
adb, with the example from step 2 installed and brought to the front by
`adb shell am start` (the phone was awake and unlocked; nothing on it was
touched), the plan's script exits 0. The log has
`clipboard write_text Ok(Copied { system_notice: true })`,
`clipboard has_text Ok(true)` and `clipboard read_text Ok(Some(29
bytes))`, and the whole `adb logcat -d` (about 2,350 lines) never contains
`libmobile-clipboard-check-29Q`.

What the S23's confirmation is, from the system log: One UI does not
draw AOSP's clipboard overlay. Its SystemUI shows a plain toast
(`SemClipboardToastController: Copy toast is shown`, from
`com.android.systemui.clipboardoverlay.ClipboardListener.showCopyToast`)
once, right after the write, and logs that the clip's label (the app's
name) is set. No toast is shown for the read that follows (it reads the
example's own clip), and Samsung's clipboard service logs no "pasted"
notice. So `system_notice: true` holds on One UI too: the system confirms
the copy itself.

Not verified, left for the owner to look at (they need the screen): the
toast's wording on screen, and pasting in another app to see
`libmobile-clipboard-check-29Q`. The plan's other Done when items hold.

No departures from the plan in steps 1 and 2; its open questions took
the body's defaults on the owner's approval (the plan's amendment).


## 2026-11-03 17:42 EST — text input options plan, step 1 and its release: departures

Plan `docs/design/20261024_06_TEXT_INPUT_OPTIONS_PLAN.md`, started on the
owner's word of 2026-11-03 for flankr's terminal view, where the
keyboard's check key only hid the keyboard and nothing reached the app.
Built in `8854118` (the crate) and `1f774da` (the `wgpu` example),
released as 0.4.0 in `9d22b31`.

Departures from the plan, small ones needed to make it work:
- **Step 1, the action key keeps the keyboard up.** The listener handles
  every action it reports (returns `true`), so Done no longer closes the
  keyboard as Android's default does; the app hides it if it wants to.
  Otherwise a Done would also look like a dismissal, and a terminal's
  Enter would close the keyboard. The plan does not say either way.
- **Step 1, never the full-screen editor.** Every option set adds
  `IME_FLAG_NO_EXTRACT_UI`: the field is invisible, so a landscape
  keyboard's extract editor would show an empty box over the app.
- **Step 1, `TextAction::None` on one line** is `IME_ACTION_NONE` with
  `IME_FLAG_NO_ENTER_ACTION`, so the key shows Enter (↵); Enter arrives
  as a key event (`IME_NULL`, down and up) and is reported once, on the
  down, as `TextAction(None)`, as the plan's "single-line fields always
  report it" says. A hardware keyboard's Enter takes the same path.
- **Step 1, the dismissal** is watched in Rust on the main loop, from the
  inset reports libmobile already pumps (the newest per tick), and is
  delivered right after the `Insets` event that shows it.
- **Step 2, the version.** The plan said "Additive"; the release is 0.4.0
  (Rule 4): `set_text_input` now uses the default options, so its Done
  key keeps the keyboard up, the field asks for autocorrect, and the
  full-screen editor is gone, which callers can observe. The types and
  `MobileEvent`'s two variants are additive (`MobileEvent` is
  `#[non_exhaustive]`). libmorph and libmorph-build take it as a minor
  version under Rule 5.

Not done: the visible-password input variation, which some keyboards
(Samsung's among them) need before they stop suggesting words. It is not
in the plan; if the S23 still suggests with `autocorrect: false`, it is a
proposal for the owner (an option, not forced).

Checks, passed: `cargo fmt --all -- --check`; `cargo clippy -p libmobile
--all-targets` (host) and `cargo clippy --target aarch64-linux-android
-p libmobile --all-targets` and `-p libmobile-example-wgpu`: no
warnings; `cargo test -p libmobile`: 104 lib tests (9 new) and 8 more,
all pass. The Kotlin compiles: `gradle compileDebugKotlin` in the
example's generated project (debug, no APK), and `javap` shows
`setActive(Landroid/app/Activity;ZLjava/lang/String;IIZI)V` and
`nativeTextAction(I)V` as the Rust side calls and exports them.

Open: step 1's **Done when** on the owner's S23 (each kind's keyboard,
Done and Send logged, Back as `TextInputDismissed`, newlines on many
lines, no suggestions without autocorrect). The plan stays
`In implementation` until then.

## 2026-11-16 — camera QR terminal-gap normalization amendment

Plan: `docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md` (immutable
after its implementation-start amendment).

The camera QR implementation adds a private host-testable normalization pass
for terminal-style blank horizontal gaps before `rqrr`. It derives a dark
luma threshold from the frame, then fills only bounded short horizontal
gaps whose dark runs on both sides overlap in the horizontal axis. It keeps
the original frame as the decode fallback, so dimensions, coordinates, luma
and exposure sampling, auto zoom, deduplication, worker freshness and payload
 
redaction remain unchanged. No camera events or public API are changed.

## 2026-11-16 13:34 EST — Support Mac terminal line spacing in QR frames

Plan: `docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md`, camera QR
terminal-gap normalization amendment. The owner's Mac screenshot shows the
terminal font's blank inter-line spacing is seven to eight frame rows at the
captured scale, so the existing two-row repair never reaches `rqrr`. The
normalization bound will cover that observed spacing while retaining the
overlap and contrast guards; the original frame remains the fallback.

## 2026-11-16 13:48 EST — Make wider terminal QR repair opt-in

Plan: `docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md`, camera QR
terminal-gap normalization amendment. The wider eight-row repair is now
controlled by `QrOptions::terminal_qr_compatibility`, whose default is
`false`; the standard short-gap repair remains unchanged. The companion
opts in because its pairing QR is rendered by a terminal.

## 2026-11-16 15:17 EST — Fix the camera QR feature build

The `camera-qr` feature now includes the contrast threshold constant used by
its QR normalizer. The QR API and runtime behavior are unchanged.

## 2026-11-19 18:18 EST — All files access and media scans, planned

Plan: [All files access, the shared storage root, and telling MediaStore about changed files](docs/design/20261119_01_ALL_FILES_ACCESS_PLAN.md) (Draft).

Planned new work, requested by ShotToss (`dev.tmzt.shottoss`) on the owner's instruction that generic JNI such as access checks belongs in libmobile and libmorph: features `all-files-access` and `media-scan`, and `Project::all_files_access()`, for 0.5.3. No code until the owner approves the plan.

## 2026-11-19 18:25 EST — Disk space and disk pressure, planned

Plan: [Free space, the cache quota, and disk pressure reported when it changes](docs/design/20261119_02_DISK_SPACE_PLAN.md) (Draft).

Planned new work, requested by ShotToss (`dev.tmzt.shottoss`) after the owner said disk and memory pressure might be valuable as libmorph/libmobile plans: a `disk-space` feature with a graded `DiskPressure` delivered as `MobileEvent::DiskPressure` from a slow Kotlin timer while resumed. No code until the owner approves the plan.

## 2026-11-19 19:42 EST — All files access, media scans and disk space built; 0.5.3 and 0.5.4

Plans: [All files access, the shared storage root, and telling MediaStore about changed files](docs/design/20261119_01_ALL_FILES_ACCESS_PLAN.md)
and [Free space, the cache quota, and disk pressure reported when it changes](docs/design/20261119_02_DISK_SPACE_PLAN.md),
both approved by the owner on 2026-11-19 ("approve and build") and now
`In implementation`. Released as 0.5.3 (tag `v0.5.3`) and 0.5.4 (tag
`v0.5.4`).

Small departures needed to make the plans work (Rule 1.7):

- **Plan 20261119_01, step 1, the `tools:` attribute.** The manifest
  writer (`codegen::GradleProject::render`) puts `tools:ignore="ScopedStorage"`
  on the `MANAGE_EXTERNAL_STORAGE` element, and `xmlns:tools` on
  `<manifest>`, whenever that permission is in the app's list, rather than
  through a new field: `GradleProject` is an exhaustive public struct, and
  a new field would not be additive. The constant is
  `codegen::MANAGE_EXTERNAL_STORAGE`.
- **Plan 20261119_01, step 1, lint.** `AllFilesAccessPlugin.state` repeats
  the API 30 check inline, because lint's `NewApi` check does not follow
  it into the helper (commit `5a9a2c2`, after the 0.5.3 tag; in 0.5.4).
  With that, lint reports nothing for the three new plugins, and no
  `ScopedStorage` warning. `gradle lintDebug` on the wgpu example still
  fails on one **pre-existing** error outside these plans:
  `media/MediaRequestPlugin.kt:178`, `MediaStore.getPickImagesMaxLimit`
  needs R Extensions 2 (`NewApi`). `examples/build.sh` itself runs
  `assembleDebug` only, so "builds with lint passing" was checked with a
  separate `gradle lintDebug`.
- **Plan 20261119_02, step 1, the JNI symbol.** The plan names
  `Java_dev_highbay_libmobile_disk_space_DiskSpacePlugin_nativeDiskCheck`;
  JNI mangles the package's `_` as `_1`, so the export is
  `Java_dev_highbay_libmobile_disk_1space_DiskSpacePlugin_nativeDiskCheck`
  (seen in the example's `.so` with `llvm-nm -D`).
- **Plan 20261119_02, step 1, `watch`.** It reads the path once with
  `statvfs` before starting the timer, and answers `DiskSpaceError::Path`
  (watching nothing) if that fails; with `None` and no files directory,
  `Platform`. The first reading is taken at once only while the activity
  is resumed; otherwise at the next resume. The 1 s floor is
  `disk_space::watch_interval_ms` (crate-private, host-tested).

Checked: `cargo fmt --all -- --check`; `cargo clippy --all-targets` on
the host (workspace, and `--all-features`) and for
`aarch64-linux-android` (workspace with no features, with each new
feature, `--all-features`, and `-p libmobile` alone with no features and
each new feature): no new warnings (the one warning, `normalized` never
used in `src/camera/qr/scan.rs`, is there before these changes, under
`--all-features` on Android). `cargo test --workspace` and
`cargo test -p libmobile --all-features` (263 lib tests) pass.
`examples/build.sh wgpu` builds; `dexdump` shows `AllFilesAccessPlugin`,
`MediaScanPlugin` and `DiskSpacePlugin`; the generated manifest has the
permission once with `tools:ignore`. On the S23: after `install -r`
(app op `MANAGE_EXTERNAL_STORAGE` at its default), `files-access` logs
`Ok(Missing)` and `Ok("/storage/emulated/0")`, on launch, on resume and
on the command; `files-access-open` answered `Err(NotVisible)`, correctly:
the phone was dozing on its secure lock screen.

Open, for the owner (the phone must be unlocked): plan 01's
`files-access-open` to the app's own page and `App`, `Granted` after the
switch and Back, the `media-scan` of a photo removed with `adb shell rm`
leaving Google Photos, and the `NotDeclared` build
(`LIBMOBILE_WGPU_NO_ALL_FILES=1`); plan 02's `disk-space` against
`adb shell df /data` and the `disk-watch` timing. libmorph has not been
built against 0.5.3 or 0.5.4: the Mac's disk was below the 3 GB floor
the coordinator set. Both plans stay `In implementation` until then.

## 2026-11-20 01:46 EST — Plugins contributed by the app itself, planned

Plan: [Plugins contributed by the app itself](docs/design/20261120_01_APP_PLUGINS_PLAN.md) (Draft).

Planned new work on the owner's instruction of 2026-11-20 ("add app plugin
registration to libmobile"): `gradle::AppPlugin` and `Project::plugin`, so
an app's build.rs registers its own `MobileActivityPlugin` objects, written
to a `GeneratedAppPlugins` object in the generated Gradle project and
dispatched after libmobile's own. The history was searched for an earlier
app-plugin design that was dropped; there is none (the plan's section 2).
The owner's request is the instruction to build it; additive, for 0.5.5.

## 2026-11-20 01:55 EST — App plugins built; 0.5.5

Plan: [Plugins contributed by the app itself](docs/design/20261120_01_APP_PLUGINS_PLAN.md),
`In implementation` since `ae80548`. Steps 1 to 4 are built and
released as 0.5.5 (tag `v0.5.5`): `ae80548` step 1 (codegen, the
default list, the dispatch), `60ddcee` step 2 (`gradle::AppPlugin`,
`Project::plugin`), `75f3b9d` step 3 (the wgpu example's
`ResumeLogPlugin`), `fb5aaab` step 4 (README, 0.5.5). No departures
from the plan.

Checked: `cargo fmt --all -- --check`; `cargo clippy --workspace
--all-targets` and `-p libmobile --all-targets --all-features` on the
host, and for `aarch64-linux-android` the workspace with no features and
`-p libmobile --all-features`: no new warnings (the one warning,
`normalized` never used in `src/camera/qr/scan.rs`, is the
pre-existing one under `--all-features` on Android). `cargo test
--workspace` (190 lib tests) and `cargo test -p libmobile
--all-features` (281) pass. `examples/build.sh wgpu` builds with the
app plugin: `dexdump` shows `ResumeLogPlugin` and
`GeneratedAppPlugins` listing it, and `llvm-nm -D` the native export
(evidence: `out/app-plugins/LOG.md`). `examples/build.sh bitmap`, with
no app plugin, builds unchanged against the default list.

libmorph and libmorph-build build and pass their checks against 0.5.5
through a `--config` patch to this checkout; their pin waits for 0.5.5
to be on GitHub (step 5). Open: the `ResumeLogPlugin` log lines on a
device.

## 2026-12-05 19:44 EST — The key store on libkeychain

Plan: libkeychain's extraction plan (`github.com/flankrapp/libkeychain`,
`docs/design/20261205_01_LIBKEYCHAIN_EXTRACTION_PLAN.md`, step 7 and
decision 6), approved by the owner. The key-store engine moves to
libkeychain 0.1.1 (tag `v0.1.1`), the one copy shared with libdevice and
libhardline; Android's Keystore implementation stays here. libmobile
keeps its API: `key_store` re-exports the engine and keeps its `&Vault`
functions, and the Android `Vault` implements libkeychain's `Backend`.
Stored keys read unchanged. `ENGINE_SOURCE` is libkeychain's, the same
constant as libdevice 0.1.5's, so libmorph's engine check passes when
it takes both.

Small choices within that plan, no interface change:

- The engine tests build and read envelopes with two private test
  helpers, since the engine's own are private to libkeychain; the test
  bodies are unchanged.
- `Vault`'s `supported_flags`, `get`, `put` and `delete` are now public,
  as libkeychain's `Backend` trait.
- `test-vault` turns on libkeychain's `memory` feature, so the test-only
  memory vault is libkeychain's `MemoryBackend`; normal builds take
  libkeychain with no features.
- libkeychain is pinned by tag `v0.1.1`, as libdevice and libhardline
  pin it.

## 2026-12-05 20:38 EST — Inverted QR codes in the camera scanner

Plan: `docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md` (In
implementation, unchanged), a fix within its QR scanning. flankr's owner
reported that `flankr pair`'s terminal QR does not scan on a dark-themed
terminal: drawn in the terminal's foreground, it comes out light on dark,
and rqrr 0.11 (quirc) finds only dark-on-light codes. flankr now draws it
in colours of its own; this makes the scanner read such codes as well.

- `analyse` (`src/camera/qr/scan.rs`) scans the frame as before (gap
  repaired, then as it is). When that finds no grid at all, it scans the
  inverted frame (255 − each value) the same way. A code found but not
  decoded is not inverted, so the "found but not decoded" target is
  unchanged, and a frame with a code costs nothing more; a frame with none
  costs at most twice the scans.
- The 2 × 2 retry halves the frame the code was found in, inverted or not.
  The luma statistics stay those of the frame as delivered.
- Host tests: an inverted rendered code reads on the second pass with the
  same geometry and luma; a normal one reads on the first pass with no
  inverted scan; a found-but-unread code is not inverted; a blank frame is
  scanned twice, no more.
- 0.5.7, a patch. It reaches flankr's app only when the app takes a
  libmorph that uses it; libmorph 0.9.2 still has libmobile 0.5.2.

Checked: `cargo fmt --all -- --check`; `cargo clippy --workspace
--all-targets`, with and without `--all-features`, and `-p libmobile
--all-targets --features camera-qr` on the host: no warnings;
`cargo clippy` and `cargo build` for `aarch64-linux-android` with `-p
libmobile --features camera-qr` (and `--all-targets`): the one warning,
`normalized` never used, is the pre-existing one. `cargo test
--workspace` (190 lib tests) and `cargo test -p libmobile
--all-features` (283) pass.

## 2026-12-06 15:51 EST — The pointer icon, and keys from a hardware keyboard; 0.5.8

For libmorph's large screens plan
(`docs/design/20261206_01_LARGE_SCREENS_AND_WINDOWS_PLAN.md` in
libmorph, approved by the owner on 2026-12-06), decision 3:
`android::pointer::set_pointer_icon`, which sets
`View.setPointerIcon` on the activity's decor view. The native content
view under the pointer has no icon of its own, so the decor view's is
the one Android resolves.

Also a fix found while testing decision 2 on a Galaxy Tab S9+. With a
hardware key (`adb shell input keyevent`), Android left touch mode and
gave focus to the first focusable view: the text input's invisible
`EditText`. Letters then went into the field and reached the app as
`TextChanged`, not as key events, even with no text input active. The
field is now focusable only between `setActive(true)` and
`setActive(false)`. Checked on the tablet with libmorph's `desktop`
example: A, Z and Shift+A arrive as keys, and the arrows, Return, Tab,
Backspace and Delete as before.

Checked: `cargo fmt --all -- --check`; `cargo clippy --workspace
--all-targets` on the host, and `-p libmobile --all-targets` for
`aarch64-linux-android`: no warnings; `cargo test --workspace` passes.

## 2026-12-06 18:02 EST — The QR reader on libtextcode 0.1.0; 0.5.9

Plan: libtextcode's `docs/design/20261205_01_QR_READER_EXTRACTION_PLAN.md`
(In implementation), decision 9 and step 8, which moves libmobile's QR
reader into libtextcode and puts libmobile on it. libmobile's own camera
plan, `docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md` (In
implementation, frozen, unchanged), covers the scanner; this records the
move against it, as decision 9 says.

- `src/camera/qr/scan.rs` is an adapter over libtextcode 0.1.0 (git, tag
  `v0.1.0`, default features only, no `draw`), behind `camera-qr`, which
  now turns on `dep:libtextcode` in place of `dep:rqrr`. The code that
  moved is gone from libmobile: the rqrr decoder, the gap repair and its
  constants, the inverted and halved frames, `Detection`, the decoder
  trait, `Measure`, `Read` and the pass order of `analyse`.
- What stays (decision 3): `GreyFrame`, now the Y plane's rows with its
  row stride, copied once to cross to the QR thread (in place of packing
  each row) and read there as a `libtextcode::Luma` with no further copy;
  a plane short of its rows is packed as before. `Scan`, with the
  controller's own `Target` (libtextcode's is `#[non_exhaustive]`), the
  codes as libtextcode's `Code`, and `Luma`, the screen test's statistics
  through `LumaStats::of(frame, area, QR_SAT_LEVEL)` with `overexposed`.
  `turn_point`, `FracBox`, `CENTRE` and everything in `control.rs`, `Dedup`
  and the QR thread are unchanged.
- `options(terminal_qr_compatibility)`: `GapRepair::Terminal` when it is
  on, `GapRepair::Standard` when off; the inverted pass on; the 2 × 2
  retry from `QR_RETRY_MODULE_PX` (8.0, libtextcode's default too); and
  the straightener on in every mode. A code read is logged with the pass
  that read it, never its payload.
- Tests: the scan tests run through the adapter. Those that recorded the
  frames rqrr was given now check the pass a code was read on
  (`Pass::Plain`, `Inverted`, `GapRepaired`, `Halved`) or record frames
  through a `libtextcode::Decoder`. The tests of the gap repair's bounds
  and of halving moved with that code to libtextcode. Added: a Y plane
  with row padding reads as its packed rows; a frame libtextcode refuses
  is `Missed`; and a code drawn in a terminal, libtextcode 0.1.0's
  `tests/fixtures/termcapture/menlo-11-lh11-light-plain-pairing.png`
  copied to `tests/fixtures/`, reads through the straightener
  (`Pass::Timing`) in both modes and not without it. That test is also
  libtextcode step 7's "a crate outside the repository depends on it by
  tag and reads a fixture". `png` 0.18 is a dev-dependency to read it.
- Departures, small: the version is 0.5.9, not the 0.5.8 that the
  21:53 EST amendment of libtextcode's plan gave, because 0.5.8 went to
  the pointer icon and the hardware keyboard fix first; it is a patch, as
  decided. And the camera plan's section 9 private decoder trait
  (`fn scan(&mut self, grey: &GreyFrame)`) is now libtextcode's public
  `Decoder::detect(&mut self, frame: &Luma)`, still with rqrr 0.11 behind
  it, still the seam for another decoder.

Checked: `cargo fmt --all -- --check`; `cargo clippy -p libmobile
--all-targets`, with `--features camera-qr` and with `--all-features`, on
the host and for `aarch64-linux-android`: no warnings (the old `normalized`
warning went with the code); `cargo build -p libmobile --features
camera-qr --target aarch64-linux-android`; `cargo test -p libmobile
--all-features` (284 lib tests) passes. The public API is unchanged: the
rustdoc JSON of the crate with all features, before and after, on the host
and for Android, lists the same public items with the same signatures.

## 2026-12-07 23:29 EST — Releasing the microphone (plan 20261207_01_CAPTURE_RELEASE_PLAN)

New planned work: `CaptureStream::release` and `is_open`, so an app can give the microphone back and open it again with the same callback and format; for libmorph's capture pause plan, asked for by the owner.

## 2026-12-07 23:38 EST — The capture release renumbered to 0.5.10 (plan 20261207_01_CAPTURE_RELEASE_PLAN)

The capture release was committed on `main` as 0.5.9 (`1dc732e`), but
0.5.9 and its tag `v0.5.9` already belong to the QR reader on libtextcode
0.1.0, on the unmerged `textcode` branch (`5b01937`). Following the
owner's decision, the capture release is renumbered 0.5.10 and tagged
`v0.5.10` in its own commit. The `textcode` branch keeps 0.5.9. libmorph's
capture pause plan takes 0.5.10 where it says 0.5.9.

## 2026-12-12 14:33 EST — Plugin files (plan 20261212_01_PLUGIN_FILES_PLAN)

New planned work: an app plugin described by its own `libmobile-plugin.toml` (or the same file inside or beside an AAR or JAR) and registered by one call, `Project::plugin_root(path, group)`, which searches the supported locations and takes the named group or `main`; asked for by the owner after adsim's registration. Draft, awaiting approval.

## 2026-12-12 14:42 EST — Plugin files: first-party plugins first (plan 20261212_01_PLUGIN_FILES_PLAN)

A small departure in order, at the owner's request: step 3's `plugin_root` is built for source-root files and companion `.toml` files before step 2 (AAR and JAR files), so first-party plugins such as adsim can name their own `libmobile-plugin.toml` now. `plugin_file::read` returns an error for `.aar` and `.jar` paths until step 2. The builder's permission, element and coordinate checks move into functions that the builder and the reader share, with no change in what they accept.

## 2026-12-12 14:50 EST — Plugin files released before their last steps (plan 20261212_01_PLUGIN_FILES_PLAN)

A departure in order, at the owner's request: 0.5.12 is released with steps 1 and 3 for source-root and companion files only, so libmorph-build and then Felt can register adsim with `plugin_root`. Step 2 (AAR and JAR files), step 3a (catalogs), step 4 (the phone check) and step 6 (libmobile's own plugins from their files) follow in later patch releases. The README documents what is released.

## 2026-12-13 01:00 EST — Redraws on request and control flow (plan 20261213_01_REDRAW_AND_CONTROL_FLOW_PLAN)

New planned work: `android::request_redraw()`, `MobileApp::redraw_requested` and `ControlFlow { Poll, Wait, WaitUntil }` from `MobileApp::control_flow()`, matching winit, with redraws paced by AChoreographer frame callbacks posted only while a redraw is pending, and bridge reports waking a waiting loop, so an idle app sleeps; asked for by the owner, for libmorph's frames-on-request plan. Draft, awaiting approval.

## 2026-12-13 01:28 EST — Redraws on request as built: small departures (plan 20261213_01_REDRAW_AND_CONTROL_FLOW_PLAN)

Steps 1 to 3 are built (`b6e3258`, `2fd3d92`, `48cffdc`). Small departures
needed to make the plan work, none changing the public API it names:

- Step 1, section 3.1: `RedrawState` also keeps whether the activity is
  resumed (the 01:16 EST amendment: redraws stop at `Pause`), with
  `resumed()`, `paused()`, `reset()`, `has_due()` (section 3.3's "a due
  vsync"), `display_period()` and `period_nanos()`. `vsync` takes the
  frame time and builds the `Vsync` itself, since it owns the period, and
  returns whether the main loop must be woken. A window going, a `Pause`
  and the end of a run forget the outstanding frame callback as well as
  the unused vsync, so a callback Android holds for a hidden app can never
  block later redraws; a second callback is harmless (a stray one is
  ignored, and two for one frame make an interval of zero, not counted).
- Step 1, the period: an interval over 100 ms between callbacks is not
  counted, since callbacks are posted only on request and an idle gap
  between two of them can be seconds.
- `android::vsync_period()` returns a `Duration` (the amendment names the
  function, not its type), to add to an `Instant` when scheduling a wake.
- `src/control_flow.rs` is a private module; `ControlFlow` and `Vsync`
  are reached as the plan names them, `libmobile::ControlFlow`,
  `libmobile::Vsync` and through `libmobile::android`.
- Step 2: the vsync thread prepares its looper with the ndk crate's
  `ThreadLooper::prepare` (`ALOOPER_PREPARE_ALLOW_NON_CALLBACKS`, not 0);
  it only polls for callbacks and wakes, so this changes nothing.
- Step 2, the 5 s line: while a count is open the loop's wait is cut at
  its end, so the line is logged on time and the loop then sleeps with no
  further line; that timer is not counted as a wake.
- Step 2, the examples: rustc warns about a deprecated trait method only
  where it is called, not where an app implements it, so the `bitmap`,
  `background`, `securestore` and `audiocapture` examples build with no
  new warning and no edits; no `#[allow(deprecated)]` was needed.
  libmobile's default `control_flow` calls it under a scoped
  `#[allow(deprecated)]`.
- Step 3: in the `wgpu` example a tap no longer opens the link, since the
  plan gives the tap to the animation; `--es cmd open-link` still opens
  it. The example logs `vsync_period` at each tap and every 600 frames,
  for the amendment's `period_nanos` check.
- Step 3's phone checks, and step 2's `period_nanos` check on the S23,
  were not run at build time: the phone was in use by another app and its
  thermal status was 3. They are logged as still to do in
  `out/redraw/LOG.md`.
