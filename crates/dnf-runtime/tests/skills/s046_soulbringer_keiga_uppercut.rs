//! 7142 single casts used a katana and were already on GhostStepUpper.
//! Manual buff input, interruption and equipment changes are practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const UPPER: SkillKey = SkillKey::new(0, 2, 46);
const KEIGA: SkillKey = SkillKey::new(0, 2, 18);
const GHOST: &str = "character/swordman/animation/ghoststepupper.ani";
const ARC: &str = "character/swordman/effect/animation/upperslash1.ani";

fn scene(key: SkillKey, dir: i32, empty: bool) -> Scenario {
    let mut s = Scenario::new(key, 0).unwrap();
    s.options["dir"] = dir.into();
    s.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":4675375616_i64}])
    };
    s
}

fn check_arc(s: &Session, frame: i32) {
    let body = s.world().active().unwrap();
    let [arc] = s.world().effects() else {
        panic!("expected one uppercut arc at {} ms", s.world().time());
    };
    assert_eq!(body.motion.clock.path, GHOST);
    assert_eq!(arc.track.motion.clock.path, ARC);
    assert_eq!(arc.track.request().key, UPPER);
    assert_eq!(arc.track.origin.cast, body.origin.cast);
    assert_eq!(arc.depth, 1);
    assert_eq!(arc.track.rate, body.rate);
    assert_eq!(arc.track.frame, frame);
    assert_eq!(arc.track.pose.dir, body.pose.dir);
    assert_eq!(arc.track.from.x, 613. + 13. * f64::from(body.pose.dir));
    // The attached effect samples the owner before the next movement substep.
    assert!((arc.track.pose.x - body.pose.x).abs() <= 1.);
    assert_eq!((arc.track.pose.y, arc.track.pose.z), (255., 0.));
}

#[test]
fn ghost_blades_start_on_frame_two_and_the_arc_keeps_the_hit_stop_timing() {
    let media = crate::media();
    let mut s = Session::new(media, scene(UPPER, 1, false)).unwrap();
    assert_eq!(s.world().actor().weapon, "katana");
    s.play_to(78.);
    let body = s.world().active().unwrap();
    assert_eq!(
        (body.stage.motion.as_str(), body.frame, body.rate),
        ("432", 2, 1.485)
    );
    assert!(body.stage.armor && body.freeze > 0.);
    let cast = body.origin.cast;
    let scripts = &s.media().scripts;
    let motion = scripts.motion(&body.motion.clock.path).unwrap();
    // Idle also uses 10001/10002. Check the actual weapon clips on this motion.
    for (id, suffix) in [
        (10001, "/newghoststepnormalattackeffectd_00.ani"),
        (10002, "/newghoststepnormalattackeffectd_01.ani"),
    ] {
        let child = motion
            .layers
            .iter()
            .find(|l| l.layer_id == Some(id))
            .unwrap();
        assert_eq!(child.start_frame, 2);
        assert!(child.clip.ends_with(suffix));
        let clip = scripts.motion(&child.clip).unwrap();
        let images: Vec<_> = clip
            .frames
            .iter()
            .flat_map(|f| &f.images)
            .map(|i| i.index)
            .collect();
        assert_eq!(images, [12, 13, 14, 15]);
    }
    s.play_to(156.);
    assert!(s.world().effects().is_empty());
    // layer_insert reads 100%, then layer_present and frames 1..3 read 148.5%.
    for (at, frame) in [(175.5, 0), (214.5, 1), (253.5, 2), (292.5, 3), (429., 3)] {
        s.play_to(at);
        check_arc(&s, frame);
    }
    s.play_to(448.5);
    let r = s.report();
    assert_eq!(r.begin, [(0., 46)]);
    assert_eq!(r.costs, [(0., 0, 0, Some(2000.))]);
    assert_eq!(r.contacts, [(68.25, "1".into())]);
    assert_eq!(r.hits, [(68.25, "1".into(), "attack1".into(), 0)]);
    assert_eq!(r.effects, [(175.5, ARC.into())]);
    assert_eq!(r.releases, [(438.75, ARC.into())]);
    assert_eq!(r.end, [(438.75, 46, "complete".into())]);
    assert!((r.actor[0] - 643.).abs() <= 1.);
    assert!(s.world().effects().is_empty() && s.world().active().is_none());
    assert!(r.missing.is_empty() && r.refused.is_empty() && r.objects.is_empty());
    assert!(s.events().iter().any(|e| matches!(&e.kind,
        EventKind::Install { slot, key, .. } if slot == "10" && key == "attack1")));
    // 7142 reports 2160.51099 for 46 after the nested 174 calculation.
    let write = s.events().iter().find_map(|e| match &e.kind {
        EventKind::Write {
            damage_input: Some(input),
            ..
        } => Some((e.skill, e.cast, e.entity, input.attack)),
        _ => None,
    });
    assert_eq!(write, Some((UPPER, cast, 0, 2160)));
}

#[test]
fn facing_away_or_swinging_into_empty_space_holds_the_last_frame_without_a_hit() {
    let media = crate::media();
    // The bag stays at world X=713 when facing left. Left empty is a practice control.
    for (dir, empty) in [(-1, false), (1, true), (-1, true)] {
        let mut s = Session::new(media.clone(), scene(UPPER, dir, empty)).unwrap();
        assert_eq!(s.world().targets().len(), usize::from(!empty));
        assert!(s.world().targets().iter().all(|t| t.pose.x == 713.));
        s.play_to(97.5);
        assert!(s.world().effects().is_empty());
        for (at, frame) in [(117., 0), (136.5, 1), (175.5, 2), (214.5, 3), (351., 3)] {
            s.play_to(at);
            check_arc(&s, frame);
            assert_eq!(s.world().effects()[0].track.pose.dir, dir);
        }
        s.play_to(390.);
        let r = s.report();
        assert!(r.hits.is_empty() && r.contacts.is_empty() && r.objects.is_empty());
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.effects, [(102.375, ARC.into())]);
        assert_eq!(r.releases, [(365.625, ARC.into())]);
        assert_eq!(r.end, [(365.625, 46, "complete".into())]);
        assert!((r.actor[0] - (613. + 30. * f64::from(dir))).abs() <= 1.);
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
}

#[test]
fn manual_keiga_keeps_the_arc_on_the_uppercut_cast_and_interrupt_releases_it() {
    let media = crate::media();
    let mut setup = scene(UPPER, 1, true);
    setup.options["prepared"] = false.into();
    setup.options["speed"] = 125.into();
    let mut s = Session::new(media, setup).unwrap();
    assert!(s.press_skill(KEIGA, 0));
    s.input("A", false);
    s.advance(1950.);
    let source = s.world().buffs()["keiga"].origin.cast;
    assert!(s.press_skill(UPPER, 0));
    s.input("A", false);
    s.advance(370.5);
    check_arc(&s, 3);
    let arc = &s.world().effects()[0].track;
    assert_eq!(arc.rate, 1.25);
    assert_ne!(arc.origin.cast, source);
    let at = s.world().time();
    assert!(s.input("interrupt", true));
    assert_eq!(s.report().releases.last(), Some(&(at, ARC.to_owned())));
    assert!(s.world().effects().is_empty());
    assert!(!s.press_skill(UPPER, 0));
    assert_eq!(s.report().refused, [(at, "cooldown".into())]);
    s.reset();
    assert!(!s.world().has("keiga") && s.world().effects().is_empty());
    s.play_to(156.);
    assert_eq!(s.world().active().unwrap().stage.motion, "attack3");
    assert_eq!(s.world().effects()[0].track.rate, 1.);
}

#[test]
fn other_weapons_and_the_weapon_master_keep_their_own_arc_rules() {
    let media = crate::media();
    let master = SkillKey::new(0, 1, 46);
    for (key, weapon, motion, held) in [
        (UPPER, "short", "432", false),
        (master, "katana", "attack3", false),
        (master, "light", "attack3", true),
    ] {
        let mut setup = scene(key, 1, true);
        setup.options["weapon"] = weapon.into();
        let mut s = Session::new(media.clone(), setup).unwrap();
        s.play_to(156.);
        let body = s.world().active().unwrap();
        assert_eq!(body.stage.motion, motion);
        let arc = &s.world().effects()[0].track;
        assert_eq!(arc.motion.clock.path, ARC);
        assert_eq!(arc.rate, if held { body.rate } else { 1. });
        s.play_to(780.);
        let r = s.report();
        assert_eq!(r.releases.len(), 1);
        assert_eq!(r.releases[0].1, ARC);
        assert_eq!(r.releases[0].0 == r.end[0].0, held);
    }
}
