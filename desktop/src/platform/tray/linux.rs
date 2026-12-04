use super::*;
use std::sync::Mutex;

use crate::i18n::tr;
use ksni::blocking::TrayMethods;

struct LinuxTray {
    action_tx: Sender<TrayAction>,
    bg_tx: Arc<Mutex<Option<Sender<BgAction>>>>,
    hidden: Arc<AtomicBool>,
    available: Arc<AtomicBool>,
    quit: Arc<AtomicBool>,
    wake: Arc<dyn Fn() + Send + Sync>,
    language: Language,
    playing: bool,
    tooltip: String,
    icon: ksni::Icon,
}

impl LinuxTray {
    fn dispatch(&self, action: TrayAction) {
        if self.hidden.load(Ordering::Acquire) {
            let bg = match action {
                TrayAction::PlayPause => Some(BgAction::Toggle),
                TrayAction::Next => Some(BgAction::Next),
                TrayAction::Previous => Some(BgAction::Previous),
                _ => None,
            };
            if let Some(bg) = bg {
                if let Some(tx) = self
                    .bg_tx
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
                {
                    let _ = tx.send(bg);
                }
                return;
            }
        }
        if action == TrayAction::Quit {
            self.quit.store(true, Ordering::Release);
        }
        let _ = self.action_tx.send(action);
        (self.wake)();
    }

    fn toggle(&self) {
        self.dispatch(if self.hidden.load(Ordering::Acquire) {
            TrayAction::ShowRequested
        } else {
            TrayAction::HideRequested
        });
    }
}

impl ksni::Tray for LinuxTray {
    fn id(&self) -> String {
        "motly-scl".into()
    }
    fn title(&self) -> String {
        self.tooltip.clone()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }
    fn activate(&mut self, _: i32, _: i32) {
        self.toggle();
    }

    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        self.available.store(false, Ordering::Release);
        if self.hidden.load(Ordering::Acquire) {
            (self.wake)();
        }
        true
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{MenuItem, StandardItem};
        let s = tr(self.language);
        let item = |label: &str, action: TrayAction| {
            StandardItem {
                label: label.into(),
                activate: Box::new(move |tray: &mut Self| tray.dispatch(action)),
                ..Default::default()
            }
            .into()
        };
        vec![
            StandardItem {
                label: if self.hidden.load(Ordering::Acquire) {
                    s.tray_show
                } else {
                    s.tray_hide
                }
                .into(),
                activate: Box::new(|tray: &mut Self| tray.toggle()),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            item(
                if self.playing {
                    s.tray_pause
                } else {
                    s.tray_play
                },
                TrayAction::PlayPause,
            ),
            item(s.tray_next, TrayAction::Next),
            item(s.tray_prev, TrayAction::Previous),
            MenuItem::Separator,
            item(s.tray_quit, TrayAction::Quit),
        ]
    }
}

pub struct TrayController {
    handle: ksni::blocking::Handle<LinuxTray>,
    bg_tx: Arc<Mutex<Option<Sender<BgAction>>>>,
    available: Arc<AtomicBool>,
    quit: Arc<AtomicBool>,
    last_state: Mutex<(String, bool)>,
}

impl TrayController {
    pub fn init(
        _hwnd: Option<isize>,
        action_tx: Sender<TrayAction>,
        hidden: Arc<AtomicBool>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Option<Self> {
        let image = image::load_from_memory(include_bytes!("../../../assets/icon.png")).ok()?;
        let image = image::imageops::resize(
            &image.to_rgba8(),
            32,
            32,
            image::imageops::FilterType::Triangle,
        );
        let mut data = image.into_raw();
        for pixel in data.chunks_exact_mut(4) {
            pixel.rotate_right(1);
        }
        let bg_tx = Arc::new(Mutex::new(None));
        let available = Arc::new(AtomicBool::new(true));
        let quit = Arc::new(AtomicBool::new(false));
        let tray = LinuxTray {
            action_tx,
            bg_tx: bg_tx.clone(),
            hidden,
            available: available.clone(),
            quit: quit.clone(),
            wake,
            language: Language::English,
            playing: false,
            tooltip: "MotlySCL".into(),
            icon: ksni::Icon {
                width: 32,
                height: 32,
                data,
            },
        };
        let handle = tray.spawn().ok()?;
        Some(Self {
            handle,
            bg_tx,
            available,
            quit,
            last_state: Mutex::new(("MotlySCL".into(), false)),
        })
    }

    pub fn available(&self) -> bool {
        self.available.load(Ordering::Acquire) && !self.handle.is_closed()
    }
    pub fn attach_headless_tx(&self, tx: Sender<BgAction>) {
        *self.bg_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    }
    pub fn set_language(&self, lang: Language) {
        self.handle.update(|t| t.language = lang);
    }
    pub fn hide_now(&self) {
        self.handle.update(|_| {});
    }
    pub fn mark_shown(&self) {
        self.handle.update(|_| {});
    }
    pub fn quit_requested(&self) -> bool {
        self.quit.load(Ordering::Acquire)
    }
    pub fn update_now_playing(&self, track: Option<(&str, &str)>, playing: bool) {
        let tooltip = track
            .map(|(title, artist)| format!("{title} — {artist}"))
            .unwrap_or_else(|| "MotlySCL".into());
        let mut state = self.last_state.lock().unwrap_or_else(|e| e.into_inner());
        if *state == (tooltip.clone(), playing) {
            return;
        }
        *state = (tooltip.clone(), playing);
        self.handle.update(|t| {
            t.playing = playing;
            t.tooltip = tooltip;
        });
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        self.handle.shutdown().wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksni::Tray;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn losing_tray_host_wakes_hidden_window_and_disables_hiding() {
        let (action_tx, _) = crossbeam_channel::unbounded();
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = wakes.clone();
        let tray = LinuxTray {
            action_tx,
            bg_tx: Arc::new(Mutex::new(None)),
            hidden: Arc::new(AtomicBool::new(true)),
            available: Arc::new(AtomicBool::new(true)),
            quit: Arc::new(AtomicBool::new(false)),
            wake: Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
            language: Language::English,
            playing: false,
            tooltip: "MotlySCL".into(),
            icon: ksni::Icon {
                width: 0,
                height: 0,
                data: vec![],
            },
        };
        tray.watcher_offline(ksni::OfflineReason::No);
        assert!(!tray.available.load(Ordering::Acquire));
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
    }
}
