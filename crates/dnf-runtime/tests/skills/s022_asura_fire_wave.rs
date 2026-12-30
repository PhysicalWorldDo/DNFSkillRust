use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const FIRE: SkillKey = SkillKey::new(0, 4, 22);
const HEAD: u32 = 109049114;
const POLE: u32 = 20024;

#[test]
fn swift_flame_counts_spent_brands_only_while_the_speed_buff_is_live() {
    for (variant, brands, spent) in [(2, 0, 0), (2, 1, 1), (2, 5, 3), (0, 5, 0), (1, 5, 0)] {
        let mut scene = Scenario::new(FIRE, variant).unwrap();
        scene.options["brands"] = brands.into();
        scene.options["targets"] = json!([]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.play_to(409.5);
        assert_eq!(s.world().var("brands"), f64::from(brands - spent));
        let walk = |s: &mut Session| {
            let start = s.world().actor().pose.x;
            s.input("right", true);
            s.advance(390.);
            s.input("right", false);
            s.world().actor().pose.x - start
        };
        let base = 225. * 0.39;
        assert!((walk(&mut s) - base * (1. + f64::from(spent) * 0.05)).abs() < 1e-6);
        s.advance(7000.);
        assert!(!s.world().has("fireSpeed"));
        assert!((walk(&mut s) - base).abs() < 1e-6);
    }
}

fn fire(variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(FIRE, variant).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(crate::media(), scene).unwrap()
}

#[test]
fn head_shares_three_hits_across_the_pillars_and_survives_recovery() {
    for variant in [0, 2] {
        let mut s = fire(variant, 1, true);
        s.play_to(292.5);
        let objects = s.world().objects();
        assert_eq!(objects.len(), 4);
        let owner = &objects[0].track;
        assert_eq!(owner.object, Some(HEAD));
        assert!(
            owner
                .table
                .as_ref()
                .unwrap()
                .path
                .ends_with("/firewavepoleexp.atk")
        );
        let entity = owner.origin.entity;
        let boxes = owner.fields.as_ref().unwrap();
        assert_eq!(boxes.len(), 1);
        // Measured frame 1 width is 176 in normal form and 211.2 with VP2.
        let width = if variant == 2 { 211.2 } else { 176. };
        assert!((boxes[0][3] - boxes[0][0] - width).abs() < 0.01);
        s.play_to(1170.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().objects().len(), 4);
        assert!(
            s.world().objects()[1]
                .track
                .motion
                .clock
                .path
                .ends_with("/ground_flame_ground_normal.ani")
        );
        s.play_to(2808.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty(), "{r:?}");
        assert!((r.end[0].0 - 381.).abs() < 19.5);
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [HEAD, POLE, POLE, POLE]
        );
        assert!(r.objects.iter().all(|o| (o.0 - 204.).abs() < 19.5));
        let attacks = r
            .hits
            .iter()
            .filter(|h| h.2 == "attack")
            .map(|h| h.0)
            .collect::<Vec<_>>();
        assert_eq!(attacks.len(), 3, "{attacks:?}");
        for (at, native) in attacks.iter().zip([277., 479., 680.]) {
            assert!((at - native).abs() < 19.5, "{attacks:?}");
        }
        for e in s.events() {
            if matches!(&e.kind, EventKind::Accept { .. }) {
                assert_eq!(e.entity, entity);
            }
        }
        assert_eq!(r.removals.len(), 4);
        for ((at, _), native) in r.removals.iter().zip([2372., 2535., 2706., 2706.]) {
            assert!((at - native).abs() < 19.5, "{:?}", r.removals);
        }
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn poles_face_away_from_the_bag_and_never_attack_on_their_own() {
    for variant in [0, 2] {
        for (dir, bag) in [(-1, true), (1, false)] {
            let mut s = fire(variant, dir, bag);
            s.play_to(234.);
            let poles = s
                .world()
                .objects()
                .iter()
                .filter(|o| o.track.object == Some(POLE))
                .collect::<Vec<_>>();
            assert_eq!(poles.len(), 3);
            for (o, x) in poles.iter().zip([120., 220., 320.]) {
                let t = &o.track;
                assert_eq!((t.pose.x, t.pose.y), (613. + x * f64::from(dir), 256.));
                assert!(t.strike().is_none());
            }
            s.play_to(2810.);
            assert!(s.report().hits.is_empty() && s.world().objects().is_empty());
        }
    }
}

#[test]
fn vp1_keeps_the_separate_sword_and_no_fire_head() {
    for (dir, bag) in [(1, true), (1, false), (-1, false)] {
        let mut s = fire(1, dir, bag);
        s.play_to(429.);
        let sword = &s.world().objects()[0].track;
        assert!(
            sword
                .motion
                .clock
                .path
                .ends_with("/firewavecpwaveend_00.ani")
        );
        // x=905 at tail entry, x=906 on its next update.
        assert!((292.0..=293.0).contains(&((sword.pose.x - 613.) * f64::from(dir))));
        assert_eq!(sword.pose.z, 145.);
        s.play_to(1500.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 109126665);
        assert!((r.objects[0].0 - 121.).abs() < 19.5);
        assert!((r.end[0].0 - 301.).abs() < 19.5);
        assert!((r.removals[0].0 - 1325.).abs() < 19.5);
        assert_eq!(r.contacts.len(), usize::from(bag));
        assert!(s.world().objects().is_empty());
    }
}
