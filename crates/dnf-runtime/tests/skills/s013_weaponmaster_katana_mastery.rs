//! The 7142 preset used a lightsabre for Secret Sword Art. Katana ranks,
//! rolls and wound timers below exercise the Rust practice rules only.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const MASTERY: SkillKey = SkillKey::new(0, 1, 13);
const SLASH: SkillKey = SkillKey::new(0, 1, 67);
const FIRST_PROC: u32 = 0x25ce; // First status draw is 23.6%.

fn scene(key: SkillKey, variant: u32) -> Scenario {
    let mut scene = Scenario::new(key, variant).unwrap();
    scene.options["targets"] = json!([{"x":713, "y":255, "dir":1, "mode":"lock"}]);
    scene
}

#[test]
fn katana_demo_toggle_preserves_the_weapon_and_the_underlying_attack() {
    let media = crate::media();
    for variant in [0, 1] {
        for (button, skill, motion) in [
            ("A", 67, "weaponcomboblade1.ani"),
            ("X", 174, "/attack1.ani"),
        ] {
            let mut scene = scene(MASTERY, variant);
            scene.options["seed"] = FIRST_PROC.into();
            scene.options["mp"] = 6.into();
            let mut s = Session::new(media.clone(), scene).unwrap();
            let actor = s.world().actor();
            assert_eq!(actor.weapon, "katana");
            assert_eq!(actor.passives[&13], if variant == 0 { 22 } else { 0 });
            assert!(!s.press_skill(MASTERY, variant));
            if button == "A" {
                s.play_to(600.);
            } else {
                assert!(s.input("X", true));
                s.advance(39.);
                s.input("X", false);
                s.advance(561.);
            }
            let r = s.report();
            assert!(r.missing.is_empty() && r.refused.is_empty());
            assert_eq!(r.begin, [(0., skill)]);
            assert!(r.motions[0].1.ends_with(motion));
            assert!(r.objects.is_empty() && s.world().active().is_none());
            assert_eq!(s.world().ready_at(13), None);
            assert_eq!(s.world().actor().mp, if button == "A" { 0 } else { 6 });
            assert_eq!(r.contacts.len(), 1);
            assert_eq!(r.hits.len(), 1);
            let target = &s.world().targets()[0];
            if variant == 0 {
                let hit = r.contacts[0].0;
                assert_eq!(r.states, [(hit, "wound".into())]);
                assert_eq!(target.marks["wound"].0, 1);
                assert_eq!(target.statuses["wound"], hit + 3300.);
                assert!(s.events().iter().any(|e| matches!(
                    &e.kind,
                    EventKind::Status { target: id, name: "wound", .. }
                        if id == &target.id && e.skill.id == skill
                )));
            } else {
                assert!(r.states.is_empty() && target.marks.is_empty());
            }
            s.reset();
            assert!(s.events().is_empty() && s.world().targets()[0].marks.is_empty());
            s.advance(4000.);
            assert!(s.report().hits.is_empty() && s.world().targets()[0].statuses.is_empty());
        }
        let mut short = scene(MASTERY, variant);
        short.options["mp"] = 5.into();
        let mut s = Session::new(media.clone(), short).unwrap();
        s.play_to(4000.);
        let r = s.report();
        assert_eq!(r.refused, [(0., "mp".into())]);
        assert!(
            r.begin.is_empty() && r.costs.is_empty() && r.hits.is_empty() && r.states.is_empty()
        );
        assert_eq!(s.world().actor().mp, 5);
        assert!(s.world().ready_at(67).is_none() && s.world().ready_at(13).is_none());
    }
}

#[test]
fn katana_free_slash_checks_rank_roll_and_target_before_marking() {
    let media = crate::media();
    // 39% lies between the 37% chance at rank 10 and 43% at rank 22.
    let between = 0xc11;
    for (rank, seed, immune, x, wound) in [
        (9, FIRST_PROC, false, 713, false),
        (10, FIRST_PROC, false, 713, true),
        (10, between, false, 713, false),
        (22, between, false, 713, true),
        (22, FIRST_PROC, true, 713, false),
        (22, FIRST_PROC, false, 1100, false),
    ] {
        let mut scene = scene(SLASH, 0);
        scene.options["weapon"] = "katana".into();
        scene.options["passives"] = json!({"13":rank});
        scene.options["seed"] = seed.into();
        scene.options["targets"][0]["x"] = x.into();
        scene.options["targets"][0]["controlImmune"] = immune.into();
        let mut s = Session::new(media.clone(), scene).unwrap();
        let roll = s.world().status_sample();
        assert!(s.press_skill(SLASH, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(600.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.contacts.len(), usize::from(x == 713));
        assert_eq!(
            s.world().status_sample() != roll,
            rank >= 10 && !immune && x == 713
        );
        assert_eq!(s.world().targets()[0].marks.contains_key("wound"), wound);
        s.advance(3500.);
        let hits = s.report().hits;
        assert_eq!(hits.len(), r.contacts.len() + usize::from(wound));
        if wound {
            assert_eq!(hits[1].2, "scar_boom_s");
        }
    }
}

#[test]
fn katana_rank_cannot_turn_a_lightsabre_follow_up_into_a_wound() {
    let media = crate::media();
    // Keep the actual weapon by selecting 67. Selecting 13 equips a katana.
    for (dir, empty) in [(1, false), (1, true), (-1, false)] {
        let run = |rank| {
            let mut scene = scene(SLASH, 0);
            scene.options["dir"] = dir.into();
            scene.options["passives"] = json!({"13":rank});
            if empty {
                scene.options["targets"] = json!([]);
            }
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert_eq!(s.world().actor().weapon, "light");
            assert_eq!(s.world().actor().passives[&13], rank);
            s.play_to(4000.);
            let r = s.report();
            assert!(r.missing.is_empty() && r.refused.is_empty());
            assert_eq!(r.begin, [(0., 67)]);
            assert!(r.motions[0].1.ends_with("weaponcombolight1.ani"));
            assert_eq!(r.contacts.len(), if empty { 0 } else { 2 });
            assert_eq!(r.hits.len(), r.contacts.len());
            assert!(
                r.hits
                    .iter()
                    .all(|(_, id, key, _)| id == "1" && key == "attack1")
            );
            if empty {
                assert!(r.objects.is_empty() && r.states.is_empty());
            } else {
                assert_eq!(r.objects, [(r.contacts[0].0, 20029)]);
                assert!(r.states.iter().all(|(_, name)| name != "wound"));
            }
            // Net damage is zero on a locked bag. Compare the inputs too.
            let attacks: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| match &e.kind {
                    EventKind::Write { damage_input, .. } => {
                        Some(damage_input.expect("lightsabre slash coefficient").attack)
                    }
                    _ => None,
                })
                .collect();
            (r.contacts, attacks, r.states, r.objects, r.end)
        };
        assert_eq!(run(0), run(22));
    }
}

#[test]
fn katana_wound_expires_only_on_the_target_that_passed_its_roll() {
    let media = crate::media();
    let mut scene = scene(MASTERY, 0);
    // The catalog seed rolls 67% then 18% on two simultaneous contacts.
    scene.options["targets"] = json!([
        {"id":"first", "x":713, "mode":"lock"},
        {"id":"second", "x":693, "mode":"lock"}
    ]);
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(500.);
    let r = s.report();
    assert!(r.missing.is_empty() && r.refused.is_empty());
    assert_eq!(r.contacts.len(), 2);
    let hit = r.contacts[0].0;
    assert_eq!(r.contacts, [(hit, "first".into()), (hit, "second".into())]);
    let targets = s.world().targets();
    assert!(targets[0].marks.is_empty());
    let (_, until, _, _) = targets[1].marks["wound"];
    assert_eq!(until, hit + 3300.);
    s.play_to(until - 1.);
    assert_eq!(s.report().hits.len(), 2);
    s.play_to(until + 4000.);
    let hits = s.report().hits;
    assert_eq!(hits.len(), 3);
    let (time, target, key, _) = &hits[2];
    assert!((until..until + s.world().base_step()).contains(time));
    assert_eq!((target.as_str(), key.as_str()), ("second", "scar_boom_s"));
    assert!(
        s.world()
            .targets()
            .iter()
            .all(|t| t.marks.is_empty() && !t.statuses.contains_key("wound"))
    );
}

#[test]
fn katana_wounds_refresh_every_third_stack_and_detonate_once_at_seventeen() {
    let media = crate::media();
    let mut scene = scene(SLASH, 0);
    scene.options["weapon"] = "katana".into();
    // Seventeen consecutive successful draws at rank 22, using real inputs.
    scene.options["seed"] = 0x7895b.into();
    let mut s = Session::new(media, scene).unwrap();
    let mut until = 0.;
    for count in 1..=17 {
        assert!(s.press_skill(SLASH, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(468.);
        assert!(s.world().active().is_none());
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.contacts.len(), count);
        let hit = r.contacts[count - 1].0;
        let target = &s.world().targets()[0];
        if count == 17 {
            assert!(target.marks.is_empty() && !target.statuses.contains_key("wound"));
            assert_eq!(r.hits.len(), 18);
            assert_eq!(
                r.hits[17],
                (hit, target.id.clone(), "scar_boom_h".into(), 0)
            );
        } else {
            assert_eq!(r.hits.len(), count);
            if count == 1 {
                until = hit + 3300.;
            } else if count % 3 == 0 {
                until = hit + 3000.;
            }
            let (stacks, expiry, _, _) = target.marks["wound"];
            assert_eq!((stacks as usize, expiry), (count, until));
            assert_eq!(target.statuses["wound"], until);
        }
    }
    s.advance(4000.);
    assert_eq!(s.report().hits.len(), 18);
}

#[test]
fn katana_mastery_extends_drive_slash_at_five_then_draw_and_dance_at_seven() {
    let media = crate::media();
    // No targets: the rank gates act before wound or hit-stop processing.
    let run = |id, rank| {
        let mut scene = Scenario::new(SkillKey::new(0, 1, id), u32::from(id == 8)).unwrap();
        scene.options["weapon"] = "katana".into();
        scene.options["passives"] = json!({"13":rank});
        scene.options["targets"] = json!([]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        if id == 9 {
            // Tap again during preparation to request the second slash.
            s.play_to(156.);
            s.input("A", true);
            s.advance(39.);
            s.input("A", false);
        }
        s.play_to(5000.);
        let r = s.report();
        assert_eq!(r.begin, [(0., id)]);
        assert!(r.refused.is_empty() && r.missing.is_empty() && r.contacts.is_empty());
        assert!(s.world().active().is_none());
        r
    };
    assert_eq!([4, 5].map(|lv| run(8, lv).motions.len()), [5, 7]);
    let waves = [6, 7].map(|lv| {
        run(9, lv)
            .objects
            .iter()
            .filter(|(_, id)| *id == 109133604)
            .count()
    });
    assert_eq!(waves, [1, 2]);
    let [slow, quick] = [6, 7].map(|lv| run(73, lv));
    assert!(quick.motions.len() > slow.motions.len());
    assert!(quick.motions[1].0 < slow.motions[1].0);
}
