use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;

const QUICK_STANDING: SkillKey = SkillKey::new(0, 1, 190);
const MANUAL: u32 = 0;
const DRILL: u32 = 1;

fn scene(variant: u32) -> Scenario {
    let mut scene = Scenario::new(QUICK_STANDING, variant).unwrap();
    scene.options["hp"] = 1000.into();
    scene.options["mp"] = 2.into();
    scene.options["cubes"] = 0.into();
    scene
}

fn knock_down(s: &mut Session) {
    assert!(s.input("linked", true));
    s.advance(39.);
    s.input("linked", false);
    s.advance(39.);
    assert_eq!(s.world().active().unwrap().stage.motion, "down");
}

#[test]
fn standing_jump_does_not_spend_quick_standing_or_create_a_down_state() {
    let media = crate::media();
    // Two 7142 standing C presses, both entering Jump.ani from frame 0.
    // Session receives the resolved jump button, not a downed skill request.
    for release in [50.452, 52.481] {
        let mut scene = scene(MANUAL);
        scene.options["dir"] = (-1).into();
        scene.options["targets"] = serde_json::json!([]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        let initial = s.world().actor().pose;
        assert!(s.input("jump", true));
        s.advance(release);
        s.input("jump", false);
        s.advance(526. - release);
        assert!(s.world().actor().pose.z > 100.);
        s.advance(600.);
        assert_eq!(s.world().actor().pose, initial);
        assert!(s.world().active().is_none());
        let r = s.report();
        assert_eq!(r.begin, [(0., 0)]);
        assert_eq!(r.motions.len(), 1);
        assert!(r.motions[0].1.ends_with("/jump.ani"));
        assert!(r.refused.is_empty() && r.costs.is_empty() && r.buffs.is_empty());
        assert_eq!(s.world().cooldown(190), 0.);
    }
}

#[test]
fn manual_requires_an_active_knockdown_and_enough_mp() {
    let media = crate::media();
    let mut s = Session::new(media.clone(), scene(MANUAL)).unwrap();
    assert!(!s.press_skill(QUICK_STANDING, MANUAL));
    assert!(s.input("damage", true));
    s.input("damage", false);
    assert_eq!(s.world().actor().hp, 900);
    assert!(!s.press_skill(QUICK_STANDING, MANUAL));
    knock_down(&mut s);
    s.advance(1501.5 - 78.);
    assert!(s.world().active().is_none());
    assert!(!s.press_skill(QUICK_STANDING, MANUAL));
    assert_eq!(s.world().actor().mp, 2);
    assert_eq!(s.world().cooldown(190), 0.);
    let r = s.report();
    assert_eq!(r.refused.len(), 3);
    assert!(r.costs.is_empty() && r.buffs.is_empty() && r.objects.is_empty());

    for variant in [MANUAL, DRILL] {
        let mut scene = scene(variant);
        scene.options["mp"] = 0.into();
        let mut s = Session::new(media.clone(), scene).unwrap();
        if variant == MANUAL {
            knock_down(&mut s);
        }
        assert!(!s.press_skill(QUICK_STANDING, variant));
        assert_eq!(s.report().refused, [(s.world().now(), "mp".into())]);
        assert_eq!(s.world().active().is_some(), variant == MANUAL);
        assert_eq!(s.world().cooldown(190), 0.);
    }
}

#[test]
fn a_hit_before_sitting_interrupts_the_drill_without_granting_rebound() {
    let media = crate::media();
    let mut s = Session::new(media, scene(DRILL)).unwrap();
    s.play_to(195.);
    assert_eq!(s.world().active().unwrap().stage.motion, "down");
    assert!(s.input("damage", true));
    s.input("damage", false);
    s.play_to(1100.);
    let r = s.report();
    assert_eq!(r.end, [(195., 190, "interrupted".into())]);
    assert_eq!(r.motions.len(), 1);
    assert!(r.buffs.is_empty());
    assert_eq!((s.world().actor().hp, s.world().actor().mp), (900, 1));
}

#[test]
fn both_demos_protect_the_seated_actor_and_expire_the_rebound_marker() {
    let media = crate::media();
    for (variant, hp, sit, rise, expiry_tick) in [
        (MANUAL, 900, 78., 380.25, 682.5),
        (DRILL, 1000, 380.25, 682.5, 994.5),
    ] {
        let mut s = Session::new(media.clone(), scene(variant)).unwrap();
        let initial = s.world().actor().pose;
        s.play_to(39.);
        let down = s.world().active().unwrap();
        assert_eq!(down.skill(), if variant == MANUAL { 0 } else { 190 });
        assert_eq!(down.stage.motion, "down");
        // The manual linked input injects a 100 HP loss. Only damage
        // below goes through the incoming attack path.
        assert_eq!(s.world().actor().hp, hp);
        s.play_to(sit + 292.5);
        assert_eq!(s.world().active().unwrap().stage.motion, "sit");
        assert!(!s.world().held("A") && !s.world().has("rebound"));
        assert!(s.input("damage", true));
        s.input("damage", false);
        assert!(
            s.events()
                .iter()
                .any(|e| matches!(e.kind, EventKind::Incoming { accepted: 0 }))
        );
        assert_eq!(s.world().actor().hp, hp);
        s.play_to(expiry_tick - 19.5);
        assert!(s.world().active().is_none());
        let buff = s.world().buffs()["rebound"];
        assert_eq!(buff.origin.request.key, QUICK_STANDING);
        assert_eq!((buff.start, buff.until), (rise, rise + 300.));
        s.play_to(expiry_tick);
        assert!(!s.world().has("rebound"));
        assert!(s.input("damage", true));
        assert_eq!(s.world().actor().hp, hp - 100);
        assert_eq!(s.world().actor().pose, initial);
        let r = s.report();
        assert_eq!(r.motions.len(), 2);
        assert_eq!(r.motions[1].0, sit);
        assert_eq!(r.buffs, [(rise, "rebound".into())]);
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert!(r.hits.is_empty() && r.contacts.is_empty() && r.objects.is_empty());
        assert_eq!(r.targets, [("1".into(), 0)]);
    }
}

#[test]
fn held_shortcut_extends_sitting_until_release_or_the_level_cap() {
    let media = crate::media();
    // First whole update at or past 3000 ms of sitting in each route.
    for (variant, limit_tick) in [(MANUAL, 3081.), (DRILL, 3393.)] {
        for release in [true, false] {
            let mut s = Session::new(media.clone(), scene(variant)).unwrap();
            if variant == MANUAL {
                knock_down(&mut s);
            }
            assert!(s.press_skill(QUICK_STANDING, variant));
            let until = if release { 1209. } else { limit_tick - 19.5 };
            s.advance(until - s.world().now());
            assert_eq!(s.world().active().unwrap().stage.motion, "sit");
            if release {
                s.input("A", false);
            }
            s.advance(19.5);
            assert!(s.world().active().is_none() && s.world().has("rebound"));
            assert_eq!(s.report().costs.len(), 1);
            s.reset();
            assert!(!s.world().has("rebound") && !s.world().held("A"));
            assert_eq!(s.world().cooldown(190), 0.);
            assert_eq!((s.world().actor().hp, s.world().actor().mp), (1000, 2));
        }
    }
}

#[test]
fn cooldown_rejects_without_consuming_the_second_knockdown_or_spending_twice() {
    let media = crate::media();
    for (variant, first, retry) in [(MANUAL, 78., 4582.5), (DRILL, 0., 4504.5)] {
        let mut s = Session::new(media.clone(), scene(variant)).unwrap();
        s.play_to(retry - 97.5);
        if variant == MANUAL {
            knock_down(&mut s);
        } else {
            s.advance(78.);
        }
        assert!(!s.press_skill(QUICK_STANDING, variant));
        assert_eq!(s.report().refused, [(retry - 19.5, "cooldown".into())]);
        assert_eq!(s.world().actor().mp, 1);
        s.advance(19.5);
        assert!(s.press_skill(QUICK_STANDING, variant));
        s.input("A", false);
        s.advance(800.);
        assert_eq!(
            s.report().costs,
            [(first, 1, 0, Some(4500.)), (retry, 1, 0, Some(4500.))]
        );
        assert!(s.world().active().is_none());
        assert_eq!(s.world().actor().mp, 0);
        assert!(s.input("right", true));
        s.advance(39.);
        assert!(s.world().actor().pose.x > 613.);
    }
}
