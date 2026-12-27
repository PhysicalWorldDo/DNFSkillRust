//! Training room 7142, Weapon Master with a lightsabre.
//! The recorded skill request has no held button. Held and incoming inputs
//! below exercise Rust practice separately from the six recorded casts.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const HOP: SkillKey = SkillKey::new(0, 1, 65);

fn tap(dir: i32, empty: bool) -> Scenario {
    let mut scene = Scenario::new(HOP, 0).unwrap();
    scene.inputs[1].time = 0.;
    scene.options["dir"] = dir.into();
    // Both directions have the bag on the right in world coordinates.
    scene.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713, "y":255, "dir":1, "mode":"lock", "hp":4675375616_i64}])
    };
    scene
}

#[test]
fn tap_keeps_the_two_landing_layers_on_the_ground_even_when_facing_away() {
    let media = crate::media();
    for (dir, empty, x, land, end) in [
        (1, false, 662., 438.75, 555.75),
        (1, true, 662., 248.625, 365.625),
        (-1, false, 564., 248.625, 365.625),
    ] {
        let mut s = Session::new(media.clone(), tap(dir, empty)).unwrap();
        s.play_to(156.);
        let peak = s.world().actor().pose;
        assert_eq!((peak.x, peak.z), (613. + 40. * f64::from(dir), 91.));
        assert_eq!(s.world().active().unwrap().frame, 6);
        s.play_to(land + 15.);
        let pose = s.world().actor().pose;
        assert_eq!((pose.x, pose.y, pose.z, pose.dir), (x, 255., 0., dir));
        let [front, bottom] = s.world().effects() else {
            panic!("expected two ground layers")
        };
        assert_eq!((front.depth, bottom.depth), (1, -1));
        for (draw, file) in [
            (front, "hopsmashfrontb_00.ani"),
            (bottom, "hopsmashbottomb_02.ani"),
        ] {
            let t = &draw.track;
            assert!(t.motion.clock.path.ends_with(file));
            assert_eq!(t.origin.cast, s.world().active().unwrap().origin.cast);
            assert_eq!(
                (t.pose.x, t.pose.y, t.pose.z, t.pose.dir),
                (x + 120. * f64::from(dir), 256., 0., dir)
            );
            assert_eq!((t.scale, t.rate), (1.28, 1.));
        }
        s.play_to(1600.);
        let r = s.report();
        assert_eq!(r.end, [(end, 65, "complete".into())]);
        assert_eq!(r.effects.iter().map(|e| e.0).collect::<Vec<_>>(), [land; 2]);
        assert_eq!(r.releases.len(), 2);
        for ((at, path), (released, actual)) in r.effects.iter().zip(&r.releases) {
            assert_eq!(actual, path);
            let duration = if path.ends_with("frontb_00.ani") {
                360.
            } else {
                1020.
            };
            assert!((0.0..=19.5).contains(&(released - at - duration)));
        }
        assert!(r.objects.is_empty() && r.states.is_empty() && r.buffs.is_empty());
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
        assert_eq!(r.voices[2].1, "BEAMSWDB");
        if empty || dir < 0 {
            assert!(r.hits.is_empty() && r.contacts.is_empty());
        } else {
            let mut slots = vec![];
            for event in s.events() {
                match &event.kind {
                    EventKind::Install { slot, .. } => slots.push(slot.as_str()),
                    EventKind::Write { .. } => assert_eq!((event.skill, event.entity), (HOP, 0)),
                    _ => {}
                }
            }
            assert_eq!(slots, ["24", "25"]);
            assert_eq!(r.hits.len(), 3);
            assert_eq!(r.contacts.len(), 3);
            for (hit, at) in r.hits.iter().zip([175.5, 263.25, 346.125]) {
                assert_eq!(*hit, (at, "1".into(), "attack".into(), 0));
            }
        }
    }
}

#[test]
fn skill_coefficient_uses_the_hop_modifiers_and_not_the_basic_attack_vector() {
    let media = crate::media();
    let mut scene = tap(1, false);
    // Both 7142 hit receipts read stat_plus=190. The separate modifier
    // vector for 174 includes skill 112, while 65 uses only 91, 261, 38.
    scene.options["stats"] = json!({"independentBonus":190});
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(600.);
    let powers: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Write {
                damage_input: Some(input),
                ..
            } => input.power,
            _ => None,
        })
        .collect();
    assert_eq!(powers.len(), 3);
    for power in powers {
        // Pre-resolution damage_apply, distinct from the lock bag's HP.
        assert!((power - 74_670.414).abs() < 0.01, "{power}");
    }
}

#[test]
fn holding_the_practice_shortcut_increases_travel_and_dust_without_a_wave() {
    let media = crate::media();
    let mut scene = tap(1, true);
    scene.inputs[1].time = 350.;
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(156.);
    assert_eq!(s.world().actor().pose.z, 0.);
    s.play_to(507.);
    assert!(s.world().actor().pose.x > 750.);
    assert_eq!(s.world().effects().len(), 2);
    for draw in s.world().effects() {
        assert!(draw.track.scale > 1.9);
    }
    s.play_to(1800.);
    let r = s.report();
    assert_eq!(r.begin, [(0., 65)]);
    assert!(r.hits.is_empty() && r.objects.is_empty() && s.world().effects().is_empty());
}

#[test]
fn resource_refusal_and_cooldown_do_not_create_extra_casts() {
    let media = crate::media();
    let mut scene = tap(1, true);
    scene.options["mp"] = 116.into();
    let mut poor = Session::new(media.clone(), scene).unwrap();
    assert!(!poor.press_skill(HOP, 0));
    assert_eq!(poor.report().refused[0].1, "mp");
    assert_eq!(poor.world().cooldown(65), 0.);
    assert!(poor.report().costs.is_empty() && poor.report().begin.is_empty());

    let mut s = Session::new(media, tap(1, true)).unwrap();
    s.play_to(600.);
    assert!(!s.press_skill(HOP, 0));
    assert_eq!(s.report().refused[0].1, "cooldown");
    assert_eq!(s.report().costs, [(0., 117, 0, Some(3600.))]);
    s.advance(3100.);
    assert!(s.press_skill(HOP, 0));
    s.input("A", false);
    s.advance(175.5);
    assert_eq!(s.report().begin.len(), 2);
    s.reset();
    assert_eq!(s.world().cooldown(65), 0.);
    assert!(s.world().active().is_none() && s.world().effects().is_empty());
    assert_eq!(s.world().actor().mp, 10000);
}

#[test]
fn armor_starts_on_the_first_attack_cel_and_does_not_negate_damage() {
    let media = crate::media();
    // Incoming damage is a practice probe of the ANI flags. The native
    // sandbag never attacked the character in the recorded casts.
    for (empty, at, frame, armored) in [
        (true, 156., 6, false),
        (true, 175.5, 7, true),
        (true, 351., 14, true),
        (false, 234., 7, true), // frozen by first contact
        (false, 546., 14, true),
    ] {
        let mut scene = tap(1, empty);
        let mut damage = Input::new(at, "damage", true);
        damage.params = json!({"amount":100,"interrupt":true});
        scene.inputs.push(damage);
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(at);
        assert_eq!(s.world().actor().hp, 9900);
        if !armored {
            assert_eq!(s.report().end, [(at, 65, "interrupted".into())]);
            assert!(s.world().active().is_none());
            continue;
        }
        let active = s.world().active().expect("armor must resist interruption");
        assert_eq!(active.frame, frame);
        assert!(active.stage.armor && !active.stage.invincible);
        s.play_to(1600.);
        let r = s.report();
        assert_eq!(
            r.end,
            [(if empty { 365.625 } else { 555.75 }, 65, "complete".into())]
        );
        assert_eq!(r.hits.len(), if empty { 0 } else { 3 });
        assert_eq!(r.releases.len(), 2);
        assert!(r.buffs.is_empty() && s.world().buffs().is_empty());
    }
}

#[test]
fn forced_end_and_reset_cannot_protect_the_next_takeoff() {
    let media = crate::media();
    let mut s = Session::new(media, tap(1, true)).unwrap();
    s.play_to(195.);
    assert!(s.world().active().unwrap().stage.armor);
    assert!(s.input("interrupt", true));
    assert!(s.world().active().is_none() && s.world().buffs().is_empty());
    s.refresh_cooldowns();
    assert!(s.press_skill(HOP, 0));
    assert!(!s.world().active().unwrap().stage.armor);
    s.input("A", false);
    s.advance(195.);
    assert!(s.world().active().unwrap().stage.armor);
    s.reset();
    s.play_to(156.);
    assert!(!s.world().active().unwrap().stage.armor);
    assert!(s.world().buffs().is_empty());
}
