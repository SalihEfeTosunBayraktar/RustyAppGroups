use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::{cache_file, download, http_icon_url};
use crate::config::embedded_app;
use crate::icons::bitmap::Bgra;
use crate::icons::error::IconError;
use crate::icons::service::IconService;
use crate::paths::DataPaths;

const MAX_CONNECTIONS: usize = 8;
const RED: [u8; 4] = [0, 0, 255, 255];

#[test]
fn only_http_and_https_icon_files_are_remote() {
    assert_eq!(http_icon_url("[InternetShortcut]\r\nURL=x\r\nIconFile=http://a.b/i.ico\r\n").as_deref(), Some("http://a.b/i.ico"));
    assert_eq!(http_icon_url("IconFile=HTTPS://a.b/i.png").as_deref(), Some("HTTPS://a.b/i.png"));
    assert_eq!(http_icon_url("IconFile=C:\\icons\\a.ico"), None);
    assert_eq!(http_icon_url("URL=http://a.b/"), None);
}

#[test]
fn cache_file_is_stable_per_url() {
    let dir = PathBuf::from(r"C:\x\Icons");
    assert_eq!(cache_file(&dir, "http://a/b"), cache_file(&dir, "http://a/b"));
    assert_ne!(cache_file(&dir, "http://a/b"), cache_file(&dir, "http://a/c"));
}

fn answer(mut conn: std::net::TcpStream, body: Option<Vec<u8>>) {
    let mut buf = [0u8; 2048];
    let _ = conn.read(&mut buf);
    match body {
        Some(bytes) => {
            let head = format!("HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len());
            let _ = conn.write_all(head.as_bytes()).and_then(|_| conn.write_all(&bytes));
        }
        None => std::thread::sleep(Duration::from_secs(8)),
    }
}

/// HTTP server on 127.0.0.1 on 127.0.0.1: answers every connection with `body`, or never answers when `None`.
fn serve(body: Option<Vec<u8>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/icon.png", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten().take(MAX_CONNECTIONS) {
            let body = body.clone();
            std::thread::spawn(move || answer(conn, body));
        }
    });
    url
}

fn service(tag: &str, timeout_ms: u32) -> (IconService, PathBuf) {
    let root = std::env::temp_dir().join(format!("appgroup-rs-{tag}-{}", std::process::id()));
    let mut cfg = embedded_app().icons.clone();
    cfg.http_timeout_ms = timeout_ms;
    (IconService::new(cfg, DataPaths::new(&root, embedded_app().paths.clone())).unwrap(), root)
}

fn red_png(svc: &IconService) -> Vec<u8> {
    let img = Bgra::from_raw(64, 64, RED.repeat(64 * 64)).unwrap();
    let file = std::env::temp_dir().join(format!("appgroup-rs-red-{}.png", std::process::id()));
    svc.write_png(&img, &file).unwrap();
    let bytes = std::fs::read(&file).unwrap();
    std::fs::remove_file(file).ok();
    bytes
}

fn write_url(root: &std::path::Path, icon_url: &str) -> PathBuf {
    let file = root.join("Site.url");
    std::fs::write(&file, format!("[InternetShortcut]\r\nURL=http://example.invalid/\r\nIconFile={icon_url}\r\n")).unwrap();
    file
}

#[test]
fn http_icon_file_is_downloaded_cached_and_drawn() {
    let (svc, root) = service("remote-ok", 30_000);
    let url = serve(Some(red_png(&svc)));
    let shortcut = write_url(&root, &url);
    let out = svc.icon_for(&shortcut).unwrap();
    let bitmap = out.bitmap.unwrap();
    let reds = bitmap.data.chunks_exact(4).filter(|p| p[..4] == RED).count();
    assert!(reds > 200 * 200, "downloaded icon not used ({reds} red px)");
    assert!(cache_file(&root.join("Icons"), &url).is_file(), "download kept in the icon cache");
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn unreachable_server_times_out_and_falls_back_to_the_default_icon() {
    let (svc, root) = service("remote-slow", 300);
    let url = serve(None);
    let dest = root.join("Icons").join("t.img");
    let begin = Instant::now();
    assert!(matches!(download(&url, &dest, Duration::from_millis(300)), Err(IconError::Timeout(_))));
    assert!(begin.elapsed() < Duration::from_secs(3));
    assert!(!dest.exists());
    let shortcut = write_url(&root, &serve(None));
    let out = svc.icon_for(&shortcut).unwrap();
    let reds = out.bitmap.unwrap().data.chunks_exact(4).filter(|p| p[..4] == RED).count();
    assert_eq!(reds, 0, "default shortcut icon expected");
    std::fs::remove_dir_all(root).ok();
}
