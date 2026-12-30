use super::*;
use crate::app::{LabApp, egui, have_test_packs, install_cjk_font, resource_root};
use eframe::App;
use egui::{Context, Event, FullOutput, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

#[test]
fn bindings_are_unique_round_trip_and_reject_ambiguous_files() {
    let file = std::env::temp_dir().join(format!("lab-keys-{}.json", std::process::id()));
    assert!(!file.exists());
    let mut keys = Keymap::load(&file).unwrap();
    assert_eq!(keys, Keymap::default());
    for &key in Key::ALL.iter().filter(|&&k| allowed(k)) {
        assert_eq!(Key::from_name(key.name()), Some(key));
        assert!(crate::app::hud::key_cap(caption(key)).chars().count() <= 4);
    }
    for k in [
        Key::K,
        Key::F2,
        Key::F5,
        Key::Escape,
        Key::Enter,
        Key::Tab,
        Key::SuperLeft,
        Key::Backspace,
    ] {
        assert!(!keys.bind(Key::A, k));
    }
    assert!(keys.bind(Key::ArrowRight, Key::D));
    assert!(keys.bind(Key::J, Key::Num1));
    assert!(keys.bind(Key::Q, Key::Space));
    assert_eq!(keys.slot_for(Key::ArrowRight), Some(9));
    assert_eq!(keys.logical(Key::J), None);
    assert_eq!(keys.label(Key::Space), "Q");
    assert_eq!(keys.slot_label(0), "空格");
    for (logical, actual) in keys.pairs() {
        assert_eq!(keys.logical(actual), Some(logical));
    }
    assert_eq!(event_key(Key::Questionmark, Some(Key::Slash)), Key::Slash);
    keys.save(&file).unwrap();
    assert_eq!(Keymap::load(&file).unwrap(), keys);
    let valid = fs::read(&file).unwrap();
    let mut old: Saved = serde_json::from_slice(&valid).unwrap();
    old.version = 1;
    old.bindings.remove("ShiftLeft").unwrap();
    write_settings(&file, &old).unwrap();
    assert_eq!(Keymap::load(&file).unwrap(), keys);
    for invalid in ["X", "F1", "not-a-key"] {
        let mut saved: Saved = serde_json::from_slice(&valid).unwrap();
        saved.bindings.insert("D".into(), invalid.into());
        write_settings(&file, &saved).unwrap();
        assert!(Keymap::load(&file).is_err());
    }
    fs::remove_file(file).unwrap();
}

fn key(k: Key, pressed: bool) -> Event {
    Event::Key {
        key: k,
        physical_key: Some(k),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn tap(k: Key) -> Vec<Event> {
    vec![key(k, true), key(k, false)]
}

fn modified(k: Key, pressed: bool, mods: Modifiers) -> Event {
    Event::Key {
        key: k,
        physical_key: Some(k),
        pressed,
        repeat: false,
        modifiers: mods,
    }
}

#[test]
fn left_and_right_shift_share_only_the_default_action() {
    let mut keys = Keymap::default();
    let mut held = HeldModifiers::default();
    let l = Key::ShiftLeft;
    let r = Key::ShiftRight;
    assert_eq!(held.route(&keys, r, true), Some(l));
    assert_eq!(held.route(&keys, l, true), None);
    assert_eq!(held.route(&keys, r, false), None);
    assert_eq!(held.route(&keys, l, false), Some(l));
    assert!(keys.bind(Key::Q, r));
    assert_eq!(held.route(&keys, l, true), Some(l));
    assert_eq!(held.route(&keys, r, true), Some(Key::Q));
    assert_eq!(held.route(&keys, l, false), Some(l));
    assert_eq!(held.route(&keys, r, false), Some(Key::Q));
}

struct Harness {
    ctx: Context,
    app: LabApp,
}

impl Harness {
    fn frame(&mut self, events: Vec<Event>) -> FullOutput {
        let mut output = self.ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 540.))),
                events,
                ..Default::default()
            },
            |ui| self.app.ui(ui, &mut eframe::Frame::_new_kittest()),
        );
        output.textures_delta.clear();
        output
    }

    fn click(&mut self, label: &str) {
        let page = self.frame(vec![]);
        let pos = page
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}"));
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }
}

#[test]
fn six_modifiers_record_as_single_keys_and_keep_their_side_after_save() {
    if !have_test_packs(&resource_root()) {
        return;
    }
    let mut h = Harness {
        ctx: Context::default(),
        app: LabApp::load(true, false).unwrap(),
    };
    install_cjk_font(&h.ctx);
    let path = std::env::temp_dir().join(format!("lab-modifiers-{}.json", std::process::id()));
    assert!(!path.exists());
    h.app.key_path = path.clone();
    h.app.layout_path = None;
    h.frame(tap(Key::F2));
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    for ((k, mods), slot) in [
        (Key::ShiftLeft, Modifiers::SHIFT),
        (Key::ShiftRight, Modifiers::SHIFT),
        (Key::ControlLeft, ctrl),
        (Key::ControlRight, ctrl),
        (Key::AltLeft, Modifiers::ALT),
        (Key::AltRight, Modifiers::ALT),
    ]
    .into_iter()
    .zip(KEYS)
    {
        h.click(slot.name());
        h.frame(vec![Event::ModifiersChanged(mods), modified(k, true, mods)]);
        h.frame(vec![
            Event::ModifiersChanged(Modifiers::NONE),
            key(k, false),
        ]);
    }
    h.click("保存并应用");
    let saved = Keymap::load(&path).unwrap();
    assert_eq!(saved, h.app.practice.keys);
    assert_eq!(saved.logical(Key::Q), Some(Key::ShiftLeft));
    for (i, k) in MODIFIERS.into_iter().enumerate() {
        assert_eq!(saved.slot_for(k), Some(i));
    }
    let hp = h.app.practice.session.world().actor().hp;
    h.frame(vec![
        Event::ModifiersChanged(Modifiers::SHIFT),
        modified(Key::ShiftLeft, true, Modifiers::SHIFT),
    ]);
    let world = h.app.practice.session.world();
    assert_eq!(world.active().unwrap().skill(), 46);
    assert_eq!(world.actor().hp, hp);
    assert!(!world.held("shift") && world.held("A"));
    h.frame(vec![
        Event::ModifiersChanged(Modifiers::NONE),
        key(Key::ShiftLeft, false),
    ]);
    assert!(!h.app.practice.session.world().held("A"));
    h.frame(tap(Key::F5));
    h.frame(vec![key(Key::Q, true)]);
    assert!(h.app.practice.session.world().held("shift"));
    fs::remove_file(path).unwrap();
}

#[test]
fn editor_owns_the_frame_until_saved_or_discarded() {
    if !have_test_packs(&resource_root()) {
        return;
    }
    let mut h = Harness {
        ctx: Context::default(),
        app: LabApp::load(true, false).unwrap(),
    };
    install_cjk_font(&h.ctx);
    let file = std::env::temp_dir().join(format!("lab-editor-{}.json", std::process::id()));
    assert!(!file.exists());
    h.app.key_path = file.clone();
    h.app.layout_path = None;
    let original = h.app.shortcuts.clone();
    h.frame(vec![key(Key::ArrowRight, true)]);
    assert!(h.app.practice.session.world().held("right"));
    h.frame(vec![key(Key::A, true), key(Key::F2, true)]);
    assert!(h.app.key_editor.is_some());
    assert!(!h.app.practice.session.world().held("right"));
    h.frame(vec![
        key(Key::A, false),
        key(Key::F2, false),
        key(Key::ArrowRight, false),
    ]);
    h.click("向左");
    for k in [Key::F1, Key::K, Key::F3, Key::F4, Key::F5] {
        h.frame(tap(k));
    }
    assert!(!h.app.show_debug && !h.app.show_catalog);
    assert!(!h.app.practice.guided && !h.app.practice.paused);
    h.frame(tap(Key::A));
    assert!(h.app.practice.session.world().active().is_none());
    assert_eq!(h.app.practice.keys, Keymap::default());
    assert!(!file.exists());
    h.click("保存并应用");
    assert!(h.app.key_editor.is_none());
    let saved = Keymap::load(&file).unwrap();
    assert_eq!(saved.logical(Key::A), Some(Key::ArrowLeft));
    assert_eq!(saved, h.app.practice.keys);
    h.frame(vec![key(Key::A, true)]);
    assert!(h.app.practice.session.world().held("left"));
    h.frame(vec![key(Key::A, false)]);
    h.click("F2  键位");
    h.click("恢复默认键位");
    h.click("跳跃");
    h.frame(tap(Key::Escape));
    assert!(h.app.key_editor.is_some());
    h.frame(vec![
        Event::ModifiersChanged(Modifiers::SHIFT),
        key(Key::ShiftLeft, true),
        key(Key::Escape, true),
        key(Key::Q, true),
    ]);
    assert!(h.app.key_editor.is_none());
    h.frame(vec![key(Key::Escape, false), key(Key::Q, false)]);
    assert!(!h.app.practice.session.world().held("shift"));
    assert!(h.app.practice.session.world().active().is_none());
    assert_eq!(h.app.practice.keys, saved);
    h.frame(vec![
        key(Key::ShiftLeft, false),
        Event::ModifiersChanged(Modifiers::NONE),
    ]);
    h.frame(tap(Key::F2));
    h.click("恢复默认键位");
    h.app.key_path = file.join("missing.json");
    h.click("保存并应用");
    assert!(h.app.key_editor.is_some());
    assert_eq!(h.app.practice.keys, saved);
    assert_eq!(Keymap::load(&file).unwrap(), saved);
    h.app.key_path = file.clone();
    h.click("保存并应用");
    assert_eq!(Keymap::load(&file).unwrap(), Keymap::default());
    h.frame(tap(Key::K));
    h.click("F2  键位");
    h.click("Q");
    h.frame(tap(Key::Space));
    h.click("保存并应用");
    assert!(h.app.show_catalog && h.app.key_editor.is_none());
    assert_eq!(h.app.practice.keys.slot_for(Key::Space), Some(0));
    assert_eq!(h.app.practice.keys.logical(Key::Q), Some(Key::Space));
    assert_eq!(h.app.shortcuts, original);
    h.frame(tap(Key::K));
    h.frame(vec![key(Key::Space, true)]);
    assert_eq!(h.app.practice.session.world().active().unwrap().skill(), 46);
    assert!(h.app.practice.session.world().held("A"));
    h.frame(tap(Key::F2));
    assert!(!h.app.practice.session.world().held("A"));
    h.click("取消  Esc");
    assert_eq!(Keymap::load(&file).unwrap(), h.app.practice.keys);
    fs::remove_file(file).unwrap();
}
