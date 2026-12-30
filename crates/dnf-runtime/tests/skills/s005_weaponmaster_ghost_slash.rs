use dnf_runtime::{Scenario, Session};
use serde_json::json;

const ARC: &str = "hardattacksoulbringer_00.ani";

#[test]
fn weaponmaster_draws_the_rear_arc_once_on_the_body_clock() {
    let media = crate::media();
    for (dir, empty, hit) in [(1, false, true), (1, true, false), (-1, false, false)] {
        let mut scene = Scenario::new("0:1:5".parse().unwrap(), 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if empty {
            json!([])
        } else {
            json!([{"x":713, "y":255, "dir":1, "mode":"lock"}])
        };
        let mut session = Session::new(media.clone(), scene).unwrap();
        session.play_to(1000.);
        let r = session.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.begin, [(0., 5)]);
        assert_eq!(r.motions.len(), 1);
        let body = media.scripts.motion(&r.motions[0].1).unwrap();
        assert!(body.id.ends_with("hardattacksoulbringer_body.ani"));
        // In 7142 the rear arc is a single child. It follows the hit stop
        // with the parent, then becomes transparent at child frame 8.
        let mut layers = body.layers.iter().filter(|l| l.clip.ends_with(ARC));
        let arc = layers.next().unwrap();
        assert!(layers.next().is_none());
        assert_eq!((arc.start_frame, arc.layer_id), (0, Some(-10003)));
        assert!(!arc.kind.contains("create-draw-only"));
        let frames = &media.scripts.motion(&arc.clip).unwrap().frames;
        assert!(frames[..3].iter().all(|f| f.images.is_empty()));
        assert!(frames[3..8].iter().all(|f| !f.images.is_empty()));
        assert!(frames[8].images.is_empty());
        assert!(!r.effects.iter().any(|(_, path)| path.ends_with(ARC)));
        assert!(r.objects.is_empty());
        assert_eq!(session.world().actor().pose.dir, dir);
        assert_eq!(r.contacts.len(), usize::from(hit));
        assert_eq!(r.hits.len(), usize::from(hit));
        if hit {
            assert_eq!(r.hits[0], (160.875, "1".into(), "attack".into(), 0));
        }
        let end = if hit { 638.625 } else { 575.25 };
        assert_eq!(r.end, [(end, 5, "complete".into())]);
    }
}

#[test]
fn holding_ghost_slash_does_not_charge_or_bypass_cost_and_recovery() {
    let media = crate::media();
    let mut scene = Scenario::new("0:1:5".parse().unwrap(), 0).unwrap();
    scene.inputs.clear();
    scene.options["mp"] = 328.into();
    let mut session = Session::new(media.clone(), scene.clone()).unwrap();
    assert!(session.press_skill(scene.key, 0));
    session.advance(900.);
    session.input("A", false);
    assert!(session.world().active().is_none());
    assert!(!session.press_skill(scene.key, 0));
    let r = session.report();
    assert_eq!(r.refused[0].1, "cooldown");
    assert_eq!(r.costs, [(0., 164, 0, Some(5400.))]);
    assert_eq!(r.motions.len(), 1);
    assert!(r.objects.is_empty());
    session.reset();
    assert!(session.world().active().is_none());
    assert_eq!(session.world().cooldown(5), 0.);
    assert!(session.press_skill(scene.key, 0));
    session.input("A", false);
    session.advance(5500.);
    assert!(session.press_skill(scene.key, 0));
    assert_eq!(session.world().actor().mp, 0);

    scene.options["mp"] = 163.into();
    let mut low_mp = Session::new(media, scene.clone()).unwrap();
    assert!(!low_mp.press_skill(scene.key, 0));
    let r = low_mp.report();
    assert_eq!(r.refused, [(0., "mp".into())]);
    assert!(r.begin.is_empty() && r.costs.is_empty() && r.effects.is_empty());
    assert_eq!(low_mp.world().cooldown(5), 0.);
}

#[test]
fn upper_slash_after_ghost_slash_recovers_and_hits_the_same_bag() {
    let media = crate::media();
    // Actual input_queued times of skill 46 in two 7142 recordings.
    for at in [1285.159, 1294.827] {
        let mut scene = Scenario::new("0:1:5".parse().unwrap(), 0).unwrap();
        scene.options["targets"] = json!([{"x":713, "y":255, "dir":1, "mode":"lock"}]);
        let mut session = Session::new(media.clone(), scene).unwrap();
        session.play_to(at);
        assert!(session.world().active().is_none());
        assert!(session.press_skill("0:1:46".parse().unwrap(), 0));
        session.input("A", false);
        session.advance(1000.);
        let r = session.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.begin.iter().map(|b| b.1).collect::<Vec<_>>(), [5, 46]);
        assert_eq!(r.end.len(), 2);
        assert!(r.end.iter().all(|e| e.2 == "complete"));
        assert_eq!(r.hits.len(), 2);
        assert!(r.hits.iter().all(|h| h.1 == "1" && h.3 == 0));
        assert!(session.world().active().is_none());
    }
}

#[test]
fn shared_slash_keeps_other_professions_on_their_own_motions() {
    let media = crate::media();
    for (key, motion) in [
        ("0:2:5", "hardattackmain_body.ani"),
        ("0:3:5", "hardattacksoulbringer_body.ani"),
        ("0:4:5", "hardattacksoulbringer_body.ani"),
        ("0:5:5", "ghostslashbs_body.ani"),
    ] {
        let scene = Scenario::new(key.parse().unwrap(), 0).unwrap();
        let mut session = Session::new(media.clone(), scene).unwrap();
        session.play_to(1500.);
        let r = session.report();
        assert!(r.refused.is_empty(), "{key}");
        // The baseline Sword Ghost preset already lacks this voice alias.
        for (_, kind, name) in &r.missing {
            assert_eq!(
                (key, kind.as_str(), name.as_str()),
                ("0:5:5", "voice", "R_SM_GHOSTSLASH_BS_02")
            );
        }
        assert!(r.motions[0].1.ends_with(motion), "{key}");
        if key == "0:4:5" {
            let body = media.scripts.motion(&r.motions[0].1).unwrap();
            assert_eq!(body.layers.iter().filter(|l| l.clip.ends_with(ARC)).count(), 1);
            assert!(!r.effects.iter().any(|(_, path)| path.ends_with(ARC)));
            assert!((r.end[0].0 - 758.).abs() < 19.5);
        }
        if key == "0:5:5" {
            assert!((r.hits[0].0 - 190.).abs() < 19.5);
            assert!((r.end[0].0 - 659.).abs() < 19.5);
            assert!(r.effects.is_empty());
        }
        assert_eq!(
            r.objects.iter().any(|&(_, id)| id == 109054641),
            key == "0:2:5",
            "{key}"
        );
    }
}
