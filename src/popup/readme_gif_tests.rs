//! Frames of the README GIFs, drawn by the real popup code on a hidden window; scripts/readme_gifs.py
//! puts them on the sample desktop. Run: `cargo test readme_gif -- --ignored`.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT};
use windows::Win32::UI::WindowsAndMessaging::{WM_CHAR, WM_KEYDOWN};

use super::actions::next;
use super::drop::support::Support;
use super::spec::{HeaderPos, LabelMode, PopupSpec};
use super::test_window::{TestPopup, DEMO};
use crate::forms::shot_util::out_dir;
use crate::icons::{shell_item_image, Wic};

const SCALE: f32 = 2.0;
const FRAME_MS: u64 = 33;

fn spec() -> PopupSpec {
    PopupSpec { title: "Development".into(), items: 0, columns: 3, header: Some(HeaderPos::Top), card: true, labels: LabelMode::Bottom, label_size: 12.0, sections: None }
}

fn folder(name: &str) -> PathBuf {
    let dir = out_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn save(popup: &TestPopup, dir: &std::path::Path, file: &str, now: Instant) {
    let image = popup.picture_at(true, SCALE, now);
    assert!(!image.is_blank(), "{file}");
    std::fs::write(dir.join(file), Wic::new().unwrap().encode_png(&image).unwrap()).unwrap();
}

#[test]
#[ignore = "writes GIF frames into tests/out"]
fn readme_gif_drop_frames() {
    const ITEMS: [(&str, &str, Support); 6] = [
        ("Paint", r"shell:AppsFolder\Microsoft.Paint_8wekyb3d8bbwe!App", Support::Can),
        ("Notepad", r"C:\Windows\System32\notepad.exe", Support::Cannot),
        ("Photos", r"shell:AppsFolder\Microsoft.Windows.Photos_8wekyb3d8bbwe!App", Support::Can),
        ("Calc", r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", Support::Cannot),
        ("Registry", r"C:\Windows\regedit.exe", Support::Unknown),
        ("Explorer", r"C:\Windows\explorer.exe", Support::Cannot),
    ];
    let items: Vec<(&str, &str)> = ITEMS.iter().map(|i| (i.0, i.1)).collect();
    let popup = TestPopup::new(spec(), &items);
    // Packaged apps have no file to read an icon from: ask the shell, as their shortcuts do
    let wic = Wic::new().unwrap();
    for slot in popup.cell.borrow_mut().slots.iter_mut().filter(|s| s.image.is_none()) {
        slot.image = shell_item_image(&wic, &slot.item.path, slot.key.2).ok().map(std::sync::Arc::new);
    }
    let missing: Vec<String> = popup.cell.borrow().slots.iter().filter(|s| s.image.is_none()).map(|s| s.item.title.clone()).collect();
    assert!(missing.is_empty(), "no icon: {missing:?}");
    let dir = folder("gif_drop");
    let now = Instant::now() + Duration::from_secs(1);
    save(&popup, &dir, "rest.png", now);
    {
        let mut w = popup.cell.borrow_mut();
        w.drag_enter(vec!["photo.png".into()]);
        w.set_drop_states(ITEMS.iter().map(|i| (i.1.to_string(), i.2)).collect());
    }
    save(&popup, &dir, "drag.png", now);
    let mut cells = String::new();
    for (i, item) in ITEMS.iter().enumerate() {
        let button = popup.cell.borrow().layout.cells[i].button;
        writeln!(cells, "{} {} {} {}", button.left * SCALE, button.top * SCALE, button.right * SCALE, button.bottom * SCALE).unwrap();
        if item.2 != Support::Cannot {
            popup.cell.borrow_mut().dropping.as_mut().unwrap().over = Some(i);
            save(&popup, &dir, &format!("over{i}.png"), now);
        }
    }
    std::fs::write(dir.join("cells.txt"), cells).unwrap();
    std::iter::from_fn(next).for_each(drop);
}

/// Records what each key does: `frames` morph frames, then a still held for `hold_ms`.
struct Take {
    popup: TestPopup,
    dir: PathBuf,
    list: String,
    count: usize,
}

impl Take {
    fn shot(&mut self, now: Instant, ms: u64, key: &str) {
        let file = format!("{:03}.png", self.count);
        save(&self.popup, &self.dir, &file, now);
        writeln!(self.list, "{file} {ms} {key}").unwrap();
        self.count += 1;
    }

    fn press(&mut self, msg: u32, code: usize, key: &str, hold_ms: u64) {
        // Past the previous morph in real time too, as the next one starts from where the field is
        std::thread::sleep(Duration::from_millis(250));
        let start = Instant::now();
        self.popup.send(msg, code, 0);
        for k in 1..=6 {
            self.shot(start + Duration::from_millis(k * FRAME_MS), FRAME_MS, key);
        }
        self.shot(start + Duration::from_secs(1), hold_ms, key);
    }
}

#[test]
#[ignore = "writes GIF frames into tests/out"]
fn readme_gif_search_frames() {
    let popup = TestPopup::new(spec(), &DEMO);
    let mut take = Take { popup, dir: folder("gif_search"), list: String::new(), count: 0 };
    take.shot(Instant::now(), 1100, "-");
    take.press(WM_CHAR, 'c' as usize, "C", 1100);
    take.press(WM_KEYDOWN, VK_RIGHT.0 as usize, "Right", 650);
    take.press(WM_KEYDOWN, VK_LEFT.0 as usize, "Left", 650);
    take.press(WM_KEYDOWN, VK_BACK.0 as usize, "Backspace", 700);
    take.press(WM_KEYDOWN, VK_ESCAPE.0 as usize, "Esc", 900);
    take.press(WM_CHAR, 'n' as usize, "N", 450);
    take.press(WM_CHAR, 'o' as usize, "O", 900);
    take.press(WM_KEYDOWN, VK_RETURN.0 as usize, "Enter", 450);
    std::fs::write(take.dir.join("list.txt"), &take.list).unwrap();
    std::iter::from_fn(next).for_each(drop);
}
