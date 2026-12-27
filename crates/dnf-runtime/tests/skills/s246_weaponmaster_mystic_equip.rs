//! 7142 exposes the Deft Grip wave on a VP1 Draw Sword hit. Equipment
//! changes and the hurt/disabled presets below are practice inputs only.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const GRIP: SkillKey = SkillKey::new(0, 1, 246);
const DRAW: SkillKey = SkillKey::new(0, 1, 9);
const WAVE: u32 = 25952;

fn start(variant: u32, dir: i32, target: bool) -> Session {
    let mut scene = Scenario::new(GRIP, variant).unwrap();
    scene.options["dir"] = dir.into();
    // Turning changes the wave's facing, not the position of the practice bag.
    scene.options["targets"] = if target {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(crate::media(), scene).unwrap()
}

fn tap(s: &mut Session, key: &str) -> bool {
    let accepted = s.input(key, true);
    s.input(key, false);
    accepted
}

#[test]
fn switching_uses_the_current_pose_and_only_the_forward_wave_can_hit() {
    for air in [false, true] {
        for (dir, target) in [(1, true), (-1, true), (1, false)] {
            let mut s = start(0, dir, target);
            assert!(!s.press_skill(GRIP, 0));
            if air {
                assert!(tap(&mut s, "jump"));
                s.advance(156.);
            }
            let pose = s.world().actor().pose;
            assert_eq!(pose.z > 0., air);
            let at = s.world().now();
            assert!(tap(&mut s, "linked"));
            let w = s.world();
            assert_eq!(w.actor().weapon, "short");
            assert_eq!(w.objects().len(), 1);
            let t = &w.objects()[0].track;
            assert_eq!((t.object, t.request().key), (Some(WAVE), GRIP));
            assert_eq!(
                (t.pose.x, t.pose.y, t.pose.z, t.pose.dir),
                (613., 255., pose.z, pose.dir)
            );
            let (body, fx) = if air {
                ("mysticequipjump_body.ani", "mysticequipjump_shockwave.ani")
            } else {
                ("mysticequip_body.ani", "mysticequip_shockwave00.ani")
            };
            assert!(t.motion.clock.path.ends_with(body));
            let wave = t.origin;
            assert_eq!(wave.cast, w.buffs()["weaponSwitch"].origin.cast);
            s.advance(1209.);
            let r = s.report();
            assert_eq!(r.objects, [(at, WAVE)]);
            assert_eq!(r.effects.len(), 1);
            assert!(r.effects[0].1.ends_with(fx));
            assert_eq!(r.releases.len(), 1);
            assert_eq!(r.releases[0].1, r.effects[0].1);
            assert_eq!(r.removals.len(), 1);
            assert_eq!(r.removals[0].1, WAVE);
            assert!(r.releases[0].0 < r.removals[0].0);
            assert!(r.costs.is_empty() && r.missing.is_empty() && r.refused.is_empty());
            assert_eq!(r.contacts.len(), usize::from(target && dir == 1));
            assert_eq!(r.hits.len(), r.contacts.len());
            if target && dir == 1 {
                assert_eq!(r.contacts[0].0, if air { 336.375 } else { 195. });
            }
            for e in s.events() {
                if let EventKind::Write {
                    damage_input, net, ..
                } = &e.kind
                {
                    assert_eq!((e.skill, e.cast, e.entity), (GRIP, wave.cast, wave.entity));
                    assert_eq!((damage_input.unwrap().attack, *net), (12305, 0));
                }
            }
            assert!(s.world().active().is_none() && s.world().objects().is_empty());
            assert_eq!(s.world().actor().pose.z, 0.);
            assert!(s.world().has("weaponSwitch"));
        }
    }
}

#[test]
fn grounded_jump_start_rejects_all_presets_before_any_switch_side_effect() {
    for variant in 0..=2 {
        let mut s = start(variant, 1, false);
        assert!(tap(&mut s, "jump"));
        s.advance(97.5);
        assert_eq!(s.world().actor().pose.z, 0.);
        assert!(!tap(&mut s, "linked"));
        assert_eq!(s.report().refused, [(97.5, "busy".into())]);
        let w = s.world();
        assert_eq!((w.actor().weapon.as_str(), w.actor().hp), ("light", 10000));
        assert_eq!(w.var("switchAt"), 0.);
        assert!(!w.has("weaponSwitch") && w.objects().is_empty());
        s.advance(19.5);
        assert!(s.world().actor().pose.z > 0.);
        assert!(tap(&mut s, "linked"));
        let w = s.world();
        let hp = if variant == 1 { 9900 } else { 10000 };
        assert_eq!(w.actor().hp, hp);
        assert_eq!(w.actor().weapon, "short");
        assert_eq!(
            w.buffs()["weaponSwitch"].origin.request.key.id,
            if variant == 0 { 246 } else { 37 }
        );
        assert_eq!(w.objects().len(), usize::from(variant == 0));
        assert!(!tap(&mut s, "linked"));
        assert_eq!(s.report().refused[1], (117., "cooldown".into()));
        assert_eq!(s.world().actor().hp, hp);
    }
}

#[test]
fn switch_back_refreshes_one_buff_and_the_bonus_expires_on_the_new_deadline() {
    let mut s = start(0, 1, false);
    assert!(tap(&mut s, "linked"));
    let first = s.world().buffs()["weaponSwitch"];
    assert_eq!((s.world().var("switchAt"), first.until), (4500., 15000.));
    s.advance(4485.);
    assert!(!tap(&mut s, "linked"));
    assert_eq!(s.report().refused, [(4485., "cooldown".into())]);
    assert_eq!(
        s.world().buffs()["weaponSwitch"].origin.cast,
        first.origin.cast
    );
    assert_eq!(s.world().actor().weapon, "short");
    s.advance(19.5);
    assert!(tap(&mut s, "linked"));
    let second = s.world().buffs()["weaponSwitch"];
    assert_eq!(s.world().actor().weapon, "light");
    assert_ne!(second.origin.cast, first.origin.cast);
    assert_eq!((second.start, second.until), (4504.5, 19504.5));
    assert_eq!(s.report().objects, [(0., WAVE), (4504.5, WAVE)]);
    s.advance(14995.5);
    assert!(s.world().has("weaponSwitch"));
    assert!(tap(&mut s, "A"));
    assert!((s.report().motions[0].2 - 1.779).abs() < 1e-9);
    s.advance(19.5);
    assert!(!s.world().has("weaponSwitch"));
    s.advance(600.);
    assert!(tap(&mut s, "A"));
    assert_eq!(s.report().motions[1].2, 1.629);
    s.reset();
    assert_eq!(s.world().var("switchAt"), 0.);
    assert!(s.world().objects().is_empty() && s.events().is_empty());
}

#[test]
fn demo_short_sword_wave_and_its_hit_cue_belong_to_the_following_slash() {
    for variant in 0..=2 {
        let mut s = start(variant, 1, true);
        s.play_to(1200.);
        let r = s.report();
        assert_eq!(r.costs, [(292.5, 6, 0, Some(0.))]);
        assert_eq!(r.contacts.len(), if variant == 0 { 3 } else { 2 });
        let short = s
            .events()
            .iter()
            .find(|e| matches!(e.kind, EventKind::Register { object: 20149, .. }))
            .unwrap();
        assert_eq!((short.skill.id, short.time), (67, 292.5));
        let hit = s
            .events()
            .iter()
            .find(|e| e.entity == short.entity && matches!(e.kind, EventKind::Write { .. }))
            .unwrap();
        assert_eq!((hit.skill, hit.cast), (short.skill, short.cast));
        // A binding can replace the diagnostic, but silently muting the wave
        // must not make the test pass.
        let mut hit_cues = 0;
        for event in s.events() {
            match &event.kind {
                EventKind::Missing { kind_name, name } => {
                    assert_eq!((*kind_name, name.as_str()), ("voice", "ASTROM_HIT_LIGHT"));
                }
                EventKind::Voice { .. } if event.entity == short.entity => {}
                _ => continue,
            }
            assert_eq!(
                (event.skill, event.entity, event.time),
                (short.skill, short.entity, hit.time)
            );
            hit_cues += 1;
        }
        assert_eq!(hit_cues, 1);
        assert_eq!(
            r.voices
                .iter()
                .filter(|(_, key)| key == "FAST_CHANGE_WEAPON")
                .count(),
            usize::from(variant == 0)
        );
    }
}

#[test]
fn fixed_lightsabre_attacks_do_not_grant_a_switch_buff_or_spawn_a_wave() {
    for id in [46, 67, 86] {
        let mut s = start(0, 1, true);
        if id == 67 {
            assert!(tap(&mut s, "A"));
        } else {
            assert!(s.press_skill(SkillKey::new(0, 1, id), 0));
            s.input("A", false);
        }
        s.advance(7500.);
        let r = s.report();
        assert_eq!(r.begin[0], (0., id));
        assert!(!r.contacts.is_empty() && r.refused.is_empty());
        assert!(!r.objects.iter().any(|(_, object)| *object == WAVE));
        assert!(!r.buffs.iter().any(|(_, key)| key == "weaponSwitch"));
        assert_eq!(s.world().actor().weapon, "light");
        assert_eq!(s.world().var("switchAt"), 0.);
    }
}

#[test]
fn draw_sword_can_grant_deft_grip_without_using_the_manual_switch_lockout() {
    for (dir, target, hits) in [(1, true, 2), (-1, true, 1), (1, false, 0)] {
        let mut s = start(0, dir, target);
        assert!(s.press_skill(DRAW, 1));
        s.input("A", false);
        s.advance(1209.);
        let w = s.world();
        assert_eq!(w.actor().weapon, "light");
        assert_eq!(w.var("switchAt"), 0.);
        assert_eq!(w.has("weaponSwitch"), target);
        let r = s.report();
        assert_eq!(r.contacts.len(), hits);
        assert_eq!(r.hits.len(), hits);
        assert_eq!(
            r.objects.iter().filter(|(_, id)| *id == WAVE).count(),
            usize::from(target)
        );
        if target {
            let b = w.buffs()["weaponSwitch"];
            assert_eq!(b.origin.request.key, GRIP);
            assert_eq!(b.start, r.contacts[0].0);
            assert_eq!(w.var("switchSpeed"), 25.5);
        }
        assert!(s.select(GRIP, 0));
        assert!(tap(&mut s, "linked"));
        let w = s.world();
        assert_eq!(w.actor().weapon, "short");
        assert_eq!((w.var("switchSpeed"), w.var("switchAt")), (15., 5709.));
        assert_eq!(w.buffs()["weaponSwitch"].until, 16209.);
        assert!(w.cooldown(9) > 0.);
        assert!(s.report().refused.is_empty());
    }
}
