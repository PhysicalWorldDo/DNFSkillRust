use super::*;
use egui::Key;

// Send the same key transitions to the practice HUD as a live redraw. Keep
// the clock near zero so rendering the previous menu cannot skip a short cast.
fn practice_key(h: &mut Harness, key: Key) {
    practice_events(h, tap(key));
}

fn practice_events(h: &mut Harness, events: Vec<Event>) {
    let bar = h.shortcuts.bar(h.shortcuts.last);
    let mut out = h.context.run_ui(
        RawInput {
            events,
            ..Default::default()
        },
        |ui| {
            h.game.last_wall = Instant::now();
            h.game
                .tick(ui, true, false, bar, &h.resources, None)
                .unwrap();
        },
    );
    out.textures_delta.clear();
}

#[test]
fn cn1453_skill_book_shortcuts_demo_and_reset_cover_every_active_variant() {
    let Some(mut h) = Harness::new() else {
        eprintln!("SKIP no practice resources");
        return;
    };
    install_cjk_font(&h.context);
    let job = ProfessionKey::new(14, 5);
    assert!(h.choose(job).enter);
    assert_eq!(h.shortcuts.last, job);
    let branch = six_profession_catalog()
        .profession(job.job, job.branch)
        .unwrap();
    let mut count = 0;
    for skill in branch.skills.iter().filter(|s| shortcuts::standalone(s)) {
        let key = skill.key();
        h.select(key);
        let (_, page) = h.draw(vec![]);
        assert_eq!(h.book.selected.key, key);
        assert!(contains_text(&page, &format!("编号 {}", key.id)), "{key}");
        assert!(contains_text(&page, "播放演示"), "{key}");
        let tags = &skill.controls().tags;
        assert!(!tags.is_empty(), "{key}");
        for (index, label) in tags.iter().enumerate() {
            let variant = index as u32;
            let binding = Binding { key, variant };
            assert!(contains_text(&page, label), "{binding:?}");
            let x = 1250. + 199. * (index % 2) as f32;
            let y = 313. + 52. * (index / 2) as f32;
            h.click(pos2(x, y), PointerButton::Primary);
            assert_eq!(h.book.selected, binding);
            let slot = count % KEYS.len();
            h.frame(tap(KEYS[slot]));
            assert_eq!(h.shortcuts.bar(job).slots[slot], Some(binding));
            assert!(h.game.session.world().last_cast().is_none());

            practice_key(&mut h, KEYS[slot]);
            let world = h.game.session.world();
            let (cast, _, _) = world.last_cast().unwrap_or_else(|| panic!("{binding:?}"));
            assert_eq!((cast.key, cast.variant), (key, variant));
            assert!(!world.held("A") && !h.game.guided);

            practice_key(&mut h, Key::F3);
            assert!(h.game.guided, "{binding:?}");
            let session = &mut h.game.session;
            assert_eq!(
                (session.scene().key, session.scene().variant()),
                (key, variant)
            );
            session.play_to(session.scene().until);
            let (cast, _, end) = session.world().last_cast().unwrap();
            assert_eq!((cast.key, cast.variant), (key, variant));
            assert_eq!(end, Some("complete"), "{binding:?}");
            assert!(session.world().active().is_none());

            practice_key(&mut h, Key::F5);
            let world = h.game.session.world();
            assert!(!h.game.guided && !h.game.paused && world.last_cast().is_none());
            assert!(world.active().is_none() && !world.held("A"));
            assert_eq!(world.cooldown(key.id), 0.);
            assert_eq!((h.game.selected().key(), h.game.variant()), (key, variant));
            count += 1;
        }
    }
    assert_eq!(count, 26 + 8 * 2);
    eprintln!("14:5 exercised {count} active variants");
}

#[test]
fn cn1453_manual_backstep_keeps_the_active_book_entry_and_uses_the_real_practice_chord() {
    let Some(mut h) = Harness::new() else {
        eprintln!("SKIP no practice resources");
        return;
    };
    install_cjk_font(&h.context);
    assert!(h.choose(ProfessionKey::new(14, 5)).enter);
    let key = SkillKey::new(14, 5, 169);
    let job = key.profession();
    let bar = h.shortcuts.bar(job).clone();
    h.book.playable_only = true;
    h.select(key);
    let (_, page) = h.draw(vec![]);
    assert_eq!(h.book.selected.key, key);
    assert_eq!(h.book.selected.skill().kind, SkillKind::Active);
    assert!(contains_text(&page, "按住 ↓ + C"));
    assert!(contains_text(&page, "中断技能后冷却"));
    assert!(!contains_text(&page, "仅供查阅"));
    assert!(!contains_text(&page, "播放演示"));
    h.frame(tap(Key::A));
    assert_eq!(&bar, h.shortcuts.bar(job));
    assert!(bar.index(key).is_none());
    let chord = |direction, jump| {
        let [down, up] = <[Event; 2]>::try_from(tap(direction)).unwrap();
        let mut events = vec![down];
        events.extend(tap(jump));
        events.push(up);
        events
    };
    practice_events(&mut h, chord(Key::ArrowDown, Key::C));
    assert_eq!(h.game.session.world().active().unwrap().skill(), 169);
    assert!(!h.game.session.world().held("down"));
    assert!(!h.game.session.world().held("jump"));
    practice_key(&mut h, Key::F5);
    practice_key(&mut h, Key::A);
    assert_eq!(
        h.game.session.world().active().unwrap().skill(),
        bar.slots[shortcuts::PRIMARY].unwrap().key.id
    );
    practice_events(&mut h, chord(Key::ArrowDown, Key::C));
    let world = h.game.session.world();
    assert_eq!(world.active().unwrap().skill(), 170);
    assert!(world.has("invincible") && world.cooldown(170) > 39000.);
    practice_key(&mut h, Key::F5);
    assert!(!h.game.session.world().has("invincible"));
    assert_eq!(h.game.session.world().cooldown(170), 0.);
    assert!(h.game.keys.bind(Key::ArrowDown, Key::S));
    assert!(h.game.keys.bind(Key::C, Key::Space));
    let (_, page) = h.draw(vec![]);
    assert!(contains_text(&page, "按住 S + 空格"));
    practice_events(&mut h, chord(Key::S, Key::Space));
    assert_eq!(h.game.session.world().active().unwrap().skill(), 169);
    assert!(!h.game.session.world().held("down"));
    assert!(!h.game.session.world().held("jump"));
    eprintln!("14:5 exercised manual 169 and conditional 170");
}
