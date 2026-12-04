use std::sync::atomic::AtomicBool;
#[cfg(any(target_os = "windows", target_os = "linux"))]
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use crossbeam_channel::Sender;

use crate::audio::headless::BgAction;

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Clone)]
pub enum MediaAction {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    SeekTo(f64),
    SeekRelative(f64),
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Clone)]
pub enum MediaCmd {
    SetMetadata {
        title: String,
        artist: String,
        duration_secs: f64,
    },
    SetPlaying {
        playing: bool,
        position_secs: f64,
    },
}

#[derive(Clone)]
pub struct MediaController {
    tx: Option<std::sync::mpsc::Sender<MediaCmd>>,
    bg_tx: Arc<Mutex<Option<Sender<BgAction>>>>,
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn safe_secs(secs: f64) -> f64 {
    if secs.is_finite() {
        secs.clamp(0.0, 86_400.0)
    } else {
        0.0
    }
}

impl MediaController {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    pub fn start(
        hwnd: Option<*mut std::ffi::c_void>,
        action_tx: Sender<MediaAction>,
        window_hidden: Arc<AtomicBool>,
        repaint: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        use std::time::Duration;

        use souvlaki::{
            MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
            PlatformConfig, SeekDirection,
        };
        #[cfg(target_os = "windows")]
        use windows_sys::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED,
        };

        let bg_tx: Arc<Mutex<Option<Sender<BgAction>>>> = Arc::new(Mutex::new(None));

        #[cfg(target_os = "windows")]
        let Some(hwnd_raw) = hwnd else {
            return Self { tx: None, bg_tx };
        };
        #[cfg(target_os = "windows")]
        let hwnd_addr = hwnd_raw as usize;
        #[cfg(target_os = "linux")]
        let hwnd_addr = hwnd.unwrap_or(std::ptr::null_mut()) as usize;
        #[cfg(target_os = "windows")]
        if hwnd_addr == 0 {
            return Self { tx: None, bg_tx };
        }

        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<MediaCmd>();
        let bg_tx_cb = bg_tx.clone();

        let spawned = std::thread::Builder::new()
            .name("media-controls".into())
            .spawn(move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                    #[cfg(target_os = "windows")]
                    let hr = unsafe {
                        CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32)
                    };
                    #[cfg(target_os = "windows")]
                    let com_init = hr >= 0;

                    let config = PlatformConfig {
                        display_name: "MotlySCL",
                        dbus_name: "motly_scl",
                        hwnd: (hwnd_addr != 0).then_some(hwnd_addr as *mut std::ffi::c_void),
                    };

                    if let Ok(mut controls) = MediaControls::new(config) {
                        let _ = controls.attach(move |event: MediaControlEvent| {
                            let mapped = match event {
                                MediaControlEvent::Play => Some(MediaAction::Play),
                                MediaControlEvent::Pause => Some(MediaAction::Pause),
                                MediaControlEvent::Toggle => Some(MediaAction::Toggle),
                                MediaControlEvent::Next => Some(MediaAction::Next),
                                MediaControlEvent::Previous => Some(MediaAction::Previous),
                                MediaControlEvent::SetPosition(MediaPosition(dur)) => {
                                    Some(MediaAction::SeekTo(dur.as_secs_f64()))
                                }
                                MediaControlEvent::Seek(dir) => {
                                    Some(MediaAction::SeekRelative(match dir {
                                        SeekDirection::Forward => 10.0,
                                        SeekDirection::Backward => -10.0,
                                    }))
                                }
                                MediaControlEvent::SeekBy(dir, duration) => {
                                    Some(MediaAction::SeekRelative(match dir {
                                        SeekDirection::Forward => duration.as_secs_f64(),
                                        SeekDirection::Backward => -duration.as_secs_f64(),
                                    }))
                                }
                                _ => None,
                            };
                            if let Some(action) = mapped {
                                if window_hidden.load(Ordering::Acquire) {
                                    if let Some(ref tx) =
                                        *bg_tx_cb.lock().unwrap_or_else(|e| e.into_inner())
                                    {
                                        let _ = tx.send(BgAction::from(action));
                                    }
                                } else {
                                    let _ = action_tx.send(action);
                                    repaint();
                                }
                            }
                        });

                        while let Ok(cmd) = cmd_rx.recv() {
                            match cmd {
                                MediaCmd::SetMetadata {
                                    title,
                                    artist,
                                    duration_secs,
                                } => {
                                    let dur = safe_secs(duration_secs);
                                    let _ = controls.set_metadata(MediaMetadata {
                                        title: Some(&title),
                                        artist: Some(&artist),
                                        duration: (dur > 0.0)
                                            .then(|| Duration::from_secs_f64(dur)),
                                        ..Default::default()
                                    });
                                }
                                MediaCmd::SetPlaying {
                                    playing,
                                    position_secs,
                                } => {
                                    let pos = safe_secs(position_secs);
                                    let progress =
                                        Some(MediaPosition(Duration::from_secs_f64(pos)));
                                    let state = if playing {
                                        MediaPlayback::Playing { progress }
                                    } else {
                                        MediaPlayback::Paused { progress }
                                    };
                                    let _ = controls.set_playback(state);
                                }
                            }
                        }
                    }

                    #[cfg(target_os = "windows")]
                    if com_init {
                        unsafe {
                            CoUninitialize();
                        }
                    }
                }));
            });

        if spawned.is_ok() {
            Self {
                tx: Some(cmd_tx),
                bg_tx,
            }
        } else {
            Self { tx: None, bg_tx }
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    pub fn start(
        _hwnd: Option<*mut std::ffi::c_void>,
        _action_tx: Sender<MediaAction>,
        _window_hidden: Arc<AtomicBool>,
        _repaint: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            tx: None,
            bg_tx: Arc::new(Mutex::new(None)),
        }
    }

    pub fn attach_headless_tx(&self, tx: Sender<BgAction>) {
        *self.bg_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    }

    pub fn set_metadata(&self, title: &str, artist: &str, duration_secs: f64) {
        if let Some(ref tx) = self.tx {
            let _ = tx.send(MediaCmd::SetMetadata {
                title: title.to_string(),
                artist: artist.to_string(),
                duration_secs,
            });
        }
    }

    pub fn set_playback(&self, playing: bool, position_secs: f64) {
        if let Some(ref tx) = self.tx {
            let _ = tx.send(MediaCmd::SetPlaying {
                playing,
                position_secs,
            });
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod linux_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    #[ignore = "requires an isolated D-Bus session and dbus-send"]
    fn mpris_play_reaches_application() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let controller = MediaController::start(
            None,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(|| {}),
        );
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let status = std::process::Command::new("dbus-send")
                .args([
                    "--session",
                    "--print-reply",
                    "--dest=org.mpris.MediaPlayer2.motly_scl",
                    "/org/mpris/MediaPlayer2",
                    "org.mpris.MediaPlayer2.Player.Play",
                ])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .expect("dbus-send");
            if status.success() {
                break;
            }
            assert!(Instant::now() < deadline, "MPRIS did not start");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(matches!(rx.recv_timeout(Duration::from_secs(1)), Ok(MediaAction::Play)));
        controller.set_metadata("Test track", "Test artist", 120.0);
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let output = std::process::Command::new("dbus-send")
                .args([
                    "--session",
                    "--print-reply",
                    "--dest=org.mpris.MediaPlayer2.motly_scl",
                    "/org/mpris/MediaPlayer2",
                    "org.freedesktop.DBus.Properties.Get",
                    "string:org.mpris.MediaPlayer2.Player",
                    "string:Metadata",
                ])
                .output()
                .expect("dbus-send");
            if String::from_utf8_lossy(&output.stdout).contains("Test track") {
                break;
            }
            assert!(Instant::now() < deadline, "MPRIS metadata did not update");
            std::thread::sleep(Duration::from_millis(20));
        }
        let status = std::process::Command::new("dbus-send")
            .args([
                "--session",
                "--print-reply",
                "--dest=org.mpris.MediaPlayer2.motly_scl",
                "/org/mpris/MediaPlayer2",
                "org.mpris.MediaPlayer2.Player.Seek",
                "int64:-5000000",
            ])
            .stdout(std::process::Stdio::null())
            .status()
            .expect("dbus-send");
        assert!(status.success());
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(1)),
            Ok(MediaAction::SeekRelative(v)) if v == -5.0
        ));
    }
}
