//! The mechanical practice target has frame-specific hurt boxes.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn start(scene: Scenario) -> Session {
    Session::new(Arc::clone(&MEDIA), scene).unwrap()
}

fn goblin(id: u32, dx: f64, dir: i32) -> Scenario {
    let mut sc = Scenario::new(SkillKey::new(14, 5, id), 0).unwrap();
    sc.options["x"] = 600.into();
    sc.options["dir"] = dir.into();
    sc.options["targets"] = json!([{"id":"goblin","body":"mechanicalGoblin","dx":dx}]);
    sc
}

fn timeline(id: u32, dx: f64, dir: i32, expected: &[f64], idle: f64) {
    let mut s = start(goblin(id, dx, dir));
    s.play_to(2300.);
    let hits: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Write {
                amount,
                net,
                damage_input: Some(_),
                ..
            } => {
                assert_eq!((*amount, *net), (1, 0));
                Some(e.time)
            }
            _ => None,
        })
        .collect();
    let r = s.report();
    let end = r.end[0].0;
    assert_eq!(
        hits.len(),
        expected.len(),
        "{id} dx {dx} dir {dir}: {hits:?} end {end}"
    );
    for (observed, rendered) in expected.iter().zip(&hits) {
        assert!(
            (observed - rendered).abs() <= 10.,
            "{id} dx {dx} dir {dir}: {hits:?} end {end} vs {expected:?}"
        );
    }
    assert!(
        (idle - end).abs() <= 10.,
        "{id} dx {dx} dir {dir}: {hits:?} idle {end} vs {idle}"
    );
    let g = &s.world().targets()[0];
    assert_eq!(g.hp, g.start_hp);
    assert!(g.statuses.is_empty());
}

#[test]
fn heavenly_combination_drives_the_two_grounded_hits_in_opposite_directions() {
    // GOB121x00, GOB127x00. The second contact faces back toward the
    // same inner reference. The third is a launch with a real rebound.
    for (dir, hits, end) in [
        (1, [38.1246, 379.6996, 755.4163], 1128.9695),
        (-1, [42.032, 381.051, 766.785], 1130.837),
    ] {
        timeline(304, 100., dir, &hits, end);
        let mut s = start(goblin(304, 100., dir));
        for (ms, dx, facing) in [
            (112., 120., -dir),
            (300., 140., -dir),
            (450., 120., dir),
            (668., 100., dir),
        ] {
            s.play_to(ms);
            let t = &s.world().targets()[0];
            assert_eq!(t.pose.dir, facing);
            assert_eq!(t.pose.z, 0.);
            assert!(
                ((t.pose.x - 600.) * f64::from(dir) - dx).abs() <= 1.,
                "{ms} {t:?}"
            );
        }
        s.play_to(1216.);
        let t = &s.world().targets()[0];
        assert!((64.0..=72.).contains(&t.pose.z));
        s.play_to(1640.);
        let t = &s.world().targets()[0];
        assert!((9.0..=14.).contains(&t.pose.z));
        s.play_to(2016.);
        let t = &s.world().targets()[0];
        assert_eq!(t.pose.z, 0.);
        assert_eq!(t.state, "idle");
    }
}

#[test]
fn moving_closer_changes_the_initial_pull_but_not_the_ground_slide() {
    timeline(304, 100., 1, &[36.9498, 385.21, 764.1711], 1131.4241);
    timeline(304, 66., 1, &[43.4303, 384.3361, 763.2247], 1130.6792);
    for dx in [66., 100.] {
        let mut s = start(goblin(304, dx, 1));
        s.play_to(48.);
        let x = s.world().targets()[0].pose.x;
        assert!(x > 600. + dx && x < 720.);
        for (ms, expected) in [(112., 120.), (300., 140.), (450., 120.), (668., 100.)] {
            s.play_to(ms);
            let g = &s.world().targets()[0];
            assert!((g.pose.x - 600. - expected).abs() <= 1.);
            let expected_ani = if ms < 380. {
                "damage2.ani"
            } else {
                "damage1.ani"
            };
            assert!(g.goblin_motion().unwrap().0.ends_with(expected_ani));
        }
    }
}

#[test]
fn fatal_impact_rechecks_the_victims_current_ani_before_the_uppercut() {
    // GOB122, GOB127 (opposite facing), NEAR128, NEAR129.
    timeline(312, 100., 1, &[108.460], 472.986);
    timeline(312, 100., -1, &[114.749], 478.177);
    timeline(312, 62., 1, &[109.795, 261.781, 605.939], 1284.479);
    timeline(312, 80., 1, &[113.984, 321.759, 601.714], 1282.081);
}

#[test]
fn fatal_impact_down7_and_down8_are_not_interchangeable() {
    let mut s = start(goblin(312, 100., 1));
    s.play_to(280.);
    let t = &s.world().targets()[0];
    let (name, cell) = t.goblin_motion().unwrap();
    assert!(name.ends_with("/down.ani"));
    assert_eq!(cell, 1);
    assert_eq!(t.pose.dir, -1);
    assert!(t.grabbable() && !t.fixed);
    assert!((11.0..=17.).contains(&t.pose.z));
    s.play_to(340.);
    assert_eq!(s.world().targets()[0].goblin_motion().unwrap().1, 2);
    s.play_to(820.);
    let t = &s.world().targets()[0];
    assert_eq!(t.pose.z, 0.);
    assert!(t.goblin_motion().unwrap().0.ends_with("/stay.ani"));
    s.reset();
    let t = &s.world().targets()[0];
    assert_eq!(t.pose.x, 700.);
    assert!(t.goblin_motion().unwrap().0.ends_with("/stay.ani"));
}

#[test]
fn grab_uses_the_actual_victim_and_does_not_suppress_a_missed_bystander() {
    let mut sc = goblin(312, 62., 1);
    sc.options["targets"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"far","body":"mechanicalGoblin","dx":100}));
    let mut s = start(sc);
    s.play_to(420.);
    let targets = s.world().targets();
    assert_eq!(targets[0].state, "held");
    assert_eq!(targets[0].pose.x, 660.);
    assert_eq!(targets[0].pose.z, 40.);
    assert_ne!(targets[1].state, "held");
    s.play_to(965.);
    let targets = s.world().targets();
    assert!(targets[0].pose.z > 100.);
    assert_eq!(targets[0].state, "air");
    assert!(targets[0].statuses.is_empty());
}

#[test]
fn external_motion_only_drives_a_goblin_until_the_impact_takes_over() {
    // At the 108 ms down strike each pair has the same position. A
    // zero-speed input must not select different gravity or keep the
    // first hurt box for the entire flight.
    for (rest_x, dx, speed) in [
        (62., 62., 0.),
        (80., 80., 0.),
        (100., 100., 0.),
        (62., 70., -8_000. / 108.),
        (80., 72., 8_000. / 108.),
        (100., 92., 8_000. / 108.),
    ] {
        let mut sc = goblin(312, dx, 1);
        sc.options["targets"][0]["velocity"] = json!({"x":speed});
        let mut moving = start(sc);
        let mut stationary = start(goblin(312, rest_x, 1));
        moving.play_to(80.);
        let t = &moving.world().targets()[0];
        assert!((t.pose.x - (600. + dx + speed * 0.080)).abs() < 1e-6);
        for ms in [108., 208., 280., 340., 436., 604., 780., 1216., 2100.] {
            moving.play_to(ms);
            stationary.play_to(ms);
            let a = &moving.world().targets()[0];
            let b = &stationary.world().targets()[0];
            assert_eq!(a.goblin_motion(), b.goblin_motion(), "{dx} {speed} {ms}");
            assert_eq!(a.state, b.state);
            assert!((a.pose.x - b.pose.x).abs() < 0.4, "{dx} {speed} {ms}");
            assert!((a.pose.z - b.pose.z).abs() < 1e-6, "{dx} {speed} {ms}");
        }
        assert_eq!(moving.report().contacts, stationary.report().contacts);
        moving.reset();
        moving.play_to(80.);
        assert!((moving.world().targets()[0].pose.x - (600. + dx + speed * 0.080)).abs() < 1e-6);
    }
}

#[test]
fn rejected_training_profiles_do_not_change_other_character_bodies() {
    let mut sc = goblin(312, 62., 1);
    sc.options["targets"][0]["calibration"] = "cn7142".into();
    assert!(Session::new(MEDIA.clone(), sc).is_err());
    let mut sc = goblin(312, 62., 1);
    sc.options["targets"][0]["mode"] = "immune".into();
    let mut s = start(sc);
    s.play_to(1500.);
    assert!(s.report().contacts.is_empty());
    assert_eq!(s.world().targets()[0].pose.x, 662.);
}
