use super::*;
use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use shortcuts::KEYS;

mod infighter;

struct Harness {
    context: Context,
    resources: ResourceLibrary,
    icons: hud::Icons,
    game: Practice,
    book: Book,
    shortcuts: Shortcuts,
    size: f32,
}
impl Harness {
    fn new() -> Option<Self> {
        let root = resource_root();
        if !have_test_packs(&root) {
            return None;
        }
        let shortcuts = Shortcuts::default();
        let book = Book::new(shortcuts.bar(shortcuts.last).primary().unwrap());
        Some(Self {
            context: Context::default(),
            resources: test_library(&root),
            game: Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap(),
            icons: Default::default(),
            book,
            shortcuts,
            size: 1.,
        })
    }
    fn frame(&mut self, events: Vec<Event>) -> Change {
        self.draw(events).0
    }
    fn draw(&mut self, events: Vec<Event>) -> (Change, egui::FullOutput) {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1700., 956.) * self.size);
        let mut result = Change::default();
        let mut output = self.context.run_ui(
            RawInput {
                screen_rect: Some(rect),
                events,
                ..Default::default()
            },
            |ui| {
                let mut board = Board::new(ui, rect, &self.resources, &mut self.icons);
                result = self
                    .book
                    .show(&mut board, &mut self.game, &mut self.shortcuts, None);
            },
        );
        output.textures_delta.clear();
        (result, output)
    }
    fn pointer(&mut self, position: Pos2, press: Option<bool>, button: PointerButton) -> Change {
        let pos = position * self.size;
        let mut events = vec![Event::PointerMoved(pos)];
        if let Some(pressed) = press {
            events.push(Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            });
        }
        self.frame(events)
    }
    fn click(&mut self, at: Pos2, button: PointerButton) -> Change {
        self.pointer(at, None, button);
        self.pointer(at, Some(true), button);
        self.pointer(at, Some(false), button)
    }
    fn drag(&mut self, from: Pos2, to: Pos2) -> Change {
        let left = PointerButton::Primary;
        self.pointer(from, None, left);
        self.pointer(from, Some(true), left);
        self.pointer(from + vec2(16., 7.), None, left);
        self.pointer(to, None, left);
        self.pointer(to, Some(false), left)
    }
    fn choose(&mut self, job: ProfessionKey) -> Change {
        self.click(pos2(380., 80.), PointerButton::Primary);
        let (_, page) = self.draw(vec![]);
        let id = format!("{}:{}", job.job, job.branch);
        let at = page
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == id => {
                    Some(t.visual_bounding_rect().center() / self.size)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing profession {id}"));
        let change = self.click(at, PointerButton::Primary);
        assert!(self.book.picker.is_none());
        assert_eq!(self.book.selected.key.profession(), job);
        change
    }
    fn select(&mut self, key: SkillKey) {
        assert_eq!(self.book.selected.key.profession(), key.profession());
        let skill = six_profession_catalog().find(key).unwrap();
        self.book.kind = if skill.kind == SkillKind::Active {
            CatalogKindFilter::Active
        } else {
            CatalogKindFilter::Passive
        };
        self.book.pick(skill, self.shortcuts.bar(key.profession()));
        assert_eq!(self.book.selected.key, key);
    }
    fn choose_skill(&mut self, key: SkillKey) -> Change {
        let change = self.choose(key.profession());
        self.select(key);
        change
    }
    // Locate the actual card in the rendered grid so a drag still exercises
    // hit testing and scrolling with all the surrounding skills present.
    fn card(&mut self, key: SkillKey) -> Pos2 {
        let skill = six_profession_catalog().find(key).unwrap();
        let cursor = pos2(410., 340.) * self.size;
        self.frame(vec![Event::PointerMoved(cursor)]);
        for _ in 0..6 {
            let (_, output) = self.draw(vec![]);
            for shape in &output.shapes {
                let egui::Shape::Text(t) = &shape.shape else {
                    continue;
                };
                let pos = t.visual_bounding_rect().center() / self.size;
                if t.galley.text() == skill.name && pos.x < 1120. && (196. ..678.).contains(&pos.y)
                {
                    return pos;
                }
            }
            self.frame(vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., -400. * self.size),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: Default::default(),
            }]);
            for _ in 0..30 {
                self.frame(vec![]);
            }
        }
        panic!("missing card {key}");
    }
}

fn tap(key: egui::Key) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        })
        .to_vec()
}

fn contains_text(output: &egui::FullOutput, label: &str) -> bool {
    output.shapes.iter().any(|shape| {
        matches!(
            &shape.shape, egui::Shape::Text(t) if t.galley.text().contains(label)
        )
    })
}

#[test]
fn modifier_slots_keep_their_side_and_shift_help_follows_its_binding() {
    use egui::{Key, Modifiers};
    let Some(mut h) = Harness::new() else { return };
    install_cjk_font(&h.context);
    h.size = 960. / 1700.;
    h.select(BLOOD_SWORD_KEY);
    let job = BLOOD_SWORD_KEY.profession();
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    for (index, (key, mods, label, cap)) in [
        (Key::ShiftLeft, Modifiers::SHIFT, "左Shift", "LShf"),
        (Key::ShiftRight, Modifiers::SHIFT, "右Shift", "RShf"),
        (Key::ControlLeft, ctrl, "左Ctrl", "LCtl"),
        (Key::ControlRight, ctrl, "右Ctrl", "RCtl"),
        (Key::AltLeft, Modifiers::ALT, "左Alt", "LAlt"),
        (Key::AltRight, Modifiers::ALT, "右Alt", "RAlt"),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(h.game.keys.bind(KEYS[index], key));
        let mut events = tap(key);
        if let Event::Key { modifiers, .. } = &mut events[0] {
            *modifiers = mods;
        }
        assert!(h.frame(events).save, "{label}");
        assert_eq!(h.shortcuts.bar(job).index(BLOOD_SWORD_KEY), Some(index));
        let (_, page) = h.draw(vec![]);
        assert!(contains_text(&page, &format!("已装入  {label}")));
        assert!(contains_text(&page, cap));
        assert!(h.game.session.world().active().is_none());
    }
    assert!(h.game.keys.bind(Key::ShiftLeft, Key::B));
    assert!(h.game.keys.bind(Key::ArrowDown, Key::S));
    assert_eq!(
        hud::input_text("Shift 格挡，↓+Shift，Shifted", &h.game.keys),
        "B 格挡，S+B，Shifted"
    );
}

#[test]
fn remapped_slots_and_commands_match_the_book_and_practice_hud() {
    use egui::Key;
    let Some(mut h) = Harness::new() else { return };
    install_cjk_font(&h.context);
    for (logical, key) in [
        (Key::ArrowLeft, Key::A),
        (Key::ArrowRight, Key::D),
        (Key::Z, Key::Q),
        (Key::X, Key::C),
        (Key::Q, Key::Home),
    ] {
        assert!(h.game.keys.bind(logical, key));
    }
    let job = BLOOD_SWORD_KEY.profession();
    let original = h.shortcuts.clone();
    h.select(BLOOD_SWORD_KEY);
    h.frame(vec![]);
    assert!(!h.frame(tap(Key::Q)).save);
    assert_eq!(h.shortcuts, original);
    assert!(h.frame(tap(Key::Home)).save);
    assert_eq!(h.shortcuts.bar(job).index(BLOOD_SWORD_KEY), Some(0));
    let (_, page) = h.draw(vec![]);
    for expected in ["已装入  Home", "Home 突刺", "A A D + Q"] {
        assert!(contains_text(&page, expected), "{expected}");
    }
    h.click(pos2(380., 80.), PointerButton::Primary);
    assert!(!h.frame(tap(Key::ArrowLeft)).save);
    assert_eq!(h.shortcuts.bar(job).index(BLOOD_SWORD_KEY), Some(0));
    assert!(h.book.dismiss_picker());
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1700., 956.));
    let out = h.context.run_ui(
        RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ui| {
            Board::new(ui, rect, &h.resources, &mut h.icons).live(
                &mut h.game,
                h.shortcuts.bar(job),
                None,
            );
        },
    );
    for expected in [
        "F2  键位",
        "双击 A / D",
        "C 普攻",
        "X 跳跃",
        "A A D + Q",
        "Home",
    ] {
        assert!(contains_text(&out, expected), "{expected}");
    }
    assert!(h.game.session.world().active().is_none());
}

#[test]
fn unbound_skill_shows_its_command_alongside_the_link_and_variant_controls() {
    let Some(mut h) = Harness::new() else { return };
    install_cjk_font(&h.context);
    let key = SkillKey::new(0, 3, 79);
    let command = commands::label(key, &h.game.keys).unwrap();
    let bar = h.shortcuts.bar_mut(key.profession());
    let slot = bar.index(key).unwrap();
    assert!(bar.clear(slot));
    h.select(key);
    for scale in [1., 960. / 1700.] {
        h.size = scale;
        let (change, page) = h.draw(vec![]);
        assert!(!change.save && !change.enter);
        assert!(contains_text(&page, "无需配栏"));
        assert!(contains_text(&page, "Z  血气爆发"));
        assert!(contains_text(&page, "VP1"));
        assert!(page.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Text(t) if t.galley.text().contains(&command)
                && t.pos.x > 1260. * scale
                && t.pos.y > 222. * scale
                && t.pos.y + t.galley.size().y < 291. * scale
        )));
        assert_eq!(h.shortcuts.bar(key.profession()).index(key), None);
        assert!(h.game.session.world().active().is_none());
    }
}

#[test]
fn practice_shows_the_selected_command_and_the_hovered_shortcut_command() {
    let Some(mut h) = Harness::new() else { return };
    install_cjk_font(&h.context);
    h.context.global_style_mut(|style| {
        style.interaction.tooltip_delay = 0.;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let bar = h.shortcuts.bar(BLOOD_SWORD_KEY.profession());
    let current = hud::command(h.game.selected(), &h.game.keys).unwrap();
    let hovered = hud::command(bar.slots[6].unwrap().skill(), &h.game.keys).unwrap();
    assert!(hovered.contains("空格"));
    assert_ne!(current, hovered);
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1700., 956.));
    for _ in 0..5 {
        let mut out = h.context.run_ui(
            RawInput {
                screen_rect: Some(rect),
                events: vec![Event::PointerMoved(pos2(1030., 850.))],
                ..Default::default()
            },
            |ui| {
                Board::new(ui, rect, &h.resources, &mut h.icons).live(&mut h.game, bar, None);
            },
        );
        out.textures_delta.clear();
        assert!(contains_text(&out, &current));
        assert!(contains_text(&out, "F4  暂停") && contains_text(&out, "F5  重置"));
        if contains_text(&out, &hovered) {
            assert_eq!(h.game.selected().key(), BLOOD_SWORD_KEY);
            assert!(h.game.session.world().active().is_none());
            return;
        }
    }
    panic!("missing shortcut tooltip for {hovered}");
}

#[test]
fn trial_reasons_distinguish_attempts_and_leave_unknown_states_alone() {
    use serde_json::json;
    for (state, expected) in [
        ("no-action", "未见本体施放或代放"),
        ("needs-longer-window", "完整收招"),
        ("incomplete-device", "退场"),
        ("invisible-device", "未见装置动画"),
        ("incomplete-record", "采样不完整"),
        ("only-idle", "只观察到待机动画"),
    ] {
        assert!(
            trial_reason(&json!({"trial_state":state}))
                .unwrap()
                .contains(expected)
        );
    }
    assert_eq!(trial_reason(&json!({})), None);
    assert_eq!(trial_reason(&json!({"trial_state":"other"})), None);
}

#[test]
fn trial_observations_only_show_recorded_conditions_and_known_gaps() {
    use serde_json::json;
    assert_eq!(observation_labels(&json!(null), 0), (None, vec![]));
    let preset = json!({"empty":{"options":{"variant":0}},"gaps":["target"]});
    assert!(observation_labels(&preset, 0).0.is_some());
    assert_eq!(observation_labels(&preset, 1), (None, vec!["目标归属"]));
    assert_eq!(
        observation_labels(&json!({"empty":true,"device":[],"gaps":"attack"}), 0),
        (None, vec![])
    );
    assert_eq!(
        observation_labels(&json!({"empty":{}}), 0).0,
        Some("另有独立空场实测")
    );
    let (scope, gaps) = observation_labels(
        &json!({
            "empty":{}, "device":{},
            "gaps":["target","visual","unknown","attack","lifetime","summon","visual",null]
        }),
        0,
    );
    assert_eq!(scope, Some("本体待机，物件施放  ·  另有独立空场实测"));
    assert_eq!(
        gaps,
        ["部分判定", "部分特效", "持续时间", "召唤物外观", "目标归属"]
    );
}

#[test]
fn trial_notes_fit_above_the_buttons_and_identify_observed_devices() {
    let Some(mut h) = Harness::new() else { return };
    install_cjk_font(&h.context);
    let observation = serde_json::json!({
        "empty":{}, "device":{}, "gaps":["attack","visual","lifetime","summon","target"]
    });
    for scale in [1., 960. / 1700.] {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1700., 956.) * scale);
        let mut out = h.context.run_ui(
            RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ui| {
                let board = Board::new(ui, rect, &h.resources, &mut h.icons);
                operation_notes(
                    &board,
                    "按 W 施放。\n等级和形态沿用试玩预设。\n仅统计接触次数，伤害待核。".into(),
                    1,
                    None,
                    &observation,
                    0,
                );
            },
        );
        out.textures_delta.clear();
        let mut labels = Vec::new();
        for shape in &out.shapes {
            if let egui::Shape::Text(t) = &shape.shape {
                let end = t.pos + t.galley.size();
                assert!(
                    end.x <= 1550. * scale && end.y < 630. * scale,
                    "{}",
                    t.galley.text()
                );
                labels.push(t.galley.text());
            }
        }
        assert!(labels.contains(&"部分判定、部分特效、持续时间"));
        assert!(labels.contains(&"召唤物外观、目标归属"));
    }
    for s in six_profession_catalog()
        .skills()
        .filter(|s| {
            s.manifest["observation"]["device"].is_object()
                && h.game.supports(Binding::default_for(s))
        })
        .take(2)
        .collect::<Vec<_>>()
    {
        h.choose_skill(s.key());
        let (_, page) = h.draw(vec![]);
        assert!(
            page.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Text(t) if t.galley.text().contains("本体待机，物件施放"))),
            "{}",
            s.key()
        );
        eprintln!("device label {}", s.key());
    }
}

#[test]
fn long_names_fit_on_cards_and_requirements_are_distinct_from_skill_levels() {
    let Some(mut h) = Harness::new() else { return };
    install_cjk_font(&h.context);
    for scale in [1., 960. / 1700.] {
        h.size = scale;
        let longest = six_profession_catalog().professions.iter().filter_map(|p| {
            p.skills
                .iter()
                .filter(|s| !s.is_legacy())
                .max_by_key(|s| s.name.chars().count())
        });
        for s in dnf_skills::catalog::legacy_catalog()
            .skills()
            .filter(|s| s.name.chars().count() > 8)
            .chain(longest)
        {
            h.book = Book::new(Binding::default_for(s));
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(1700., 956.) * scale);
            let output = h.context.run_ui(
                RawInput {
                    screen_rect: Some(rect),
                    ..Default::default()
                },
                |ui| {
                    let mut board = Board::new(ui, rect, &h.resources, &mut h.icons);
                    let bar = h.shortcuts.bar_mut(s.key().profession());
                    h.book.grid(&mut board, &[s], bar, &h.game);
                    h.book
                        .details(&mut board, bar, &mut h.game, &mut Change::default());
                },
            );
            let mut name = false;
            let mut required = false;
            let mut level = false;
            for shape in &output.shapes {
                let egui::Shape::Text(text) = &shape.shape else {
                    continue;
                };
                let label = text.galley.text();
                if text.pos.x < 365. * scale && text.pos.y > 190. * scale {
                    if label == s.name {
                        assert!(text.galley.size().x <= 163. * scale, "{label}");
                        name = true;
                    }
                    required |= label.contains(&requirement(s));
                } else {
                    let shown = s
                        .learned_level()
                        .map_or_else(|| "未知".into(), |level| level.to_string());
                    level |= label.contains(&format!("技能等级 {shown}"));
                }
            }
            assert!(
                name && required && level,
                "{} {name} {required} {level}",
                s.name
            );
        }
    }
}

#[test]
fn actual_pointer_drag_from_grid_then_swap_and_clear_never_casts() {
    let Some(mut h) = Harness::new() else { return };
    let p = BLOOD_SWORD_KEY.profession();
    for scale in [1., 960. / 1700.] {
        h.size = scale;
        h.shortcuts = Shortcuts::default();
        h.book = Book::new(h.shortcuts.bar(p).primary().unwrap());
        let moonlight = h.card(p.skill(77));
        let q = pos2(670., 850.);
        let a = pos2(670., 910.);
        assert!(h.drag(moonlight, q).save);
        assert_eq!(h.shortcuts.bar(p).slots[0].unwrap().key.id, 77);
        assert!(h.drag(q, a).save);
        assert_eq!(h.shortcuts.bar(p).slots[7].unwrap().key.id, 77);
        assert_eq!(h.shortcuts.bar(p).slots[0].unwrap().key.id, 103);
        assert!(h.click(q, PointerButton::Secondary).save);
        assert_eq!(h.shortcuts.bar(p).slots[0], None);
        assert!(h.game.session.world().active().is_none());
        assert_eq!(h.game.session.world().actor().mp, 10000);
        h.click(pos2(362., 146.), PointerButton::Primary);
        assert_eq!(h.book.kind, CatalogKindFilter::Passive);
        let mastery = h.card(p.skill(174));
        assert!(!h.drag(mastery, a).save);
        assert_eq!(h.shortcuts.bar(p).slots[7].unwrap().key.id, 77);
    }
}

#[test]
fn scroll_to_the_last_skill_and_drag_it_at_minimum_window_size() {
    let Some(mut h) = Harness::new() else { return };
    let job = BLOOD_SWORD_KEY.profession();
    let p = six_profession_catalog()
        .profession(job.job, job.branch)
        .unwrap();
    let mut rows: Vec<_> = p
        .skills
        .iter()
        .filter(|s| s.kind == SkillKind::Active)
        .collect();
    rows.sort_by_key(|s| (s.required, s.skill));
    let last = rows.last().unwrap().key();
    let point = pos2(230. + 245. * ((rows.len() - 1) % 4) as f32, 665.);
    h.size = 960. / 1700.;
    h.frame(vec![]);
    let cursor = pos2(418., 330.) * h.size;
    h.frame(vec![Event::PointerMoved(cursor)]);
    h.frame(vec![Event::MouseWheel {
        unit: egui::MouseWheelUnit::Page,
        delta: vec2(0., -3.),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Default::default(),
    }]);
    for _ in 0..30 {
        h.frame(vec![]);
    }
    let slot = if h.shortcuts.bar(job).index(last) == Some(0) {
        1
    } else {
        0
    };
    assert!(h.drag(point, pos2(670. + 60. * slot as f32, 850.)).save);
    assert_eq!(h.shortcuts.bar(job).slots[slot].unwrap().key, last);
    assert!(!h.drag(point, pos2(40., 810.)).save);
    assert_eq!(h.shortcuts.bar(job).slots[slot].unwrap().key, last);
}

#[test]
fn variants_hotkeys_and_switching_professions_keep_independent_bars() {
    let Some(mut h) = Harness::new() else { return };
    let red = BLOOD_SWORD_KEY.profession();
    let striker = ProfessionKey::new(1, 2);
    let left = PointerButton::Primary;
    let keys = |key| {
        [true, false].map(|pressed| Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: Default::default(),
        })
    };
    let original = h.shortcuts.bar(striker).clone();
    h.frame(vec![]);
    assert!(h.click(pos2(1450., 311.), left).save);
    assert_eq!(h.shortcuts.bar(red).slots[7].unwrap().variant, 1);
    let before = h.shortcuts.bar(red).clone();
    h.click(pos2(905., 144.), left);
    assert!(!h.context.egui_wants_keyboard_input());
    assert!(h.frame(keys(egui::Key::W).to_vec()).save);
    assert_eq!(h.shortcuts.bar(red).slots[1], before.slots[7]);
    assert_eq!(h.shortcuts.bar(red).slots[7], before.slots[1]);
    h.click(pos2(730., 849.), left);
    assert!(h.frame(keys(egui::Key::Y).to_vec()).save);
    let bound = h.shortcuts.bar(red).slots[5].unwrap();
    assert_eq!(bound.key, BLOOD_SWORD_KEY);
    assert_eq!(bound.variant, 1);
    let switched = h.choose(striker);
    assert!(switched.enter && switched.save && !switched.close);
    assert_eq!(h.game.selected().key().profession(), striker);
    assert_eq!(h.shortcuts.last, striker);
    assert_eq!(h.shortcuts.bar(striker), &original);
    assert!(h.choose(red).enter);
    assert_eq!(h.shortcuts.bar(red).slots[5], Some(bound));
    assert!(h.click(pos2(1450., 880.), left).close);
    assert!(h.game.session.world().active().is_none());
}

#[test]
fn picker_fits_the_full_catalog_and_distinguishes_jobs_with_shared_names() {
    let Some(mut h) = Harness::new() else { return };
    install_cjk_font(&h.context);
    let catalog = six_profession_catalog();
    let original = h.shortcuts.clone();
    h.size = 960. / 1700.;
    h.click(pos2(460., 80.), PointerButton::Primary);
    let (_, output) = h.draw(vec![]);
    let labels: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            Some((text.galley.text(), text.pos, text.galley.size()))
        })
        .collect();
    for p in &catalog.professions {
        assert_ne!(p.job, 10);
        let id = format!("{}:{}", p.job, p.branch);
        let (_, pos, _) = labels
            .iter()
            .find(|(s, _, _)| *s == id)
            .unwrap_or_else(|| panic!("missing {id}"));
        assert!(
            pos.y >= 118. * h.size && pos.y < 860. * h.size,
            "{id} {pos:?}"
        );
        let (_, _, size) = labels
            .iter()
            .find(|(s, xy, _)| *s == p.name && (xy.y - pos.y).abs() < 5. * h.size && xy.x > pos.x)
            .unwrap_or_else(|| panic!("{}", p.name));
        assert!(size.x <= 126. * h.size, "{} {size:?}", p.name);
    }
    assert!(!h.context.egui_wants_keyboard_input());
    assert!(h.book.dismiss_picker());
    assert!(!h.book.dismiss_picker());
    assert_eq!(h.shortcuts, original);
    if catalog.profession(7, 2).is_some() {
        h.choose(ProfessionKey::new(7, 2));
        assert_eq!(h.book.selected.key.profession(), ProfessionKey::new(7, 2));
    }
    assert!(h.choose(ProfessionKey::new(1, 2)).enter);
    assert_eq!(
        h.game.selected().key().profession(),
        ProfessionKey::new(1, 2)
    );
    assert!(h.choose(BLOOD_SWORD_KEY.profession()).enter);
    h.frame(vec![]);
    assert_eq!(h.book.selected.key, BLOOD_SWORD_KEY);
    if catalog.profession(9, 0).is_some() {
        h.choose(ProfessionKey::new(9, 0));
        assert_eq!(h.book.selected.key.profession(), ProfessionKey::new(9, 0));
    }
}

#[test]
fn browsing_a_job_without_trials_never_binds_or_changes_the_live_session() {
    let Some(mut h) = Harness::new() else { return };
    let before = h.shortcuts.clone();
    let original = h.game.selected().key();
    for p in &six_profession_catalog().professions {
        let id = ProfessionKey::new(p.job, p.branch);
        if h.shortcuts.bar(id).primary().is_some() {
            continue;
        }
        let key = p
            .skills
            .iter()
            .find(|s| s.kind == SkillKind::Active)
            .unwrap_or(&p.skills[0])
            .key();
        let change = h.choose_skill(key);
        assert!(!change.enter && !change.save && !change.close);
        let (f3, page) = h.draw(tap(egui::Key::F3));
        assert!(!f3.enter && !f3.close && !f3.save);
        assert!(contains_text(&page, "仅供查阅，无法播放演示"));
        assert!(!contains_text(&page, "选择技能格"));
        assert!(!h.game.guided);
        if id == ProfessionKey::new(5, 5) && p.skills.iter().all(|s| s.learned_level().is_none()) {
            assert!(contains_text(&page, "没有对应预设"));
            assert!(contains_text(&page, "技能等级 未知"));
            assert!(contains_text(&page, "试炼职业未切换"));
            eprintln!("view-only 5:5, F3 kept {original}");
        }
        assert_eq!(h.book.selected.key, key);
        assert!(!h.book.selected.playable());
        assert!(!h.click(pos2(1450., 656.), PointerButton::Primary).enter);
        let card = h.card(key);
        assert!(!h.drag(card, pos2(670., 910.)).save);
        assert!(!h.click(pos2(685., 146.), PointerButton::Primary).save);
        let (_, output) = h.draw(vec![]);
        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Text(text) if text.galley.text() == "没有符合条件的技能")));
        assert_eq!(h.game.selected().key(), original);
        assert!(h.game.session.world().active().is_none());
        assert_eq!(h.shortcuts, before);
        let back = h.click(pos2(1225., 880.), PointerButton::Primary);
        assert!(!back.enter && !back.save);
        assert_eq!(h.book.selected.key, original);
        assert_eq!(h.shortcuts, before);
    }
}

#[test]
fn linked_active_stays_in_the_active_tab_with_demo_buttons_and_no_binding() {
    let Some(mut h) = Harness::new() else { return };
    let Some(s) = six_profession_catalog()
        .skills()
        .find(|s| s.is_linked_active() && h.game.supports(Binding::default_for(s)))
    else {
        return;
    };
    let source = shortcuts::demo_source(s, 0).unwrap();
    let job = s.key().profession();
    let binding = Binding::default_for(s);
    h.choose_skill(s.key());
    assert_eq!(h.game.selected().key().profession(), job);
    assert!(shortcuts::standalone(h.game.selected()));
    assert_eq!(h.book.selected, binding);
    assert!(matches!(h.book.kind, CatalogKindFilter::Active));
    let before = h.shortcuts.clone();
    for scale in [1., 960. / 1700.] {
        h.size = scale;
        let (_, page) = h.draw(vec![]);
        for label in [
            "联动演练",
            "手动演练",
            "播放演示",
            &source.name,
            "不能单独施放",
        ] {
            assert!(contains_text(&page, label), "{} {label}", s.key());
        }
        let details = page
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text().contains("伤害待核") => Some(t),
                _ => None,
            })
            .unwrap();
        assert!(
            details
                .galley
                .text()
                .replace('\n', "")
                .contains(&s.controls().notes[0])
        );
        assert!(details.pos.y + details.galley.size().y < 630. * scale);
        assert!(!contains_text(&page, "选择技能格"));
        assert!(!contains_text(&page, "无需配栏"));
        assert!(hud::command(s, &h.game.keys).is_none());
        assert!(!h.frame(tap(egui::Key::Q)).save);
        let card = h.card(s.key());
        assert!(!h.drag(card, pos2(670., 850.)).save);
        assert_eq!(h.shortcuts, before);
    }
    let manual = h.click(pos2(1230., 657.), PointerButton::Primary);
    assert!(manual.enter && manual.close && !h.game.guided);
    assert_eq!(h.game.selected().key(), s.key());
    assert!(h.game.session.world().active().is_none());
    let demo = h.click(pos2(1450., 657.), PointerButton::Primary);
    assert!(demo.enter && demo.close && h.game.guided);
    assert_eq!(h.game.selected().key(), s.key());
    assert_eq!(h.shortcuts, before);
    eprintln!("linked skill page {} via {}", s.key(), source.key());
}

#[test]
fn invalid_variant_and_foreign_shortcut_leave_the_current_profession_untouched() {
    let Some(mut h) = Harness::new() else { return };
    let original = h.game.selected().key();
    let foreign = h.shortcuts.bar(ProfessionKey::new(1, 2));
    assert!(h.game.enter(original, u32::MAX, true).is_err());
    assert!(h.game.press(foreign, 7, practice::Trigger::Mouse).is_err());
    assert_eq!(h.game.selected().key(), original);
    assert!(!h.game.guided);
    assert!(h.game.session.world().active().is_none());
}

#[test]
fn observed_trial_and_catalog_only_skill_have_distinct_actions_and_damage_labels() {
    let Some(mut h) = Harness::new() else { return };
    let key = SkillKey::new(1, 1, 12);
    if !h.game.supports(Binding { key, variant: 0 }) {
        return;
    }
    install_cjk_font(&h.context);
    h.size = 960. / 1700.;
    let text = |output: &egui::FullOutput| {
        output
            .shapes
            .iter()
            .filter_map(|shape| {
                let egui::Shape::Text(text) = &shape.shape else {
                    return None;
                };
                Some(text.galley.text())
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert!(h.choose_skill(key).enter);
    for size in [1., 960. / 1700.] {
        h.size = size;
        let (_, page) = h.draw(vec![]);
        let active = text(&page);
        assert!(active.contains("播放演示"), "{active}");
        let note = page
            .shapes
            .iter()
            .find_map(|shape| {
                let egui::Shape::Text(t) = &shape.shape else {
                    return None;
                };
                t.galley.text().contains("伤害待核").then_some(&t.galley)
            })
            .unwrap();
        assert_eq!(
            note.rows.len(),
            note.text().lines().count(),
            "{}",
            note.text()
        );
        assert!(note.size().y < 174. * size);
        if let Some(i) = h.shortcuts.bar(key.profession()).index(key) {
            assert!(
                note.text()
                    .starts_with(&format!("按 {} 施放。", KEYS[i].name()))
            );
        }
    }
    let bar = h.shortcuts.bar(key.profession());
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1700., 956.) * h.size);
    let mut output = h.context.run_ui(
        RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ui| {
            Board::new(ui, rect, &h.resources, &mut h.icons).live(&mut h.game, bar, None);
        },
    );
    output.textures_delta.clear();
    let hud = text(&output);
    assert!(
        hud.contains("0 次接触") && hud.contains("伤害待核"),
        "{hud}"
    );
    assert!(!hud.contains("扣血") && !hud.contains("X 普攻"));
    let Some(locked) = six_profession_catalog()
        .profession(1, 1)
        .unwrap()
        .skills
        .iter()
        .find(|s| s.kind == SkillKind::Active && !Binding::default_for(s).playable())
    else {
        return;
    };
    h.choose_skill(locked.key());
    let blocked = text(&h.draw(vec![]).1);
    assert!(
        blocked.contains("仅供查阅") && !blocked.contains("播放演示"),
        "{blocked}"
    );
    assert_eq!(h.game.selected().key().profession(), key.profession());
}

#[test]
fn catalog_tooltip_preserves_unknown_levels_and_does_not_invent_a_legacy_digest() {
    let catalog = six_profession_catalog();
    let Some(p) = catalog.profession(5, 5) else {
        return;
    };
    let Some(s) = p.skills.iter().find(|s| s.learned_level().is_none()) else {
        return;
    };
    let context = Context::default();
    let mut output = context.run_ui(RawInput::default(), |ui| catalog_details(ui, s));
    output.textures_delta.clear();
    let labels = output
        .shapes
        .iter()
        .filter_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            Some(text.galley.text())
        })
        .collect::<Vec<_>>()
        .join(" ");
    assert!(labels.contains("等级 未知"), "{labels}");
    assert!(labels.contains(s.source()), "{labels}");
    assert!(!labels.contains("manifest 摘要"));
}

#[test]
fn clicking_a_profession_switches_without_a_cast_or_keyboard_focus() {
    let Some(mut h) = Harness::new() else { return };
    let left = PointerButton::Primary;
    h.click(pos2(460., 80.), left);
    h.frame(vec![]);
    assert!(!h.context.egui_wants_keyboard_input());
    assert!(!h.frame(tap(egui::Key::Enter)).enter);
    assert!(h.book.picker.is_some());
    let change = h.click(pos2(670., 192.), left);
    assert!(change.enter && change.save && !change.close);
    assert!(h.book.picker.is_none());
    assert_eq!(
        h.game.selected().key().profession(),
        ProfessionKey::new(1, 2)
    );
    assert!(h.game.session.world().active().is_none());
}

#[test]
fn click_to_place_and_reset_require_explicit_choices() {
    let Some(mut h) = Harness::new() else { return };
    let left = PointerButton::Primary;
    let bar = Bar::preset(BLOOD_SWORD_KEY.profession());
    h.frame(vec![]);
    h.click(pos2(210., 231.), left);
    let chosen = h.book.selected;
    h.click(pos2(1239., 655.), left);
    assert!(h.click(pos2(670., 910.), left).save);
    assert_eq!(h.shortcuts.bar(bar.profession).slots[7], Some(chosen));
    assert!(!h.click(pos2(1230., 880.), left).save);
    assert_eq!(h.shortcuts.bar(bar.profession).slots[7], Some(chosen));
    assert!(h.click(pos2(1230., 880.), left).save);
    assert_eq!(h.shortcuts.bar(bar.profession), &bar);
}

#[test]
fn drag_into_a_custom_combo_move_and_remove_members_then_equip_it() {
    let Some(mut h) = Harness::new() else { return };
    let job = BLOOD_SWORD_KEY.profession();
    let left = PointerButton::Primary;
    let first = pos2(1200., 404.);
    let second = pos2(1300., 404.);
    let chain = h.card(job.skill(452));
    h.click(chain, left);
    assert_eq!(h.book.selected.key.id, 452);
    h.click(pos2(1240., 311.), left);
    assert!(h.book.arranging);
    let moonlight = h.card(job.skill(77));
    assert!(h.drag(moonlight, first).save);
    assert_eq!(h.shortcuts.bar(job).chain, [77, 5, 20, 65]);
    assert!(h.drag(first, second).save);
    assert_eq!(h.shortcuts.bar(job).chain, [5, 77, 20, 65]);
    assert!(h.click(first, PointerButton::Secondary).save);
    assert_eq!(h.shortcuts.bar(job).chain, [77, 20, 65]);
    h.click(pos2(1230., 650.), left);
    assert!(h.click(pos2(670., 850.), left).save);
    assert_eq!(h.shortcuts.bar(job).slots[0].unwrap().key.id, 452);
    h.game
        .press(
            h.shortcuts.bar(job),
            0,
            practice::Trigger::Key(egui::Key::Q),
        )
        .unwrap();
    assert_eq!(h.game.session.world().active().unwrap().skill(), 77);
}
