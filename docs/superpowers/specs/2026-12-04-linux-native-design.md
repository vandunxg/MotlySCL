# Native Linux support

## Goal

Run the existing SoundCloud desktop application natively on mainstream Linux
desktop environments and window managers, preserving its UI and existing
playback and library behavior. YouTube Music is outside this work.

## Approach

- Keep the existing Rust, egui, winit, glutin and audio stack; support both X11
  and Wayland without introducing a browser runtime.
- Fix Linux-specific build and runtime issues in the existing shared code and
  platform integrations, without regressing Windows.
- Implement Linux media controls and tray integration where the desktop
  provides the required services. Never hide the window to a nonexistent tray;
  close or minimize safely when tray integration is unavailable.
- Preserve SoundCloud authentication and protect persisted credentials on
  Linux using the system secret service where available. Handle unavailable
  secret storage explicitly rather than silently weakening security or losing
  existing credentials.
- Document Linux prerequisites, build and run instructions, and any limitations.

## Verification

Run the Rust tests and build on Linux; test startup, window behavior, audio,
authentication and system integration where the environment permits. Verify
both X11 and Wayland when sessions are available, and report combinations not
tested. Add targeted tests for changed logic and avoid claiming universal
desktop or window-manager compatibility without testing it.
