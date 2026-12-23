use super::frame::{Area, Frame, Target};
use super::input::Interaction;
use super::layout::{control_width, place_controls};
use super::screen::Event;
use super::spec::{Card, Control, Node};
use super::text_edit::{EditKey, TextFocus};
use crate::config::{embedded_app, FormsConfig};

fn cfg() -> FormsConfig {
    embedded_app().forms.clone()
}

fn card(title: &str, controls: Vec<Control>, reorder: Option<(u32, usize)>) -> Node {
    Node::Card(Card { title: title.into(), controls, reorder, ..Card::default() })
}

fn frame(body: Vec<Node>) -> Frame {
    Frame::build(vec![Node::Title("T".into())], body, vec![], (600.0, 400.0), &cfg())
}

#[test]
fn controls_are_right_aligned_and_wide_text_fills() {
    let c = cfg();
    let controls = vec![
        Control::Text { id: 1, text: String::new(), placeholder: String::new(), wide: true },
        Control::IconButton { id: 2, glyph: super::Glyph::Add },
    ];
    let (boxes, left) = place_controls(&controls, 10.0, 500.0, 50.0, &c);
    assert_eq!(boxes[1].rect.right, 500.0);
    assert_eq!(boxes[1].rect.width(), c.icon_button);
    assert_eq!(boxes[0].rect.left, 10.0);
    assert_eq!(left, 10.0);
    assert!(control_width(&controls[0], &c).is_none());
}

#[test]
fn segmented_parts_tile_the_control() {
    let c = cfg();
    let seg = vec![Control::Segmented { id: 1, labels: vec!["A".into(), "Bbb".into()], selected: Some(0), enabled: true }];
    let (boxes, _) = place_controls(&seg, 0.0, 300.0, 20.0, &c);
    let parts = &boxes[0].parts;
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].left, boxes[0].rect.left);
    assert!((parts[1].right - boxes[0].rect.right).abs() < 0.01);
}

#[test]
fn click_activates_toggle_and_segment_but_not_disabled() {
    let body = vec![card("a", vec![Control::Toggle { id: 7, on: false, enabled: true }], None), card("b", vec![Control::Toggle { id: 8, on: false, enabled: false }], None)];
    let f = frame(body);
    let mut inter = Interaction::default();
    let click = |inter: &mut Interaction, node: usize| {
        let r = f.body.boxes[node].controls[0].rect;
        let (x, y) = (r.center_x(), r.center_y() + f.viewport.top);
        inter.mouse_down(&f, x, y);
        inter.mouse_up(&f, x, y)
    };
    assert_eq!(click(&mut inter, 0), Some(Event::Activate { id: 7, option: 0 }));
    assert_eq!(click(&mut inter, 1), None);
}

#[test]
fn dragging_a_card_reorders_within_its_list() {
    let body: Vec<Node> = (0..3).map(|i| card(&i.to_string(), vec![], Some((1, i)))).collect();
    let f = frame(body);
    let mut inter = Interaction::default();
    let first = f.body.boxes[0].rect;
    let last = f.body.boxes[2].rect;
    let top = f.viewport.top;
    inter.mouse_down(&f, first.center_x(), first.center_y() + top);
    assert_eq!(inter.mouse_move(&f, first.center_x(), last.bottom + top - 1.0, cfg().drag_threshold), None);
    assert_eq!(inter.mouse_up(&f, first.center_x(), last.bottom + top - 1.0), Some(Event::Reorder { list: 1, from: 0, to: 2 }));
}

#[test]
fn leading_drag_out_reports_the_card() {
    let mut c = Card { title: "g".into(), reorder: Some((1, 4)), drag_out: true, ..Card::default() };
    c.leading = Some(super::Leading::Glyph(super::Glyph::Apps));
    let f = frame(vec![Node::Card(c)]);
    let lead = f.body.boxes[0].leading.unwrap();
    let mut inter = Interaction::default();
    let y = lead.center_y() + f.viewport.top;
    inter.mouse_down(&f, lead.center_x(), y);
    assert_eq!(f.hit(lead.center_x(), y, 0.0).map(|h| h.target), Some(Target::Leading));
    assert_eq!(inter.mouse_move(&f, lead.center_x() + 20.0, y, cfg().drag_threshold), Some(Event::DragOut { list: 1, index: 4 }));
}

#[test]
fn scroll_is_clamped_and_header_is_fixed() {
    let body: Vec<Node> = (0..40).map(|i| card(&i.to_string(), vec![], None)).collect();
    let f = frame(body);
    let mut inter = Interaction::default();
    inter.wheel(&f, -1000.0, 48.0);
    assert_eq!(inter.scroll, f.max_scroll());
    assert_eq!(f.hit(100.0, 30.0, inter.scroll).map(|h| h.area), Some(Area::Header));
}

#[test]
fn text_editing_on_char_boundaries() {
    let mut t = TextFocus::at_end(1, "aç");
    assert_eq!(t.insert("aç", "b\n"), "açb");
    assert_eq!(t.key("açb", EditKey::Backspace), Some("aç".into()));
    t.key("aç", EditKey::Home);
    assert_eq!(t.key("aç", EditKey::Delete), Some("ç".into()));
    assert_eq!(t.key("ç", EditKey::Left), None);
}

#[test]
fn dragging_items_across_bands_and_activating_swatches() {
    let header = |band: usize| {
        Node::Card(Card {
            title: format!("Band {band}"),
            band: Some((10, band)),
            band_header: true,
            ..Card::default()
        })
    };
    let item = |idx: usize, band: usize| {
        Node::Card(Card {
            title: format!("Item {idx}"),
            reorder: Some((10, idx)),
            band: Some((10, band)),
            indent: true,
            ..Card::default()
        })
    };
    let swatch = Node::Card(Card {
        controls: vec![Control::Swatches { id: 99, colors: vec![None, Some(crate::config::RgbaColor::from_hex("#5B8DEF").unwrap())], selected: 0 }],
        ..Card::default()
    });
    let f = frame(vec![header(0), item(0, 0), header(1), swatch, header(2), item(1, 2)]);
    let top = f.viewport.top;
    let mut inter = Interaction::default();
    let from = f.body.boxes[1].rect;
    let empty_header = f.body.boxes[2].rect;
    inter.mouse_down(&f, from.center_x(), from.center_y() + top);
    inter.mouse_move(&f, empty_header.center_x(), empty_header.center_y() + top, cfg().drag_threshold);
    assert_eq!(
        inter.mouse_up(&f, empty_header.center_x(), empty_header.center_y() + top),
        Some(Event::MoveToBand { list: 10, from: 0, band: 1, slot: usize::MAX })
    );
    let sw = f.body.boxes[3].controls[0].parts[1];
    inter.mouse_down(&f, sw.center_x(), sw.center_y() + top);
    assert_eq!(inter.mouse_up(&f, sw.center_x(), sw.center_y() + top), Some(Event::Activate { id: 99, option: 1 }));
    let back = f.body.boxes[5].rect;
    let top_header = f.body.boxes[0].rect;
    inter.mouse_down(&f, back.center_x(), back.center_y() + top);
    inter.mouse_move(&f, top_header.center_x(), top_header.center_y() + top, cfg().drag_threshold);
    assert_eq!(
        inter.mouse_up(&f, top_header.center_x(), top_header.center_y() + top),
        Some(Event::MoveToBand { list: 10, from: 1, band: 0, slot: 0 })
    );
}

#[test]
fn color_picker_follows_the_pointer_and_clamps_outside() {
    let hsv = crate::ui_common::hsv::Hsv::default();
    let f = frame(vec![Node::Card(Card { controls: vec![Control::ColorPicker { id: 7, hsv }], ..Card::default() })]);
    let top = f.viewport.top;
    let [field, bar] = f.body.boxes[0].controls[0].parts[..] else { panic!("two parts") };
    assert!(f.body.boxes[0].rect.top < field.top && bar.bottom < f.body.boxes[0].rect.bottom, "the card grows with the picker");
    let mut inter = Interaction::default();
    let Some(Event::Pick { id: 7, part: 0, x, y }) = inter.mouse_down(&f, field.center_x(), field.center_y() + top) else { panic!("press picks") };
    assert!((x - 0.5).abs() < 0.01 && (y - 0.5).abs() < 0.01);
    let far = inter.mouse_move(&f, field.right + 500.0, field.top + top - 500.0, cfg().drag_threshold);
    assert_eq!(far, Some(Event::Pick { id: 7, part: 0, x: 1.0, y: 0.0 }), "stays on the field while held");
    assert_eq!(inter.mouse_up(&f, bar.center_x(), bar.center_y() + top), None);
    assert_eq!(inter.mouse_move(&f, bar.center_x(), bar.center_y() + top, cfg().drag_threshold), None, "released");
    assert!(matches!(inter.mouse_down(&f, bar.left, bar.center_y() + top), Some(Event::Pick { id: 7, part: 1, .. })));
}
