use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn quake(variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(0, 4, 57), variant).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["brands"] = 1.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(crate::media(), scene).unwrap()
}

#[test]
fn direct_cast_is_anchored_to_the_caster_even_with_a_target_behind() {
    for variant in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = quake(variant, dir, bag);
            s.play_to(292.5);
            let field = &s.world().objects()[0].track;
            assert_eq!(field.object, Some(109073695));
            assert_eq!(field.pose.x, 613. + 200. * f64::from(dir));
            assert_eq!(field.pose.y, 255.);
            assert_eq!(field.stage.scale, if variant == 1 { 1.25 } else { 1. });
            s.play_to(2500.);
            let r = s.report();
            assert!(r.missing.is_empty() && r.refused.is_empty());
            assert!(
                r.effects
                    .iter()
                    .any(|e| e.1.ends_with("/shockwaveareanewbottom_06.ani"))
            );
            assert!((r.end[0].0 - 618.).abs() < 19.5, "{:?}", r.end);
            let release = r.removals.iter().find(|o| o.1 == 109073695).unwrap().0;
            assert!((release - 883.).abs() < 19.5, "{release}");
            let contact = bag && (dir == 1 || variant == 1);
            let rings = r.objects.iter().filter(|o| o.1 == 30582).count();
            assert_eq!(
                rings,
                if !contact {
                    0
                } else if variant == 1 {
                    1
                } else {
                    8
                },
                "{variant}/{dir} {bag}"
            );
            assert_eq!(
                s.world().var("brands"),
                if contact && variant == 1 { 5. } else { 1. }
            );
            assert!(s.world().objects().is_empty());
        }
    }
}

#[test]
fn instant_detonation_or_seven_pulses_and_one_finisher() {
    for variant in 0..=2 {
        let mut s = quake(variant, 1, true);
        s.play_to(2500.);
        let r = s.report();
        let times = |key: &str| {
            r.hits
                .iter()
                .filter(|h| h.2 == key)
                .map(|h| h.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(times("attack1").len(), usize::from(variant != 2));
        let hits = times("attack2");
        assert_eq!(hits.len(), if variant == 1 { 0 } else { 7 });
        for (i, at) in hits.iter().enumerate() {
            assert!((at - 260. - 250. * i as f64).abs() < 19.5, "{hits:?}");
        }
        let finish = times("finish");
        assert_eq!(finish.len(), 1);
        assert!(
            (finish[0] - if variant == 1 { 255. } else { 2260. }).abs() < 19.5,
            "{finish:?}"
        );
    }
}
