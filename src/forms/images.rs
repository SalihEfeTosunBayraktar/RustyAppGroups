//! Item and group icons of a form window: background loading through `IconService` and the
//! per-render-target bitmap cache.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget, D2D1_BITMAP_PROPERTIES};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::spec::{Card, Control, ImageKey, Leading, Node};
use crate::icons::{Bgra, IconService};

const BITMAP_DPI: f32 = 96.0;
const BYTES_PER_PIXEL: u32 = 4;

/// Every image the nodes reference, in order, without duplicates.
pub fn image_keys(nodes: &[Node]) -> Vec<ImageKey> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut push = |k: &ImageKey| {
        if seen.insert(k.clone()) {
            out.push(k.clone());
        }
    };
    for node in nodes {
        let controls: &[Control] = match node {
            Node::Card(Card { leading, controls, .. }) => {
                if let Some(Leading::Image(k)) = leading {
                    push(k);
                }
                controls
            }
            Node::Toolbar(controls) => controls,
            _ => continue,
        };
        for c in controls {
            if let Control::Images { keys, .. } = c {
                keys.iter().for_each(&mut push);
            }
        }
    }
    out
}

type Loaded = (ImageKey, Option<Arc<Bgra>>);

/// Loaded pixels by key (`None` = failed, not retried until `clear`).
pub struct ImageStore {
    images: HashMap<ImageKey, Option<Arc<Bgra>>>,
    pending: HashSet<ImageKey>,
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
    max: usize,
}

impl ImageStore {
    pub fn new(max: usize) -> Self {
        let (tx, rx) = mpsc::channel();
        Self { images: HashMap::new(), pending: HashSet::new(), tx, rx, max }
    }

    pub fn get(&self, key: &ImageKey) -> Option<&Arc<Bgra>> {
        self.images.get(key).and_then(Option::as_ref)
    }

    pub fn insert(&mut self, key: ImageKey, img: Option<Arc<Bgra>>) {
        if self.images.len() >= self.max {
            self.images.clear();
        }
        self.images.insert(key, img);
    }

    /// Forgets everything (DPI change, data reload).
    pub fn clear(&mut self) {
        self.images.clear();
    }

    /// Starts loading missing keys at `px`; each result posts `msg` to `wake`.
    pub fn request(&mut self, keys: Vec<ImageKey>, service: &Arc<IconService>, px: u32, wake: HWND, msg: u32) {
        let missing: Vec<ImageKey> = keys.into_iter().filter(|k| !self.images.contains_key(k) && !self.pending.contains(k)).collect();
        if missing.is_empty() {
            return;
        }
        self.pending.extend(missing.iter().cloned());
        let (tx, service, hwnd) = (self.tx.clone(), service.clone(), wake.0 as isize);
        std::thread::spawn(move || {
            for key in missing {
                let custom = key.custom.as_ref().map(PathBuf::from);
                let img = service.icon_scaled(&PathBuf::from(&key.path), custom.as_deref(), px).ok().map(Arc::new);
                if tx.send((key, img)).is_err() {
                    return;
                }
                // SAFETY: Posting to a window of this process; a destroyed window just drops it.
                unsafe {
                    let _ = PostMessageW(HWND(hwnd as *mut _), msg, WPARAM(0), LPARAM(0));
                }
            }
        });
    }

    /// Moves arrived results into the store; returns whether anything arrived.
    pub fn drain(&mut self) -> bool {
        let arrived: Vec<Loaded> = self.rx.try_iter().collect();
        for (key, img) in &arrived {
            self.pending.remove(key);
            self.insert(key.clone(), img.clone());
        }
        !arrived.is_empty()
    }
}

/// D2D bitmaps of the images, bound to one render target.
#[derive(Default)]
pub struct BitmapCache {
    bitmaps: HashMap<ImageKey, ID2D1Bitmap>,
}

impl BitmapCache {
    pub fn get(&mut self, rt: &ID2D1RenderTarget, key: &ImageKey, store: &ImageStore) -> Option<ID2D1Bitmap> {
        if let Some(b) = self.bitmaps.get(key) {
            return Some(b.clone());
        }
        let bitmap = upload(rt, store.get(key)?).ok()?;
        self.bitmaps.insert(key.clone(), bitmap.clone());
        Some(bitmap)
    }

    pub fn clear(&mut self) {
        self.bitmaps.clear();
    }
}

pub fn upload(rt: &ID2D1RenderTarget, img: &Bgra) -> windows::core::Result<ID2D1Bitmap> {
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: BITMAP_DPI,
        dpiY: BITMAP_DPI,
    };
    let pm = img.premultiplied();
    let size = D2D_SIZE_U { width: img.width, height: img.height };
    // SAFETY: `pm` holds width * height * 4 bytes and outlives the call (D2D copies it).
    unsafe { rt.CreateBitmap(size, Some(pm.as_ptr().cast()), img.width * BYTES_PER_PIXEL, &props) }
}
