---
title: Releasing the microphone, a capture stream closed until it is reopened
date: 2026-12-07
status: In implementation
covers:
  - "`android::CaptureStream::release()` (feature `cpal`): stop and close the AAudio input stream, so Android no longer counts the app as recording, keeping the callback, its clock and the format"
  - "`android::CaptureStream::is_open()`"
  - "Reopening a released stream with the existing `set_preset`, at the same format and with the same callback"
sources:
  - "The owner, 2026-12-07, on libmorph pausing capture for an app's voice being turned off: \"yes, add them to libmorph with a plan, which will also need a corresponding feature in libmobile\""
  - "libmobile 0.5.8, `src/android/audio_capture.rs`: `CaptureStream::open`, `set_preset` (closes the stream and opens a new one with the same callback and format, started if it was started), `start`, and `stop` (AAudio's `requestStop`; the stream stays open). Closing an AAudio stream waits for its callback to return."
  - "On a Galaxy S23 (One UI 7), 2026-12-07: with the app's sink removed but its capture stream left as libmorph opened it, `dumpsys audio`'s RecordActivityMonitor lists the app's VOICE_RECOGNITION session as active, and the microphone indicator stays on."
related:
  - "libmorph docs/design/20261207_01_CAPTURE_PAUSE_PLAN.md (the user: `Audio::pause_capture` and `resume_capture`)"
  - "flankr docs/design/20261207_02_VOICE_SETTING_AND_SHARED_MODELS_PLAN.md (the first app: its *Voice* setting, step 3)"
depends_on: []
living_sections: []
---

# Releasing the microphone

## 1. What it is

An app may want the microphone for a while and then not at all. An
example is a voice feature the user turns off in the app's settings.
Today a `CaptureStream` can only be stopped. A stopped AAudio input
stream is still open and still holds the input device. To let go of the
microphone, an app has to drop the `CaptureStream`, and with it the
callback, the format and the clock that the rest of the app was built
on.

This plan adds `release()`, which closes the stream and keeps
everything else. The existing `set_preset` opens it again.

## 2. Decisions

1. **`pub fn release(&self)`**, on `android::CaptureStream`, feature
   `cpal`:
   - calls `request_stop` and drops the `AudioStream`, which closes it
     and waits for the callback to return, as `set_preset` already does;
   - marks the stream not started, so a later `set_preset` reopens it
     stopped;
   - keeps the callback and its state, the clock (`start`), the format
     and the preset;
   - does nothing on a stream that is already closed;
   - can't fail: a failing `request_stop` is logged at debug and the
     stream is dropped anyway.
2. **`pub fn is_open(&self) -> bool`**: whether an AAudio stream is held.
   It's `false` after `release`, and after a `set_preset` that failed.
3. **Reopening** is `set_preset(preset)`. It already opens a new stream
   at the stored format with the same callback, and starts it if it was
   started. After `release` it opens the stream stopped, and the caller
   then calls `start`. `start` on a released stream returns its existing
   error, "the capture stream is closed". It doesn't reopen on its own:
   reopening can fail, and the caller decides when to try.
4. **The callback's clock** keeps running across `release`: the first
   frame after a reopen has a timestamp after the last one before it,
   as across `set_preset` and `stop`.
5. **Nothing else changes.** `stop` keeps its meaning (stopped and still
   open), which libmorph uses while the app is in the background. No
   Kotlin, no permission and no manifest entry are added.

## 3. Versions

libmobile 0.5.8 to **0.5.9**: two methods added, strictly additive
(Critical Rule 5.4). `VERSIONS.md` entry and tag `v0.5.9`.

## 4. Steps

1. **`release` and `is_open`.**
   - The two methods in `src/android/audio_capture.rs`.
   - The `audiocapture` example: a two-finger tap releases the stream,
     or, when released, reopens it with `set_preset` and starts it, each
     logged. A one-finger tap still cycles the preset.
   - The version and its `VERSIONS.md` entry.

   **Done when:** the crate's checks pass for the Android target, and on
   the S23, with the example capturing:
   - after a release, `dumpsys audio` lists no active recording for it
     and the microphone indicator goes out;
   - after the reopen and start, frames arrive again with later
     timestamps and the indicator comes back.

   Both are recorded in `out/audio/<YYYYMMDD_NN_capture_release>/`.

## Amendment — 2026-12-07 23:32 EST: approved

The owner approved this plan on 2026-12-07 ("yes, approve both and start
libmobile's step", answering "Approve the capture release and capture
pause plans?"). Nothing in the body changes. The status stays `Draft`
until the commit that implements its first step sets
`In implementation`.

## Amendment — 2026-12-07 23:38 EST: implementation started

Step 1 is implemented in the commit that adds this amendment, which also
releases 0.5.9. From here the document is immutable; it changes only on
the owner's explicit instruction.

Step 1's check on the S23 is in `out/audio/20261207_01_capture_release/`.
Each release ended Android's recording of the example (`rec stop`), and
the RecordActivityMonitor no longer listed it. Each reopen started a new
recording session. The owner made the two-finger taps by hand, because
the S23 refuses `sendevent` from adb. Two things weren't checked here:
the indicator (only the owner could see it), and the frames' timestamps
after a reopen (the example doesn't log them).
