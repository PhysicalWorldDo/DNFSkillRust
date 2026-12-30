//! BAG191/AIR192/ICE201 and the two GOB201/202 Grab Blow captures.
//! The client reports the initial contact; the three separate damage
//! popups are later than the damage writes, never three grab summaries.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn scene(targets: Value, dir: i32) -> Session {
    let mut sc = Scenario::new(SkillKey::new(14, 5, 291), 0).unwrap();
    sc.options["x"] = 600.into();
    sc.options["dir"] = dir.into();
    sc.options["targets"] = targets;
    Session::new(Arc::clone(&MEDIA), sc).unwrap()
}

fn grab(dir: i32) -> Session {
    scene(
        json!([{"id":"goblin","body":"mechanicalGoblin","dx":100}]),
        dir,
    )
}

#[test]
fn gob201_and_gob202_move_the_grabbed_body_with_the_ani_until_the_throw() {
    for dir in [1, -1] {
        let mut s = grab(dir);
        s.play_to(20.);
        assert!(!s.world().active().unwrap().stage.invincible);
        for (ms, dx, z) in [
            (76., 60., 0.),
            (136., 45., 6.),
            (228., 47., 6.),
            (340., 53., 36.),
            (376., 53., 56.),
            (412., 53., 76.),
            (448., 53., 81.),
            (484., 53., 71.),
            (516., 53., 36.),
        ] {
            s.play_to(ms);
            let w = s.world();
            let t = &w.targets()[0];
            assert!(w.active().unwrap().stage.invincible, "{ms}");
            assert_eq!(w.actor().pose.x, 600.);
            assert_eq!(t.state, "held", "{ms} {t:?}");
            assert!(t.statuses.contains_key("grab"), "{ms}");
            assert_eq!(t.pose.x, 600. + f64::from(dir) * dx, "{ms}");
            assert_eq!(t.pose.z, z, "{ms}");
            assert!(t.goblin_motion().unwrap().0.ends_with("damage1.ani"));
        }
        s.play_to(552.);
        let w = s.world();
        let t = &w.targets()[0];
        assert_eq!(t.state, "air");
        assert!(!t.statuses.contains_key("grab"));
        assert_eq!(t.velocity[0], f64::from(dir) * 520.);
        assert!((35.0..=36.).contains(&t.pose.z), "{t:?}");
        assert_eq!(w.actor().pose.x, 600. + f64::from(dir) * 43.);
        assert_eq!(t.goblin_motion().unwrap().1, 0);
        s.play_to(820.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().actor().pose.x, 600. + f64::from(dir) * 43.);
        let hits: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    key,
                    damage_input: Some(_),
                    ..
                } => Some((e.time, key.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(
            hits.iter().map(|h| h.1).collect::<Vec<_>>(),
            ["attack1", "attack2", "attack3"]
        );
        let report = s.report();
        for (contact, end) in [(34.65, 784.17), (43.32, 787.06)] {
            assert!((hits[0].0 - contact).abs() <= 10., "{hits:?}");
            assert!((report.end[0].0 - end).abs() <= 10., "{:?}", report.end);
        }
        s.play_to(1200.);
        let t = &s.world().targets()[0];
        assert!(t.statuses.is_empty());
        assert_eq!(t.state, "idle");
    }
}

#[test]
fn a_failed_grab_never_becomes_a_throw_or_protects_the_actor() {
    for (targets, contacts, end) in [
        (json!([]), 0, 188.09),
        (json!([{"id":"bag","dx":100}]), 1, 189.99),
        (
            json!([{"id":"ice","body":"skasaTraining","calibration":"cn7142","dx":100,"dir":1,"hp":11000}]),
            1,
            195.13,
        ),
        (
            json!([{"id":"fixed","dx":100,"mode":"ungrabbable"}]),
            0,
            188.09,
        ),
        (
            json!([{"id":"moving","body":"mechanicalGoblin","dx":600}]),
            0,
            188.09,
        ),
    ] {
        let mut s = scene(targets, 1);
        for i in 1..65 {
            s.play_to(f64::from(i) * 4.);
            assert!(!s.world().active().is_some_and(|t| t.stage.invincible));
            assert!(
                s.world()
                    .targets()
                    .iter()
                    .all(|t| !t.statuses.contains_key("grab"))
            );
        }
        let report = s.report();
        assert!((report.end[0].0 - end).abs() <= 10., "{:?}", report.end);
        assert_eq!(report.contacts.len(), contacts, "{:?}", report.contacts);
        assert!(
            !s.events()
                .iter()
                .any(|e| matches!(e.kind, EventKind::Write { .. }))
        );
        assert_eq!(s.world().actor().pose.x, 600.);
    }
}

#[test]
fn cancel_only_after_release_cannot_reclaim_the_thrown_target() {
    let mut s = grab(1);
    let next = SkillKey::new(14, 5, 287);
    s.play_to(512.);
    assert!(!s.press_skill(next, 0));
    assert_eq!(s.world().targets()[0].state, "held");
    s.play_to(560.);
    assert!(s.press_skill(next, 0));
    assert_eq!(s.world().targets()[0].state, "air");
    assert!(!s.world().targets()[0].statuses.contains_key("grab"));
    assert_eq!(s.world().actor().pose.x, 643.);
}
