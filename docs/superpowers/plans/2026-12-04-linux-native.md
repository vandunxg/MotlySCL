# Native Linux Implementation Plan

> Execute in the current session, validating each subsystem independently.

**Goal:** Make the existing SoundCloud application work reliably on Linux.

**Architecture:** Preserve the existing shared UI and audio code. Implement
Linux platform integration behind the existing controller interfaces and keep
fallback behavior safe when desktop services are unavailable.

**Tech stack:** Rust, egui, winit, glutin, ALSA, D-Bus.

**Spec:** `docs/superpowers/specs/2026-12-04-linux-native-design.md`

## Global constraints

- Support X11 and Wayland without embedding a browser.
- Preserve Windows behavior and existing credentials.
- Do not hide a window without a working way to restore it.
- Do not silently store new Linux credentials unprotected.

## Review focus

- Missing tray host: closing must never strand an invisible process.
- Missing session bus or secret service: failures must be visible and not
  overwrite existing credentials.
- Legacy plaintext and Windows-encrypted credentials must not be silently lost.
- Media commands must still reach playback when the window is hidden.
- Systems without a graphical session or audio device must fail gracefully.

## Tasks

1. **Baseline and safety:** inspect `desktop/src/platform/tray.rs`,
   `desktop/src/ui/mod.rs` and `desktop/src/platform/runner.rs`; add a
   regression test for unavailable tray behavior, implement safe fallback, and
   run the test.
2. **Media controls:** implement Linux MPRIS through the existing
   `desktop/src/audio/media_keys.rs` interface, preserving headless control
   routing; test command and metadata mappings, then run the tests.
3. **Tray integration:** implement a Linux StatusNotifierItem via the existing
   `desktop/src/platform/tray.rs` interface, test host availability and action
   routing, and verify the fallback when unavailable.
4. **Credentials:** implement Linux Secret Service storage in
   `desktop/src/platform/secrets.rs` and adapt `desktop/src/config.rs` and
   error reporting as necessary. Test round trips, service failure, and legacy
   migration without leaking or overwriting credentials.
5. **Validation and documentation:** document dependencies and Linux build
   instructions in `README.md` and `README.vi.md`; run `cargo test --locked`
   and `cargo check --locked`. Exercise graphical startup, X11/Wayland, sound,
   tray and media controls where the available environment permits; report
   untested combinations and remaining limitations.
