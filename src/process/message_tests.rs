use super::*;
use crate::config::embedded_app;

fn ipc() -> &'static IpcConfig {
    &embedded_app().ipc
}

#[test]
fn popup_round_trip() {
    let msg = Message::Popup { group: "Dev|Tools".into(), at: ClickPoint { x: -120, y: 1040 } };
    let text = msg.encode(ipc());
    assert_eq!(text, "Dev|Tools|-120,1040");
    assert_eq!(Message::decode(&text, ipc()), Some(msg));
}

#[test]
fn control_tokens_round_trip() {
    let edit = Message::ShowEdit { id: "12".into() };
    assert_eq!(edit.encode(ipc()), "__SHOW_EDIT__|12");
    assert_eq!(Message::decode("__SHOW_EDIT__|12", ipc()), Some(edit));
    assert_eq!(Message::decode("__SHOW_MAIN__", ipc()), Some(Message::ShowMain));
}

#[test]
fn decode_ignores_trailing_nul_and_rejects_garbage() {
    assert_eq!(Message::decode("__SHOW_MAIN__\0", ipc()), Some(Message::ShowMain));
    assert_eq!(Message::decode("NoCoords", ipc()), None);
    assert_eq!(Message::decode("Name|a,b", ipc()), None);
    assert_eq!(Message::decode("|1,2", ipc()), None);
    assert_eq!(Message::decode("__SHOW_EDIT__|", ipc()), None);
}

#[test]
fn utf16_payload_is_nul_terminated() {
    let wide = to_utf16("Ünï");
    assert_eq!(wide.last(), Some(&0));
    assert_eq!(String::from_utf16_lossy(&wide[..wide.len() - 1]), "Ünï");
}
