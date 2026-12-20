use super::*;

#[test]
fn lparam_decodes_mouse_messages() {
    assert_eq!(TrayEvent::from_lparam(WM_LBUTTONUP as isize), Some(TrayEvent::Click));
    assert_eq!(TrayEvent::from_lparam(WM_LBUTTONDBLCLK as isize), Some(TrayEvent::DoubleClick));
    assert_eq!(TrayEvent::from_lparam(WM_RBUTTONUP as isize), Some(TrayEvent::Menu));
    assert_eq!(TrayEvent::from_lparam(0x0200), None);
}
