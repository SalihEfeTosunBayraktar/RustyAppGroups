//! One HTTPS GET with WinHTTP: short timeouts, a size cap, no cookies, only the app's name sent.

use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts, INTERNET_DEFAULT_HTTPS_PORT,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

use crate::config::UpdateConfig;

const OK: u32 = 200;
const CHUNK: usize = 8 * 1024;

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: A handle WinHTTP gave us, closed once.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn status_ok(request: &Handle) -> bool {
    let (mut code, mut size) = (0u32, std::mem::size_of::<u32>() as u32);
    // SAFETY: A numeric query into a live u32 of the size passed.
    let read = unsafe {
        let level = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        WinHttpQueryHeaders(request.0, level, PCWSTR::null(), Some(std::ptr::from_mut(&mut code).cast()), &mut size, std::ptr::null_mut())
    };
    read.is_ok() && code == OK
}

fn read_body(request: &Handle, max: usize) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut chunk = vec![0u8; CHUNK];
    loop {
        let mut got = 0u32;
        // SAFETY: A live buffer of the length passed.
        unsafe { WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut got) }.ok()?;
        if got == 0 {
            return Some(body);
        }
        body.extend_from_slice(&chunk[..got as usize]);
        if body.len() > max {
            return None;
        }
    }
}

fn get(cfg: &UpdateConfig, agent: &str) -> Option<Vec<u8>> {
    let (agent, host, path, verb) = (wide(agent), wide(&cfg.api_host), wide(&cfg.api_path), wide("GET"));
    let ms = cfg.timeout_ms;
    // SAFETY: NUL-terminated strings that outlive the calls; each handle is closed by `Handle`.
    unsafe {
        let session = Handle::new(WinHttpOpen(PCWSTR(agent.as_ptr()), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, ms, ms, ms, ms).ok()?;
        let connection = Handle::new(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = WinHttpOpenRequest(connection.0, PCWSTR(verb.as_ptr()), PCWSTR(path.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE);
        let request = Handle::new(request)?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        status_ok(&request).then_some(())?;
        read_body(&request, cfg.max_bytes)
    }
}

/// The tag of the latest release; `None` on any failure.
pub fn fetch_latest(cfg: &UpdateConfig, agent: &str) -> Option<String> {
    tag_of(&get(cfg, agent)?)
}

pub(super) fn tag_of(body: &[u8]) -> Option<String> {
    let release: serde_json::Value = serde_json::from_slice(body).ok()?;
    release.get("tag_name")?.as_str().map(str::to_string)
}
