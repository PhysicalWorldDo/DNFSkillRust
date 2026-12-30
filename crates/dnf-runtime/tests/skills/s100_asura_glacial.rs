use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn start(v: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(0, 4, 100), v).unwrap();
    scene.inputs.clear();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"mode":"lock"}])
    } else {
        json!([])
    };
    let mut s = Session::new(crate::media(), scene).unwrap();
    assert!(s.input("A", true));
    s.input("A", false);
    s
}
fn near(at: f64, native: f64) {
    assert!((at - native).abs() < 19.5, "{at} vs {native}");
}

#[test]
fn three_lanes_detonate_in_rows_but_share_the_hit_list() {
    for (v, count, first, last) in [(0, 21, 3212., 3563.), (1, 30, 3350., 3850.)] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = start(v, dir, bag);
            s.advance(702.);
            let cells = s
                .world()
                .objects()
                .iter()
                .filter(|o| matches!(o.track.object, Some(26756..=26761)))
                .collect::<Vec<_>>();
            assert_eq!(cells.len(), count);
            let p = cells[0].track.pose;
            let front = if v == 0 {
                [(68., 0.), (48., -12.), (53., 15.)]
            } else {
                [(89., 0.), (62., -16.), (68., 19.)]
            };
            for (o, (x, y)) in cells[1..4].iter().zip(front) {
                assert_eq!(
                    (o.track.pose.x - p.x, o.track.pose.y - p.y),
                    (x * f64::from(dir), y)
                );
            }
            s.advance(5500.);
            let r = s.report();
            assert!(
                r.missing.is_empty() && r.refused.is_empty(),
                "{:?}",
                r.missing
            );
            let bursts = r
                .objects
                .iter()
                .filter(|o| o.1 == 20132)
                .collect::<Vec<_>>();
            assert_eq!(bursts.len(), count);
            near(bursts[0].0, first);
            near(bursts[count - 1].0, last);
            let hits = |key: &str| {
                r.hits
                    .iter()
                    .filter(|h| h.2 == key)
                    .map(|h| h.0)
                    .collect::<Vec<_>>()
            };
            let initial = hits("attack");
            let end = hits("finish");
            assert_eq!(initial.len(), if dir == 1 && bag { 3 } else { 0 });
            assert_eq!(
                end.len(),
                if (dir == 1 || v == 1) && bag { 5 } else { 0 },
                "{v}/{dir}: {end:?}"
            );
            for (i, at) in initial.iter().enumerate() {
                near(*at, 144. + i as f64 * 45.);
            }
            for (i, at) in end.iter().enumerate() {
                near(*at, first + 6. + i as f64 * 45.);
            }
            assert!(s.world().objects().is_empty());
        }
    }
}
#[test]
fn long_final_pose_does_not_delay_the_first_ice_pillar() {
    for v in 0..=2 {
        let mut s = start(v, 1, true);
        s.advance(507.);
        if v != 2 {
            assert_eq!(s.world().active().unwrap().frame, 8);
        }
        s.advance(230.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.objects[0].1, if v == 2 { 109126666 } else { 109047913 });
        near(r.objects[0].0, if v == 2 { 166. } else { 128. });
        near(r.end[0].0, if v == 2 { 533. } else { 656. });
        assert!(s.world().active().is_none());
    }
}
