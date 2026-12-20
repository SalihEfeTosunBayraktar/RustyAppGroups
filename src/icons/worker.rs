use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

use super::error::IconError;
use super::wic::Wic;

const THREAD_NAME: &str = "icon-worker";

type Task = Box<dyn FnOnce(&Wic) + Send>;

/// Dedicated STA thread that owns COM and the WIC factory; work arrives as closures.
pub struct IconWorker {
    tx: Sender<Task>,
}

impl IconWorker {
    pub fn spawn() -> Result<Self, IconError> {
        let (tx, rx) = mpsc::channel::<Task>();
        thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || {
                // SAFETY: Per-thread COM init, balanced by CoUninitialize below when it succeeded.
                let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
                if let Ok(wic) = Wic::new() {
                    rx.iter().for_each(|task| task(&wic));
                }
                if com {
                    // SAFETY: Balances the successful CoInitializeEx on this thread.
                    unsafe { CoUninitialize() };
                }
            })
            .map_err(|e| IconError::Windows(e.to_string()))?;
        Ok(Self { tx })
    }

    /// Runs `job` on the worker and waits at most `timeout` for its result.
    pub fn run<T, F>(&self, timeout: Duration, label: &str, job: F) -> Result<T, IconError>
    where
        T: Send + 'static,
        F: FnOnce(&Wic) -> T + Send + 'static,
    {
        let (reply, wait) = mpsc::channel();
        let task: Task = Box::new(move |wic| {
            let _ = reply.send(job(wic));
        });
        self.tx.send(task).map_err(|_| IconError::WorkerGone)?;
        match wait.recv_timeout(timeout) {
            Ok(value) => Ok(value),
            Err(RecvTimeoutError::Timeout) => Err(IconError::Timeout(label.to_string())),
            Err(RecvTimeoutError::Disconnected) => Err(IconError::WorkerGone),
        }
    }
}
