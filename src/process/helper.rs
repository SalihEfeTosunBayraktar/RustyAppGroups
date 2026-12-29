//! Fast helper path: forward to the resident instance or become it.

use std::thread::sleep;
use std::time::{Duration, Instant};

use super::ipc::{claim_instance, find_resident, pass_foreground, send_payload, Claim, InstanceGuard};
use super::message::Message;
use crate::config::IpcConfig;

pub enum Outcome {
    /// Delivered to a running instance; the caller should exit.
    Forwarded,
    /// No resident instance existed; this process owns the mutex now.
    BecomeResident(InstanceGuard),
    /// The mutex is taken but no window ever appeared.
    Failed,
}

/// Forwards `message` (if any). With `None` (autostart) a running instance just means "exit".
pub fn forward_or_claim(ipc: &IpcConfig, message: Option<&Message>) -> Outcome {
    if try_forward(ipc, message) {
        return Outcome::Forwarded;
    }
    match claim_instance(&ipc.mutex_name) {
        Some(Claim::Owner(guard)) => Outcome::BecomeResident(guard),
        Some(Claim::Taken) => wait_for_resident(ipc, message),
        None => Outcome::Failed,
    }
}

fn try_forward(ipc: &IpcConfig, message: Option<&Message>) -> bool {
    let Some(hwnd) = find_resident(&ipc.window_class) else {
        return false;
    };
    match message {
        Some(msg) => {
            pass_foreground(hwnd);
            send_payload(hwnd, &msg.encode(ipc), ipc.copydata_id, ipc.send_timeout_ms)
        }
        None => true,
    }
}

/// The other instance is still starting: poll for its window, then forward.
fn wait_for_resident(ipc: &IpcConfig, message: Option<&Message>) -> Outcome {
    let deadline = Instant::now() + Duration::from_millis(u64::from(ipc.cold_start_wait_ms));
    while Instant::now() < deadline {
        if try_forward(ipc, message) {
            return Outcome::Forwarded;
        }
        sleep(Duration::from_millis(u64::from(ipc.cold_start_poll_ms)));
    }
    Outcome::Failed
}
