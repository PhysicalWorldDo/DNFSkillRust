use super::*;
use Key::{ArrowDown as D, ArrowLeft as L, ArrowRight as R, ArrowUp as U, C, F4, F5, Space, X, Z};

fn game() -> Option<(Practice, Bar)> {
    let root = resource_root();
    have_test_packs(&root).then(|| {
        (
            Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap(),
            Bar::preset(BLOOD_SWORD_KEY.profession()),
        )
    })
}

fn input(game: &mut Practice, bar: &Bar, time: f64, events: Vec<egui::Event>) {
    let mut state = egui::InputState::default();
    state.time = time;
    state.events = events;
    game.keyboard(&state, bar).unwrap();
}

fn taps(game: &mut Practice, bar: &Bar, time: f64, keys: &[Key]) {
    let events = keys
        .iter()
        .flat_map(|&k| [key(k, true), key(k, false)])
        .collect();
    input(game, bar, time, events);
}

#[test]
fn busy_and_unverified_inputs_leave_hud_messages_alone() {
    let Some((mut g, bar)) = game() else { return };
    taps(&mut g, &bar, 0., &[Key::A, Key::A]);
    assert_eq!(g.session.report().refused, [(0., "busy".into())]);
    g.consume(None, None);
    assert!(g.message.is_empty());

    g.session.advance(1500.);
    taps(&mut g, &bar, 1.5, &[Key::A]);
    g.consume(None, None);
    assert_eq!(g.message, "冷却中");

    g.enter(SkillKey::new(3, 5, 346), 0, false).unwrap();
    g.notify("技能冷却已刷新");
    assert!(!g.session.input("linked", true));
    assert_eq!(g.session.report().refused, [(0., "unverifiedInput".into())]);
    g.consume(None, None);
    assert_eq!(g.message, "技能冷却已刷新");
}

#[test]
fn held_ctrl_and_alt_allow_followups_and_keep_independent_releases() {
    let Some((mut g, bar)) = game() else { return };
    use egui::Modifiers;
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    let alt = Modifiers::ALT;
    let down = |button, mods| {
        let mut event = key(button, true);
        if let egui::Event::Key { modifiers, .. } = &mut event {
            *modifiers = mods;
        }
        event
    };
    // Ctrl is ignored until explicitly assigned.
    input(
        &mut g,
        &bar,
        0.,
        vec![
            down(Key::ControlLeft, ctrl),
            down(Key::Q, ctrl),
            key(Key::ControlLeft, false),
        ],
    );
    assert!(g.session.world().active().is_none());
    g.keys.bind(D, Key::ControlLeft);
    g.keys.bind(Key::R, Key::ControlRight);
    g.keys.bind(L, Key::AltLeft);
    g.keys.bind(R, Key::AltRight);
    input(
        &mut g,
        &bar,
        0.1,
        vec![
            down(Key::ControlLeft, ctrl),
            down(C, ctrl),
            key(C, false),
            key(Key::ControlLeft, false),
        ],
    );
    assert_eq!(g.session.world().active().unwrap().skill(), 169);
    assert!(!g.session.world().held("down"));
    taps(&mut g, &bar, 1., &[F5]);
    input(&mut g, &bar, 1.1, vec![down(Key::ControlRight, ctrl)]);
    assert_eq!(g.session.world().active().unwrap().skill(), 23);
    g.session.advance(350.);
    assert!(g.charging_cast().is_some());
    input(&mut g, &bar, 1.5, vec![key(Key::ControlLeft, false)]);
    assert!(g.session.world().held("A"));
    input(&mut g, &bar, 1.6, vec![key(Key::ControlRight, false)]);
    assert!(!g.session.world().held("A"));
    taps(&mut g, &bar, 2., &[F5]);
    input(
        &mut g,
        &bar,
        2.2,
        vec![
            down(Key::AltLeft, alt),
            key(Key::AltLeft, false),
            down(Key::AltLeft, alt),
            key(Key::AltLeft, false),
            down(Key::AltRight, alt),
            down(Z, alt),
            key(Key::AltRight, false),
            key(Z, false),
        ],
    );
    assert_eq!(g.session.world().active().unwrap().skill(), 103);
    assert!(!g.session.world().held("right") && !g.session.world().held("A"));
}

#[test]
fn remapped_controls_preserve_taps_chords_charges_and_slot_identity() {
    let Some((mut g, bar)) = game() else { return };
    use Key::{A, B, D as Right, Num1, Num2, Num3, S, W};
    for (logical, actual) in [
        (L, A),
        (R, Right),
        (U, W),
        (D, S),
        (Z, B),
        (Space, Num1),
        (C, Num2),
        (X, Num3),
    ] {
        assert!(g.keys.bind(logical, actual));
    }
    taps(&mut g, &bar, 0., &[Z, Space, X, C]);
    assert!(g.session.world().active().is_none());
    input(
        &mut g,
        &bar,
        0.1,
        vec![key(A, true), key(A, false), key(A, true)],
    );
    assert_eq!(g.session.world().actor().gait, dnf_sim::world::Gait::Run);
    assert!(g.session.world().held("left"));
    let mut release = key(A, false);
    if let egui::Event::Key { modifiers, .. } = &mut release {
        modifiers.ctrl = true;
    }
    input(&mut g, &bar, 0.2, vec![release]);
    assert!(!g.session.world().held("left"));
    taps(&mut g, &bar, 0.3, &[Right, B]);
    assert_eq!(g.session.world().active().unwrap().skill(), 103);
    assert!(!g.session.world().held("A"));
    taps(&mut g, &bar, 1., &[F5, L]); // A's original skill now belongs to left arrow.
    assert_eq!(g.session.world().active().unwrap().skill(), 103);
    taps(&mut g, &bar, 2., &[F5, W, S]);
    input(&mut g, &bar, 2.1, vec![key(Num1, true)]);
    g.session.advance(350.);
    assert!(g.charging_cast().is_some());
    input(&mut g, &bar, 2.5, vec![key(Space, false), key(A, false)]);
    assert!(g.session.world().held("A"));
    input(&mut g, &bar, 2.6, vec![key(Num1, false)]);
    assert!(!g.session.world().held("A"));
    g.session.advance(1300.);
    assert!(g.session.world().has("thirst"));
    input(
        &mut g,
        &bar,
        4.,
        vec![key(F5, true), key(S, true), key(Num2, true)],
    );
    assert_eq!(g.session.world().active().unwrap().skill(), 169);
    taps(&mut g, &bar, 5., &[F5, S, S, Num3]);
    assert_eq!(g.session.world().active().unwrap().skill(), 1);
}

#[test]
fn commands_use_the_equipped_variant_or_current_unbound_variant_and_share_cooldown() {
    let Some((mut game, mut bar)) = game() else {
        return;
    };
    let b = Binding {
        key: BLOOD_SWORD_KEY,
        variant: 1,
    };
    assert!(bar.bind(7, b));
    assert_eq!(
        commands::label(b.key, &game.keys).as_deref(),
        Some("← ← → + Z")
    );
    taps(&mut game, &bar, 1., &[L, L, R, Z]);
    assert_eq!(game.session.world().active().unwrap().variant(), 1);
    assert_eq!(game.selected().key(), b.key);
    assert!(!game.session.world().held("A"));
    assert!(!game.session.world().held("linked"));
    game.session.advance(1500.);
    assert!(game.session.world().cooldown(103) > 0.);
    taps(&mut game, &bar, 2., &[Key::A]);
    assert!(
        game.session
            .events()
            .iter()
            .any(|e| matches!(e.kind, EventKind::RejectCast { reason: "cooldown" }))
    );
    assert!(bar.clear(7));
    game.enter(b.key, 2, false).unwrap();
    taps(&mut game, &bar, 3., &[R, R, L, Z]);
    let active = game.session.world().active().unwrap();
    assert_eq!((active.skill(), active.variant()), (103, 2));
    assert_eq!(game.session.world().actor().pose.dir, -1);
    assert_eq!(bar.index(b.key), None);
}

#[test]
fn space_holds_and_releases_thirst_without_a_shortcut_or_pause() {
    let Some((mut game, mut bar)) = game() else {
        return;
    };
    bar.slots.fill(None);
    let thirst = bar.profession.skill(23);
    assert_eq!(
        commands::label(thirst, &game.keys).as_deref(),
        Some("↑ ↓ + 空格")
    );
    taps(&mut game, &bar, 1., &[U]);
    taps(&mut game, &bar, 1.25, &[D]);
    input(&mut game, &bar, 1.5, vec![key(Space, true)]);
    assert!(!game.paused);
    assert_eq!(game.session.world().active().unwrap().skill(), 23);
    assert!(game.session.world().held("A"));
    game.session.advance(350.);
    assert!(game.charging_cast().is_some());
    let mut repeated = key(Space, true);
    if let egui::Event::Key { repeat, .. } = &mut repeated {
        *repeat = true;
    }
    input(&mut game, &bar, 1.85, vec![repeated, key(Space, false)]);
    assert!(!game.session.world().held("A"));
    assert_eq!(game.charging_cast(), None);
    game.session.advance(1300.);
    assert!(game.session.world().has("thirst"));
    assert!(game.session.report().refused.is_empty());
    assert_eq!(game.session.report().begin.len(), 1);
    taps(&mut game, &bar, 4., &[F5, Space]);
    assert!(!game.paused);
    assert_eq!(game.session.world().active().unwrap().skill(), 249);
}

#[test]
fn thirst_charge_audio_stops_on_pause_mute_interruption_and_full_charge() {
    let Some((mut game, bar)) = game() else {
        return;
    };
    let thirst = bar.profession.skill(23);
    game.enter(thirst, 0, true).unwrap();
    game.session.play_to(350.);
    let cast = game.session.events().iter().find(|event| {
        matches!(&event.kind, EventKind::Voice { actual, .. } if actual == "SACRI_LOOP")
    }).unwrap().cast;
    assert_eq!(game.charging_cast(), Some(cast));
    game.muted = true;
    assert_eq!(game.charging_cast(), None);
    game.muted = false;
    taps(&mut game, &bar, 1., &[F4]);
    assert!(game.paused);
    assert_eq!(game.charging_cast(), None);
    game.restart(false).unwrap();
    assert_eq!(game.charging_cast(), None);

    for interrupt in [true, false] {
        game.enter(thirst, 0, false).unwrap();
        assert!(game.session.press_skill(thirst, 0));
        game.session.advance(350.);
        assert!(game.charging_cast().is_some());
        if interrupt {
            assert!(game.session.input("interrupt", true));
        } else {
            game.session.advance(1050.);
            assert!(game.session.world().held("A"));
        }
        assert_eq!(game.charging_cast(), None);
    }
}

#[test]
fn incomplete_sequences_expire_and_do_not_cross_pause_menu_reset_or_shortcuts() {
    let Some((mut game, bar)) = game() else {
        return;
    };
    for boundary in [0, 1, 2, 3, 4] {
        game.enter(BLOOD_SWORD_KEY, 0, false).unwrap();
        taps(&mut game, &bar, 1., &[U, U]);
        match boundary {
            0 => (),
            1 => game.release(),
            2 => taps(&mut game, &bar, 1.1, &[F4, D, D, Space, F4]),
            3 => taps(&mut game, &bar, 1.1, &[F5]),
            _ => {
                taps(&mut game, &bar, 1.1, &[Key::Q]);
                game.session.advance(1200.);
            }
        }
        let time = if boundary == 0 { 1.6 } else { 1.2 };
        taps(&mut game, &bar, time, &[D, D, Z]);
        assert_eq!(
            game.session.world().active().unwrap().skill(),
            31,
            "boundary {boundary}"
        );
    }
}

#[test]
fn blood_majin_shortcuts_and_commands_obey_the_equipped_link() {
    let Some((mut game, mut bar)) = game() else {
        return;
    };
    let key = bar.profession.skill(345);
    let skill = six_profession_catalog().find(key).unwrap();
    let command = [L, U, R, D, Z];
    assert!(hud::note(skill, 0, &bar, &game.keys).contains("↑ ↑ ↓ ↓ + Z"));
    taps(&mut game, &bar, 0., &[Key::J]);
    game.consume(None, None);
    assert_eq!(game.message, "请先施放魔狱血刹");
    assert!(game.session.world().active().is_none());
    taps(&mut game, &bar, 1., &[U, U, D, D, Z]);
    game.session.advance(1000.);
    taps(&mut game, &bar, 2., &command);
    assert_eq!(game.session.world().active().unwrap().skill(), 345);
    assert!(!game.session.world().has("hellbenter"));

    bar.bind(
        5,
        Binding {
            key: bar.profession.skill(85),
            variant: 0,
        },
    );
    let note = hud::note(skill, 0, &bar, &game.keys);
    assert!(note.contains("魔狱血刹（Y）") && note.contains("按 J"));
    taps(&mut game, &bar, 3., &[F5, Key::Y]);
    game.session.advance(1000.);
    taps(&mut game, &bar, 4., &[Key::J]);
    assert_eq!(game.session.world().active().unwrap().skill(), 345);

    bar.bind(13, Binding { key, variant: 1 });
    game.enter(key, 1, false).unwrap();
    taps(&mut game, &bar, 5., &[Z]);
    assert_eq!(game.session.world().active().unwrap().skill(), 46);
    assert_eq!(game.session.world().cooldown(238), 0.);
    taps(&mut game, &bar, 5.5, &[F5]);
    taps(&mut game, &bar, 6., &command);
    assert_eq!(game.session.world().active().unwrap().variant(), 1);
    assert!(game.session.world().cooldown(238) > 0.);
}

#[test]
fn hellbenter_command_arms_then_finishes_during_an_attack_without_a_slot() {
    let Some((mut game, bar)) = game() else {
        return;
    };
    let sequence = [U, U, D, D, Z];
    assert!(bar.index(bar.profession.skill(85)).is_none());
    taps(&mut game, &bar, 0., &sequence);
    game.session.advance(900.);
    assert!(game.session.world().has("hellbenter"));
    taps(&mut game, &bar, 0.9, &[X]);
    game.session.advance(80.);
    assert_eq!(game.session.world().active().unwrap().stage.name, "basic");
    taps(&mut game, &bar, 0.98, &sequence);
    let finish = game.session.world().active().unwrap();
    assert_eq!(finish.skill(), 85);
    assert!(finish.request().finish);
    game.session.advance(1500.);
    assert!(
        game.session
            .world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(20052))
    );
    taps(&mut game, &bar, 3., &[F4, F4, F5]);
    assert!(game.session.world().objects().is_empty());
    assert!(!game.session.world().flag("bloodSwordArmed"));
}

#[test]
fn held_directions_and_contextual_buttons_preserve_attack_jump_and_links() {
    let Some((mut game, bar)) = game() else {
        return;
    };
    input(&mut game, &bar, 0., vec![key(U, true)]);
    taps(&mut game, &bar, 1., &[Z]);
    assert_eq!(game.session.world().active().unwrap().skill(), 5);
    taps(&mut game, &bar, 2., &[F5, U, Z]); // release before Z, no chord
    assert_eq!(game.session.world().active().unwrap().skill(), 46);
    taps(&mut game, &bar, 3., &[F5, C]);
    game.session.advance(240.);
    assert!(game.session.world().actor().pose.z > 0.);
    taps(&mut game, &bar, 3.24, &[Z]);
    assert_eq!(game.session.world().active().unwrap().skill(), 16);
    taps(&mut game, &bar, 4., &[F5, D, D, X]);
    assert_eq!(game.session.world().active().unwrap().skill(), 1);
    assert!(!game.session.world().held("X"));
    input(
        &mut game,
        &bar,
        5.,
        vec![key(F5, true), key(D, true), key(C, true)],
    );
    assert_eq!(game.session.world().active().unwrap().skill(), 169);
    game.enter(bar.profession.skill(190), 0, false).unwrap();
    taps(&mut game, &bar, 6., &[Z]);
    assert_eq!(game.session.world().active().unwrap().stage.name, "倒地");
    taps(&mut game, &bar, 6.1, &[C]);
    assert_eq!(game.session.world().active().unwrap().skill(), 190);
}

#[test]
fn swordman_jump_z_ignores_ground_chords_while_steering() {
    let Some((mut game, _)) = game() else { return };
    for branch in 1..=5 {
        let start = SkillKey::new(0, branch, 46);
        let bar = Bar::preset(start.profession());
        for dir in [R, L, U] {
            game.enter(start, 0, false).unwrap();
            input(&mut game, &bar, 0., vec![key(dir, true)]);
            taps(&mut game, &bar, 0., &[C]);
            game.session.advance(240.);
            assert!(game.session.world().actor().pose.z > 0.);
            taps(&mut game, &bar, 0.24, &[Z]);
            let cast = game.session.world().active().unwrap();
            assert_eq!(cast.request().key, bar.profession.skill(16), "{dir:?}");
            assert!(game.session.report().refused.is_empty());
        }
    }
}

#[test]
fn swordman_jump_x_takes_precedence_over_buffered_guard() {
    let Some((mut game, bar)) = game() else {
        return;
    };
    input(&mut game, &bar, 0., vec![key(R, true)]);
    taps(&mut game, &bar, 0., &[C]);
    game.session.advance(240.);
    taps(&mut game, &bar, 0.24, &[D, D]);
    input(&mut game, &bar, 0.25, vec![key(X, true)]);
    assert_eq!(game.session.world().active().unwrap().skill(), 17);
    game.session.advance(120.);
    assert!(game.session.world().held("A"));
    assert!(!game.session.world().held("X"));
    input(&mut game, &bar, 0.37, vec![key(X, false)]);
    assert!(!game.session.world().held("A"));
    assert!(game.session.report().refused.is_empty());
}

#[test]
fn swordman_air_slash_requires_separate_attack_presses() {
    let Some((mut game, bar)) = game() else {
        return;
    };
    for taps_after_first in 0..=2 {
        taps(&mut game, &bar, 0., &[F5, C]);
        game.session.advance(195.);
        input(&mut game, &bar, 0.195, vec![key(X, true)]);
        game.session.advance(78.);
        let mut repeated = key(X, true);
        if let egui::Event::Key { repeat, .. } = &mut repeated {
            *repeat = true;
        }
        input(&mut game, &bar, 0.273, vec![repeated]);
        if taps_after_first > 0 {
            input(&mut game, &bar, 0.28, vec![key(X, false)]);
            game.session.advance(234.);
            for n in 0..taps_after_first {
                taps(&mut game, &bar, 0.507 + n as f64 * 0.312, &[X]);
                game.session.advance(312.);
            }
        }
        game.session.advance(1200.);
        input(&mut game, &bar, 1.7, vec![key(X, false)]);
        let report = game.session.report();
        assert_eq!(
            report
                .motions
                .iter()
                .filter(|m| m.1.contains("jumpattack"))
                .count(),
            1 + taps_after_first
        );
        assert!(report.motions.iter().all(|m| !m.1.contains("multislash")));
        assert_eq!(report.costs.len(), usize::from(taps_after_first > 0));
        assert!(report.refused.is_empty());
    }
}

#[test]
fn swordman_jump_z_keeps_directional_air_skills_ahead_of_ashen_fork() {
    let Some((mut game, _)) = game() else { return };
    let flash = SkillKey::new(0, 1, 258);
    let bar = Bar::preset(flash.profession());
    game.enter(flash, 2, false).unwrap();
    taps(&mut game, &bar, 0., &[C]);
    game.session.advance(240.);
    taps(&mut game, &bar, 0.24, &[D, U, R, Z]);
    assert_eq!(game.session.world().active().unwrap().request().key, flash);
}

#[test]
fn weaponmaster_backstep_x_keeps_the_backstep_slash() {
    let Some((mut game, _)) = game() else { return };
    let start = SkillKey::new(0, 1, 46);
    let bar = Bar::preset(start.profession());
    game.enter(start, 0, false).unwrap();
    input(&mut game, &bar, 0., vec![key(D, true)]);
    taps(&mut game, &bar, 0., &[C]);
    game.session.advance(120.);
    assert_eq!(game.session.world().active().unwrap().skill(), 169);
    taps(&mut game, &bar, 0.12, &[X]);
    assert_eq!(game.session.world().active().unwrap().skill(), 49);
}

#[test]
fn pausing_a_demo_does_not_let_a_command_switch_to_manual_play() {
    let Some((mut game, bar)) = game() else {
        return;
    };
    game.restart(true).unwrap();
    game.session.play_to(100.);
    let time = game.session.world().time();
    taps(&mut game, &bar, 0., &[F4, U, D, Space, X, C, Z, Key::Q]);
    assert!(game.paused && game.guided);
    assert_eq!(game.session.world().time(), time);
    taps(&mut game, &bar, 1., &[F4]);
    assert!(game.guided && !game.paused);
    game.session.play_to(game.session.scene().until);
    game.paused = true;
    taps(&mut game, &bar, 2., &[U, D, Space]);
    assert!(!game.paused && !game.guided);
    assert_eq!(game.session.world().active().unwrap().skill(), 23);
}

#[test]
fn directional_links_and_flow_cancel_keep_their_original_inputs() {
    let Some((mut game, _)) = game() else { return };
    let rift = SkillKey::new(0, 4, 62);
    let bar = Bar::preset(rift.profession());
    game.enter(rift, 1, false).unwrap();
    assert!(game.session.press_skill(rift, 1));
    game.session.input("A", false);
    for _ in 0..100 {
        if game.session.world().timer("rift").is_some() {
            break;
        }
        game.session.advance(19.5);
    }
    assert!(game.session.world().timer("rift").is_some());
    input(&mut game, &bar, 1., vec![key(U, true), key(Z, true)]);
    assert_eq!(game.session.world().active().unwrap().skill(), 22);
    let flow = SkillKey::new(0, 1, 105);
    let bar = Bar::preset(flow.profession());
    game.enter(flow, 0, false).unwrap();
    taps(&mut game, &bar, 2., &[Key::R, X]);
    assert_eq!(game.session.world().active().unwrap().stage.name, "basic");
    game.enter(flow, 0, false).unwrap();
    taps(&mut game, &bar, 3., &[Key::R, C]);
    assert_eq!(game.session.world().active().unwrap().skill(), 108);
}

#[test]
fn every_playable_directional_command_resolves_in_its_own_profession() {
    let Some((mut game, _)) = game() else { return };
    let mut count = 0;
    for p in &six_profession_catalog().professions {
        let job = dnf_core::ProfessionKey::new(p.job, p.branch);
        let mut bar = Bar::preset(job);
        let Some(base) = bar.primary() else { continue };
        game.enter(base.key, base.variant, false).unwrap();
        bar.slots.fill(None);
        for skill in &p.skills {
            let Some(code) = skill.command() else {
                continue;
            };
            let b = Binding::default_for(skill);
            if code.len() < 2 || !b.valid_for(job) {
                continue;
            }
            let button = match code.as_bytes().last().unwrap() {
                b'Z' => Z,
                b'S' => Space,
                b'C' => C,
                b'X' => X,
                _ => panic!("{code}"),
            };
            for dir in code[..code.len() - 1].bytes() {
                let arrow = match dir {
                    b'U' => U,
                    b'D' => D,
                    b'L' => L,
                    b'R' => R,
                    b'&' => continue,
                    _ => panic!("{code}"),
                };
                if code.contains('&') {
                    input(&mut game, &bar, 1., vec![key(arrow, true)]);
                } else {
                    taps(&mut game, &bar, 1., &[arrow]);
                }
            }
            assert_eq!(
                game.directions
                    .resolve(button, 1., game.session.world(), &bar),
                Some(b),
                "{} {code}",
                b.key
            );
            game.release();
            count += 1;
        }
    }
    assert!(count >= 1747);
    eprintln!("resolved {count} standalone directional commands");
}
