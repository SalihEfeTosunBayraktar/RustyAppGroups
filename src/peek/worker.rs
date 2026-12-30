//! UI Automation lookups on their own thread (Q29): a lookup takes 6 to 24 ms of cross-process
//! calls into Explorer, which on the resident thread stalled popup animation frames.

use std::sync::mpsc::{channel, Receiver, Sender};

use super::taskbar::{Button, ButtonProbe};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

use crate::config::PeekConfig;

/// MTA for the lookup thread (UI Automation clients are meant to run there; the thread pumps no messages).
struct Mta(bool);

impl Mta {
    fn new() -> Self {
        // SAFETY: Balanced by CoUninitialize in Drop when the call succeeded.
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Mta {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Matches the successful CoInitializeEx in `new`.
            unsafe { CoUninitialize() };
        }
    }
}

/// One lookup result: the point asked for and the button found there.
pub type Found = ((i32, i32), Option<Button>);

/// Sends points to a lookup thread and collects its answers without blocking.
pub struct ProbeWorker {
    tx: Sender<(i32, i32)>,
    rx: Receiver<Found>,
}

impl ProbeWorker {
    /// Runs a lookup on a new MTA thread; `make` builds it there (COM objects stay on that thread).
    pub fn spawn<F>(make: impl FnOnce() -> Option<F> + Send + 'static) -> Self
    where
        F: FnMut((i32, i32)) -> Option<Button>,
    {
        let (tx, points) = channel::<(i32, i32)>();
        let (answers, rx) = channel();
        std::thread::spawn(move || {
            // Declared first so it is dropped last, after the COM objects in `lookup`
            let _com = Mta::new();
            let Some(mut lookup) = make() else { return };
            while let Ok(mut at) = points.recv() {
                // Only the newest point matters once the cursor moved on
                while let Ok(newer) = points.try_recv() {
                    at = newer;
                }
                if answers.send((at, lookup(at))).is_err() {
                    return;
                }
            }
        });
        Self { tx, rx }
    }

    /// The UI Automation worker for taskbar buttons.
    pub fn uia(cfg: PeekConfig) -> Self {
        Self::spawn(move || {
            let probe = ButtonProbe::new().map_err(|e| crate::diagnostics::note(&format!("peek uia: {e}"))).ok()?;
            Some(move |at| probe.button_at(at, &cfg))
        })
    }

    pub fn request(&self, at: (i32, i32)) {
        let _ = self.tx.send(at);
    }

    /// The newest answer received since the last call, if any.
    pub fn latest(&self) -> Option<Found> {
        self.rx.try_iter().last()
    }
}
