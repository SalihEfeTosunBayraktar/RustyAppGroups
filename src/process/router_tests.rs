use super::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<Vec<String>>>);

impl PopupHost for Recorder {
    fn show_popup(&mut self, group: &str, at: ClickPoint) {
        self.0.borrow_mut().push(format!("popup {group} {},{}", at.x, at.y));
    }
}
impl MainHost for Recorder {
    fn show_main(&mut self) {
        self.0.borrow_mut().push("main".into());
    }
}
impl EditorHost for Recorder {
    fn show_editor(&mut self, group_id: &str) {
        self.0.borrow_mut().push(format!("edit {group_id}"));
    }
}

#[test]
fn each_message_reaches_its_host() {
    let log = Recorder::default();
    let mut router = Router::new(log.clone(), log.clone(), log.clone());
    router.dispatch(&Message::Popup { group: "A".into(), at: ClickPoint { x: 1, y: 2 } });
    router.dispatch(&Message::ShowEdit { id: "5".into() });
    router.dispatch(&Message::ShowMain);
    assert_eq!(*log.0.borrow(), vec!["popup A 1,2", "edit 5", "main"]);
}
