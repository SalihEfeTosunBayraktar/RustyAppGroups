use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

use super::error::IconError;
use super::wic::Wic;

const THREAD_NAME: &str = "icon-worker";

type Task = Box<dyn FnOnce(&Wic) + Send>;

/// Sender of the live worker thread plus its generation (bumped on every respawn).
struct Live {
    tx: Sender<Task>,
    generation: u64,
}

/// Dedicated STA thread that owns COM and the WIC factory; work arrives as closures.
/// A job that outlives its timeout is abandoned together with its thread: the next call
/// runs on a fresh worker, so one hung shell call cannot starve every later extraction.
pub struct IconWorker {
    live: Mutex<Live>,
}

fn spawn_thread() -> Result<Sender<Task>, IconError> {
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
    Ok(tx)
}

impl IconWorker {
    pub fn spawn() -> Result<Self, IconError> {
        Ok(Self { live: Mutex::new(Live { tx: spawn_thread()?, generation: 0 }) })
    }

    /// Number of times the worker thread was replaced after a timeout.
    pub fn respawns(&self) -> u64 {
        self.live.lock().map_or(0, |l| l.generation)
    }

    /// Replaces the worker unless another caller already did so since `seen`.
    fn respawn(&self, seen: u64) {
        let Ok(mut live) = self.live.lock() else { return };
        if live.generation == seen {
            if let Ok(tx) = spawn_thread() {
                *live = Live { tx, generation: seen + 1 };
            }
        }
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
        let seen = {
            let live = self.live.lock().map_err(|_| IconError::WorkerGone)?;
            live.tx.send(task).map_err(|_| IconError::WorkerGone)?;
            live.generation
        };
        match wait.recv_timeout(timeout) {
            Ok(value) => Ok(value),
            Err(RecvTimeoutError::Timeout) => {
                self.respawn(seen);
                Err(IconError::Timeout(label.to_string()))
            }
            Err(RecvTimeoutError::Disconnected) => Err(IconError::WorkerGone),
        }
    }
}

#[cfg(test)]
#[path = "worker_tests.rs"]
mod worker_tests;
