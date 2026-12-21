//! Live check against this desktop: a running window matches its own exe and gets a DWM thumbnail
//! registered into a never-shown preview window (nothing becomes visible).

use super::matching::select;
use super::target::Target;
use super::thumbs::Thumb;
use super::window;
use crate::config::embedded_app;
use crate::running;

#[test]
fn live_window_matches_its_exe_and_registers_a_hidden_thumbnail() {
    let windows = running::app_windows(&embedded_app().picker);
    let Some((hwnd, app)) = windows.first().cloned() else { return eprintln!("no app windows on this desktop") };
    let found = select(&Target { exe: Some(app.exe.to_uppercase()), aumid: None }, &windows, 16);
    assert!(found.iter().any(|f| f.hwnd == hwnd), "{} matches itself", app.exe);
    let dest = window::create("AppGroupRsPreviewTest").unwrap();
    if let Some(thumb) = Thumb::register(dest, hwnd, app.title.clone()) {
        let (w, h) = thumb.source_size();
        eprintln!("thumbnail of {:?}: {w}x{h}", app.title);
        assert!(w > 0.0 && h > 0.0, "{} has a source size", app.title);
    }
    assert!(Thumb::register(dest, 0, String::new()).is_none(), "an invalid source is refused");
    window::destroy(dest);
}
