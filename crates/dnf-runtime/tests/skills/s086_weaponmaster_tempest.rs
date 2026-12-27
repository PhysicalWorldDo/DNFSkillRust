//! 7142, standalone level 14 Tempest, light sword. The bag stays at
//! world x=713 even when the actor faces left. No scripted hits.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const KEY: SkillKey = SkillKey::new(0, 1, 86);

fn scene(dir: i32, empty: bool) -> Scenario {
    let mut s = Scenario::new(KEY, 0).unwrap();
    s.options["dir"] = dir.into();
    s.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}])
    };
    s
}

#[test]
fn tempest_ring_reaches_behind_but_only_the_forward_finish_connects() {
    let media = crate::media();
    for (dir, empty, count) in [(1, false, 26), (-1, false, 25), (1, true, 0)] {
        let mut s = Session::new(media.clone(), scene(dir, empty)).unwrap();
        s.replay();
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.begin, [(0., 86)]);
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 20051);
        assert!((r.objects[0].0 - 1079.).abs() <= 19.5);
        assert_eq!(r.removals.len(), 1);
        assert!((r.removals[0].0 - 6075.).abs() <= 19.5);
        assert_eq!(r.motions.len(), 26);
        assert!(r.motions[0].1.ends_with("hundredswordready.ani"));
        assert!(r.motions[25].1.ends_with("hundredswordfinish.ani"));
        // Compare the entire series to the 250 ms controller interval.
        // Rounding up every station independently loses ~200 ms.
        let mut due = r.motions[1].0;
        for i in 1..=24 {
            let (_, path, rate) = &r.motions[i];
            assert!(path.contains("/hundredswordmoveready"));
            due += 250. / rate;
            assert!((r.motions[i + 1].0 - due).abs() < 5., "sweep {i}");
        }
        assert!((r.motions[25].0 - 5307.).abs() <= 19.5);
        assert_eq!(r.contacts.len(), count);
        assert_eq!(r.hits.len(), count);
        let writes = s
            .events()
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Write { .. }));
        for (i, e) in writes.enumerate() {
            assert_eq!(e.skill, KEY);
            assert_eq!(e.entity == 0, i == 25);
            let (ms, target, key, net) = &r.hits[i];
            assert_eq!(target, "1");
            assert_eq!(*net, 0);
            match i {
                0 => {
                    assert_eq!(key, "attack1");
                    assert!((ms - 1184.).abs() <= 19.5);
                }
                1..=24 => {
                    assert_eq!(key, "attack2");
                    assert!((ms - r.motions[i + 1].0).abs() <= 5.);
                }
                _ => {
                    assert_eq!(key, "attack3");
                    assert!((ms - 5771.).abs() <= 19.5);
                }
            }
        }
        assert_eq!(r.end.len(), 1);
        assert!((r.end[0].0 - 6280.).abs() <= 19.5);
        assert_eq!(r.end[0].2, "complete");
        assert_eq!(r.effects.len(), r.releases.len());
        assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
        let p = s.world().actor().pose;
        assert_eq!((p.x, p.y, p.z, p.dir), (613., 255., 0., dir));
    }
}

#[test]
fn tempest_spreads_before_contact_and_projects_each_sweep_between_stations() {
    let media = crate::media();
    for dir in [1, -1] {
        let mut s = Session::new(media.clone(), scene(dir, true)).unwrap();
        s.play_to(750.);
        assert!(s.world().objects().is_empty());
        let spread = |s: &Session| {
            s.world()
                .effects()
                .iter()
                .filter(|d| d.track.motion.clock.path.ends_with("/swordspread1.ani"))
                .map(|d| (d.track.pose.x - (613. + f64::from(dir) * 150.)).abs())
                .collect::<Vec<_>>()
        };
        let compact = spread(&s);
        assert_eq!(compact.len(), 24);
        assert!(compact.iter().all(|&d| d < 50.));
        s.play_to(1040.);
        assert!(spread(&s).iter().any(|&d| d > 240.));
        s.play_to(1200.);
        assert!(spread(&s).is_empty());
        assert_eq!(s.world().objects().len(), 1);
        let center = 613. + f64::from(dir) * 150.;
        assert_eq!(s.world().objects()[0].track.pose.x, center);
        for (ms, ordinal, side) in [(1650., 1, -81.), (2360., 2, 120.), (2710., 3, 397.)] {
            s.play_to(ms);
            let t = s.world().active().unwrap();
            assert_eq!(t.index, ordinal);
            assert_eq!(t.pose.x, 613. + side * f64::from(dir));
            let draws = s.world().effects();
            assert!(
                !draws
                    .iter()
                    .any(|d| d.track.value("group") == ordinal as f64)
            );
            if ordinal == 1 {
                continue;
            }
            let slash = &draws
                .iter()
                .find(|d| d.track.motion.clock.path.ends_with("/slash.ani"))
                .unwrap()
                .track;
            assert_eq!(slash.pose.x, center);
            assert_eq!(slash.pose.dir, dir);
            assert_eq!(slash.angle_rad < 0., ordinal == 2);
            assert!(slash.angle_rad.abs() > 0.5);
            let dash = &draws
                .iter()
                .find(|d| d.track.motion.clock.path.ends_with("/dash.ani"))
                .unwrap()
                .track;
            assert_eq!(dash.pose.x, t.pose.x);
            assert_eq!(dash.angle_rad, slash.angle_rad);
        }
        assert!(s.input("interrupt", true));
        assert!(s.world().objects().is_empty());
        s.advance(500.);
        assert!(s.world().effects().is_empty());
        assert_eq!(s.world().actor().pose.x, 613.);
    }
}

#[test]
fn tempest_passives_apply_once_to_all_three_attack_keys() {
    let media = crate::media();
    // These toggles are simulator controls. The native receipts report
    // 112 (+320) and 239 (+500) as separate modifiers targeting skill 86.
    let coefficients = |disabled: Option<u32>| {
        let mut sc = scene(1, false);
        if let Some(id) = disabled {
            sc.options["passives"] = json!({(id.to_string()):0});
        }
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.replay();
        s.events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    damage_input: Some(input),
                    ..
                } => Some((input.attack + 100) as f64),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let full = coefficients(None);
    assert_eq!(full.len(), 26);
    // All six standalone casts read column 6 = 10 before applying
    // attack1/2/3. These are damage_compute coefficients, not HP losses.
    let attacks: Vec<_> = full.iter().map(|c| *c as i64 - 100).collect();
    assert_eq!(
        [attacks[0], attacks[1], attacks[25]],
        [128479, 61120, 238689]
    );
    assert!(attacks[1..25].iter().all(|&a| a == 61120));
    for (id, multiplier) in [(112, 1.32), (239, 1.50)] {
        let without = coefficients(Some(id));
        assert_eq!(without.len(), full.len());
        for (on, off) in full.iter().zip(without) {
            assert!((on - off * multiplier).abs() < 2., "{id} {on} {off}");
        }
    }
}

#[test]
fn tempest_demo_keeps_the_skill_scale_separate_from_awakening_choice() {
    let media = crate::media();
    // Rust-only passive demonstration. Only these three selections route
    // to 86. Choosing the second awakening instead has a different owner.
    let demo = |variant| {
        let sc = Scenario::new(SkillKey::new(0, 1, 324), variant).unwrap();
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.replay();
        assert_eq!(s.report().begin, [(0., 86)]);
        let attacks: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    damage_input: Some(input),
                    ..
                } => {
                    assert_eq!(e.skill, KEY);
                    Some((input.attack + 100) as f64)
                }
                _ => None,
            })
            .collect();
        assert_eq!(attacks.len(), 26);
        attacks
    };
    let current = demo(0);
    assert_eq!(
        [current[0], current[1], current[25]],
        [128579., 61220., 238789.]
    );
    let before = demo(1);
    let chosen = demo(2);
    for ((with_112, base), with_choice) in current.iter().zip(before).zip(chosen) {
        assert!((with_112 - base * 1.32).abs() < 2.);
        assert!((with_choice - base * 1.05).abs() < 2.);
    }
}

#[test]
fn tempest_manual_cost_rejection_cooldown_and_restart() {
    let media = crate::media();
    for (mp, cubes, reason) in [(2757, 5, "mp"), (2758, 4, "cubes")] {
        let mut sc = scene(1, false);
        sc.options["mp"] = mp.into();
        sc.options["cubes"] = cubes.into();
        let mut s = Session::new(media.clone(), sc).unwrap();
        assert!(!s.press_skill(KEY, 0));
        let r = s.report();
        assert_eq!(r.refused, [(0., reason.into())]);
        assert!(r.costs.is_empty() && r.objects.is_empty() && r.effects.is_empty());
        assert_eq!(s.world().cooldown(86), 0.);
    }
    let mut s = Session::new(media, scene(1, false)).unwrap();
    assert!(s.press_skill(KEY, 0));
    s.advance(39.);
    s.input("A", false);
    s.advance(6600.);
    assert_eq!(s.report().costs, [(0., 2758, 5, Some(135000.))]);
    assert!(!s.press_skill(KEY, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
    assert!(s.input("right", true));
    s.advance(195.);
    assert!(s.world().actor().pose.x > 613.);
    s.input("right", false);
    s.refresh_cooldowns();
    assert!(s.press_skill(KEY, 0));
    s.advance(1800.);
    assert_eq!(s.world().objects().len(), 1);
    s.reset();
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(s.world().active().is_none() && s.events().is_empty());
    assert_eq!(s.world().var("tempestReturnAt"), 0.);
}
