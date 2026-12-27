//! 7142 Overdrive (action 144). The preset already applies level 10 to
//! Upper Slash. The manual off/on comparisons below use the practice room.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const DRIVE: SkillKey = SkillKey::new(0, 1, 38);
const UPPER: SkillKey = SkillKey::new(0, 1, 46);

fn scene() -> Scenario {
    let mut scene = Scenario::new(DRIVE, 0).unwrap();
    scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]);
    scene
}

fn press(s: &mut Session, key: SkillKey) {
    assert!(s.press_skill(key, 0));
    s.advance(39.);
    s.input("A", false);
}

#[test]
fn both_layers_follow_overdrive_body_and_leave_on_time() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut scene = scene();
        scene.options["dir"] = dir.into();
        if empty {
            scene.options["targets"] = json!([]);
        }
        let mut s = Session::new(media.clone(), scene).unwrap();
        let pose = s.world().actor().pose;
        press(&mut s, DRIVE);
        let body = s.world().active().unwrap();
        assert_eq!((body.stage.motion.as_str(), body.rate), ("271", 1.266));
        assert!(body.motion.clock.path.ends_with("/overdrive_body.ani"));
        // layer_insert reports 100%, but both layer_present and layer_frame
        // give 126.600006%. The fifth start image is visible by 256 ms.
        s.advance(234.);
        let [start] = s.world().effects() else {
            panic!("expected start only")
        };
        assert!(
            start
                .track
                .motion
                .clock
                .path
                .ends_with("/selfbuff_start.ani")
        );
        assert_eq!(
            (start.track.rate, start.track.frame, start.depth),
            (1.266, 4, 1)
        );
        assert_eq!(start.track.pose.z, 149.);
        s.advance(58.5);
        // Native start absent at 320.752 / 321.297 ms. The old 1x layer
        // overlapped the loop until 404.625 ms.
        let [next] = s.world().effects() else {
            panic!("expected loop only")
        };
        assert!(next.track.motion.clock.path.ends_with("/selfbuff_loop.ani"));
        assert_eq!(
            (next.track.rate, next.track.frame, next.depth),
            (1.266, 0, 1)
        );
        assert_eq!(next.track.pose.z, 149.);
        s.advance(117.);
        assert_eq!(s.world().effects()[0].track.frame, 2);
        assert_eq!(s.world().active().unwrap().frame, 11);
        assert!(!s.world().has("overdrive"));
        s.advance(19.5);
        let w = s.world();
        assert!(w.active().is_none() && w.effects().is_empty());
        assert_eq!(w.actor().pose, pose);
        let buff = w.buffs()["overdrive"];
        assert_eq!(
            (buff.start, buff.origin.request.key, w.var("driveRank")),
            (468., DRIVE, 10.)
        );
        assert!(!w.has("autoGuard"));
        let r = s.report();
        assert_eq!(r.begin, [(0., 38)]);
        assert_eq!(r.end, [(468., 38, "complete".into())]);
        assert_eq!(
            r.effects.iter().map(|v| v.0).collect::<Vec<_>>(),
            [0., 312.]
        );
        assert_eq!(r.releases.len(), 2);
        assert_eq!(r.releases[0], (316.875, r.effects[0].1.clone()));
        assert_eq!(r.releases[1], (468., r.effects[1].1.clone()));
        assert_eq!(
            r.voices,
            [(0., "BUFF_OVERDRIVE".into()), (429., "SM_OVERDRIVE".into())]
        );
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.objects.is_empty());
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn preset_upper_slash_keeps_one_overdrive_modifier_after_recasting() {
    let media = crate::media();
    // Actual input and accepted hit offsets from the two pairs of takes.
    for (at, hit) in [
        (0., 63.693),
        (0., 64.593),
        (1483.751, 1545.824),
        (1512.830, 1575.728),
    ] {
        let mut s = Session::new(media.clone(), scene()).unwrap();
        if at > 0. {
            press(&mut s, DRIVE);
            s.advance(at - 39.);
        }
        let cast = s.world().buffs().get("overdrive").map(|b| b.origin.cast);
        assert_eq!(cast.is_some(), at > 0.);
        press(&mut s, UPPER);
        s.advance(3500.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 1);
        assert!((r.contacts[0].0 - hit).abs() <= s.world().base_step());
        assert_eq!(r.hits.len(), 1);
        assert!(r.refused.is_empty() && r.missing.is_empty());
        let write = s
            .events()
            .iter()
            .find(|e| matches!(e.kind, EventKind::Write { .. }))
            .unwrap();
        assert_eq!((write.skill, write.entity), (UPPER, 0));
        let EventKind::Write {
            target,
            key,
            damage_input: Some(input),
            net: 0,
            ..
        } = &write.kind
        else {
            panic!("missing locked-bag write")
        };
        // Both 46 alone and 38 -> 46 emit [485, 320, 100, 260] once
        // on 174. Group 0 applies 1785.24902, raw_6 is 1785.
        assert_eq!(
            (target.as_str(), key.as_str(), input.attack),
            ("1", "attack1", 1785)
        );
        assert_eq!(
            s.world().buffs().get("overdrive").map(|b| b.origin.cast),
            cast
        );
    }
}

#[test]
fn repeated_cast_refreshes_after_cooldown_and_reset_clears_it() {
    let media = crate::media();
    for at in [6587.728, 6583.910] {
        let mut scene = scene();
        scene.options["mp"] = 0.into();
        scene.options["cubes"] = 0.into();
        let mut s = Session::new(media.clone(), scene).unwrap();
        press(&mut s, DRIVE);
        s.advance(741.);
        let first = s.world().buffs()["overdrive"];
        assert!(!s.press_skill(DRIVE, 0));
        assert_eq!(s.report().costs, [(0., 0, 0, Some(4500.))]);
        s.advance(at - 780.);
        assert_eq!(
            s.world().buffs()["overdrive"].origin.cast,
            first.origin.cast
        );
        press(&mut s, DRIVE);
        s.advance(1500.);
        let second = s.world().buffs()["overdrive"];
        assert_ne!(first.origin.cast, second.origin.cast);
        assert_eq!(s.report().costs.len(), 2);
        assert_eq!(s.report().releases.len(), 4);
        assert_eq!(
            s.events()
                .iter()
                .filter(|e| matches!(
                    e.kind,
                    EventKind::RefreshBuff {
                        key: "overdrive",
                        ..
                    }
                ))
                .count(),
            1
        );
        s.reset();
        assert!(!s.world().has("overdrive") && s.world().effects().is_empty());
        assert_eq!(s.world().cooldown(38), 0.);
        assert_eq!(s.world().var("driveRank"), 0.);
    }
}

#[test]
fn interrupted_practice_cast_cannot_grant_overdrive() {
    let media = crate::media();
    for at in [117., 390.] {
        let mut s = Session::new(media.clone(), scene()).unwrap();
        press(&mut s, DRIVE);
        s.advance(at - 39.);
        assert_eq!(s.world().effects().len(), 1);
        assert!(s.input("shift", true));
        s.advance(800.);
        assert!(!s.world().has("overdrive") && s.world().effects().is_empty());
        assert_eq!(s.report().end[0].2, "interrupted");
        assert_eq!(s.world().var("driveRank"), 0.);
    }
}

#[test]
fn practice_basic_and_linked_draw_use_the_active_rank_once() {
    let media = crate::media();
    for (button, owner) in [("X", 174), ("linked", 9)] {
        let coefficient = |level: u32, enabled: bool| {
            let mut scene = scene();
            scene.options["level"] = level.into();
            let mut s = Session::new(media.clone(), scene).unwrap();
            if enabled {
                // Keep the selected rank instead of picking the bar default.
                assert!(s.input("A", true));
                s.input("A", false);
            }
            s.advance(780.);
            assert_eq!(s.world().has("overdrive"), enabled);
            assert!(s.input(button, true));
            s.advance(39.);
            s.input(button, false);
            s.advance(3500.);
            assert!(s.report().missing.is_empty() && s.report().refused.is_empty());
            s.events()
                .iter()
                .find_map(|e| match &e.kind {
                    EventKind::Write {
                        damage_input: Some(input),
                        ..
                    } if e.skill.id == owner => Some(input.attack + 100),
                    _ => None,
                })
                .expect("main attack must connect")
        };
        let base = coefficient(10, false);
        for (level, per_mille) in [(1, 80), (10, 260), (20, 460)] {
            let boosted = coefficient(level, true);
            // Each logged coefficient is truncated after multiplying the
            // unrounded base. Check against that one-unit base interval.
            let factor = 1000 + per_mille;
            assert!(
                (base * factor / 1000..=(base + 1) * factor / 1000).contains(&boosted),
                "{button}, level {level}, base {base}, boosted {boosted}"
            );
        }
    }
}

#[test]
fn practice_demo_uses_weapon_cooldown_and_reset_replays_cleanly() {
    let media = crate::media();
    for weapon in ["light", "katana", "short", "heavy", "blunt"] {
        let mut scene = scene();
        scene.options["weapon"] = weapon.into();
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert_eq!(s.world().actor().weapon, weapon);
        assert_eq!(r.begin, [(0., 38)]);
        let cooldown = if weapon == "light" { 4500. } else { 5000. };
        assert_eq!(r.costs, [(0., 0, 0, Some(cooldown))]);
        assert_eq!(r.buffs, [(468., "overdrive".into())]);
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert!(s.world().has("overdrive") && s.world().effects().is_empty());
        s.replay();
        assert_eq!(s.report().buffs, r.buffs);
        assert_eq!(s.report().releases, r.releases);
    }
}
