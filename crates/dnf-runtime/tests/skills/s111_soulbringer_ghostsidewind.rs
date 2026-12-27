//! 7142, Ghost Whip Lv29. The bag stays at world x=713 on both facings.
//! Manual Kalla A/B timings are relative to the first queued 82. The initial
//! selection, movable target, resource checks and reset are practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::{EventKind, attack_bounds};
use serde_json::json;

const WHIP: SkillKey = SkillKey::new(0, 2, 111);
const KALLA: SkillKey = SkillKey::new(0, 2, 82);
const HP: i64 = 4_675_375_616;
const BODY: &str = "/newghostsidewindbody_body.ani";
const WIND: &str = "/newghostsidewind_00.ani";
const A: &str = "/kallanewbuffloopa_back_00.ani";
const B: &str = "/kallanewbuffloopb_back_00.ani";

fn scene(first: SkillKey, dir: i32, empty: bool) -> Scenario {
    let mut sc = Scenario::new(first, 0).unwrap();
    sc.options["dir"] = dir.into();
    sc.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":HP}])
    };
    sc
}

fn session(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn near(s: &Session, actual: f64, observed: f64) {
    assert!(
        (actual - observed).abs() <= s.world().base_step(),
        "{actual} vs {observed}"
    );
}

// All six frame_boxes traces agree. Local x/y/z and extents, rounded to
// hundredths from the submitted floats, before mirroring into world space.
const BOXES: [[[f64; 6]; 3]; 4] = [
    [
        [-17.04, -21.3, 21.3, 438.78, 42.6, 109.34],
        [210.16, -83.78, 69.58, 197.38, 56.8, 143.42],
        [211.58, 31.24, -29.82, 194.54, 48.28, 56.8],
    ],
    [
        [-21.3, -21.3, 21.3, 428.84, 42.6, 109.34],
        [210.16, -83.78, 69.58, 197.38, 56.8, 143.42],
        [211.58, 31.24, -29.82, 194.54, 48.28, 56.8],
    ],
    [
        [-21.3, -21.3, 21.3, 410.38, 42.6, 75.26],
        [159.04, -83.78, 17.04, 198.8, 56.8, 143.42],
        [166.14, 31.24, -35.5, 194.54, 48.28, 56.8],
    ],
    [
        [-21.3, -21.3, 21.3, 232.88, 42.6, 88.04],
        [32.66, -83.78, 19.88, 197.38, 56.8, 124.96],
        [52.54, 31.24, -22.72, 194.54, 48.28, 56.8],
    ],
];

#[test]
fn motion_126_keeps_the_actor_at_unit_scale_with_expanded_attack_boxes() {
    for dir in [1, -1] {
        let mut s = session(scene(WHIP, dir, false));
        let mut seen = [false; 16];
        for tick in 1..=28 {
            s.play_to(f64::from(tick) * s.world().base_step());
            let Some(t) = s.world().active() else { break };
            assert_eq!(
                (t.skill(), t.stage.motion.as_str(), t.rate),
                (111, "126", 1.485)
            );
            assert!(t.motion.clock.path.ends_with(BODY));
            assert_eq!(
                (t.pose.x, t.pose.y, t.pose.z, t.pose.dir),
                (613., 255., 0., dir)
            );
            assert_eq!((t.scale, t.draw_scale), (1., [1., 1.]));
            seen[t.frame as usize] = true;
            let strike = t.strike().unwrap();
            assert_eq!((strike.slot.as_str(), strike.scale), ("82", 1.42));
            let actual = attack_bounds(t);
            if !(8..=11).contains(&t.frame) {
                assert!(actual.is_empty());
                continue;
            }
            assert_eq!(strike.key, if t.frame < 10 { "attack1" } else { "attack2" });
            assert_eq!(actual.len(), 3);
            for (bounds, [x, y, z, w, d, h]) in actual.iter().zip(BOXES[t.frame as usize - 8]) {
                let left = if dir == 1 { 613. + x } else { 613. - x - w };
                let expected = [left, 255. + y, z, left + w, 255. + y + d, z + h];
                for (a, b) in bounds.iter().zip(expected) {
                    assert!(
                        (a - b).abs() < 0.0001,
                        "frame {} dir {dir}: {a} vs {b}",
                        t.frame
                    );
                }
            }
        }
        assert_eq!(seen, [true; 16]);
    }
}

fn primary(s: &Session, start: f64, observed: [f64; 2]) -> [f64; 2] {
    let mut contacts = vec![];
    let mut writes = vec![];
    let mut frames = vec![];
    for e in s.events().iter().filter(|e| e.skill == WHIP) {
        match &e.kind {
            EventKind::Frame { frame: 8 | 10 } if e.entity == 0 => frames.push(e.time),
            EventKind::Accept { target } => {
                assert_eq!((e.entity, target.as_str()), (0, "1"));
                contacts.push(e.time);
            }
            EventKind::Write {
                target,
                key,
                before,
                after,
                net,
                damage_input,
                ..
            } => {
                assert_eq!(
                    (e.entity, target.as_str(), *before, *after, *net),
                    (0, "1", HP, HP, 0)
                );
                writes.push((e.time, key.as_str(), damage_input.unwrap().attack));
            }
            _ => {}
        }
    }
    assert_eq!(writes.len(), 2);
    let times = [writes[0].0, writes[1].0];
    assert_eq!(contacts, times);
    assert_eq!(frames, times);
    assert_eq!((writes[0].1, writes[0].2), ("attack1", 68639));
    assert_eq!((writes[1].1, writes[1].2), ("attack2", 160445));
    for (time, reference) in times.into_iter().zip(observed) {
        near(s, time - start, reference);
    }
    times
}

fn no_flame(s: &Session) {
    let r = s.report();
    assert!(r.objects.is_empty() && r.removals.is_empty());
    assert!(!r.states.iter().any(|e| e.1 == "darkFlame"));
    assert!(
        !r.effects
            .iter()
            .any(|e| e.1.ends_with("/kallanewdebuffback_00.ani"))
    );
    assert!(!s.events().iter().any(|e| e.skill == KALLA
        && matches!(e.kind, EventKind::Write { .. } | EventKind::Accept { .. })));
}

#[test]
fn cast_zero_preset_cannot_add_kalla_to_either_whip_hit() {
    let mut s = session(scene(WHIP, 1, false));
    assert_eq!(s.world().buffs()["kalla"].origin.cast, 0);
    s.play_to(7000.);
    let times = primary(&s, 0., [230.473, 318.882]);
    // Both hit acknowledgements and the repeat's HP requests.
    for reference in [[229.112, 318.402], [224.678, 316.174], [225.184, 316.595]] {
        for (at, expected) in times.into_iter().zip(reference) {
            near(&s, at, expected);
        }
    }
    assert_eq!(s.report().hits.len(), 2);
    assert_eq!(s.report().contacts.len(), 2);
    no_flame(&s);
}

#[test]
fn each_contact_refreshes_bremen_without_a_separate_skill_41_write() {
    let mut s = session(scene(WHIP, 1, false));
    s.play_to(260.);
    let first = s.world().targets()[0].statuses["bremen"];
    s.play_to(360.);
    let second = s.world().targets()[0].statuses["bremen"];
    let r = s.report();
    assert_eq!(r.hits.len(), 2);
    assert_eq!(second - first, r.hits[1].0 - r.hits[0].0);
    assert!(r.states.contains(&(r.hits[0].0, "bremen".into())));
    assert!(
        !s.events()
            .iter()
            .any(|e| e.skill.id == 41 && matches!(e.kind, EventKind::Write { .. }))
    );
    let mut sc = scene(WHIP, 1, false);
    sc.options["passives"] = json!({"41":0});
    let mut off = session(sc);
    off.play_to(360.);
    assert_eq!(off.report().hits.len(), 2);
    assert!(!off.world().targets()[0].statuses.contains_key("bremen"));
}

#[test]
fn the_wind_starts_on_frame_eight_and_finishes_even_on_a_miss() {
    for (dir, empty, markers, idle) in [
        (1, false, [226.856, 223.872], [521.543, 520.859]),
        (-1, false, [223.765, 223.270], [499.470, 496.154]),
        (1, true, [225.532, 224.303], [496.265, 501.317]),
    ] {
        let mut s = session(scene(WHIP, dir, empty));
        let pose = s.world().actor().pose;
        for at in [200., 260., 360., 7000.] {
            s.play_to(at);
            assert_eq!(s.world().actor().pose, pose);
            if empty {
                assert!(s.world().targets().is_empty());
            } else {
                let target = &s.world().targets()[0];
                assert_eq!(
                    (target.pose.x, target.pose.y, target.pose.z, target.hp),
                    (713., 255., 0., HP)
                );
            }
        }
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.begin, [(0., 111)]);
        assert_eq!(r.end.len(), 1);
        assert_eq!((r.end[0].1, r.end[0].2.as_str()), (111, "complete"));
        let creates: Vec<_> = r.effects.iter().filter(|e| e.1.ends_with(WIND)).collect();
        let releases: Vec<_> = r.releases.iter().filter(|e| e.1.ends_with(WIND)).collect();
        assert_eq!((creates.len(), releases.len()), (1, 1));
        assert!(s.events().iter().any(|e| e.skill == WHIP
            && e.entity == 0
            && matches!(e.kind, EventKind::Frame { frame: 8 })
            && e.time == creates[0].0));
        assert!(s.events().iter().any(|e| e.skill == WHIP
            && matches!(e.kind, EventKind::Frame { frame: 4 })
            && r.voices.contains(&(e.time, "GHOSTSIDE_WIND".into()))));
        for i in 0..2 {
            near(&s, creates[0].0, markers[i]);
            near(&s, r.end[0].0, idle[i]);
        }
        assert!(creates[0].0 < r.end[0].0 && r.end[0].0 < releases[0].0);
        assert!(s.world().active().is_none() && s.world().objects().is_empty());
        assert!(s.world().effects().is_empty() && !s.world().held("A"));
        if empty || dir == -1 {
            assert!(r.contacts.is_empty() && r.hits.is_empty());
            assert!(!r.states.iter().any(|e| e.1 == "bremen"));
            no_flame(&s);
        }
    }
}

fn tap(s: &mut Session, skill: SkillKey) {
    assert!(s.press_skill(skill, 0), "{:?}", s.report().refused);
    assert!(s.input("A", false));
}

fn manual(first: SkillKey, swap: Option<f64>, whip: f64, writes: [f64; 2]) {
    let mut s = session(scene(first, 1, false));
    assert_eq!(
        s.world().buffs().get("kalla").map(|b| b.origin.cast),
        (first == WHIP).then_some(0)
    );
    // Use only the delivered inputs. Playing the catalog demo also sends X.
    tap(&mut s, KALLA);
    if let Some(at) = swap {
        s.advance(at);
        assert!(s.world().active().is_none());
        tap(&mut s, KALLA);
    }
    s.advance(whip - s.world().time());
    assert!(s.world().active().is_none());
    let source = s.world().buffs()["kalla"].origin;
    assert_ne!(source.cast, 0);
    assert_eq!(source.request.key, KALLA);
    tap(&mut s, WHIP);
    s.advance(7000.);
    let r = s.report();
    assert!(r.missing.is_empty() && r.refused.is_empty());
    assert_eq!(r.begin.len(), 2);
    let start = r.begin[1].0;
    assert_eq!(r.begin, [(0., 82), (start, 111)]);
    near(&s, start, whip);
    assert_eq!(r.costs.len(), 2);
    assert_eq!(r.end.len(), 2);
    assert!(r.end.iter().all(|e| e.2 == "complete"));
    let [one, two] = primary(&s, start, writes.map(|at| at - whip));
    assert!(s.world().active().is_none() && s.world().objects().is_empty());
    assert_eq!(r.hits.len(), if swap.is_some() { 2 } else { 17 }, "{first}");
    assert_eq!(r.contacts.len(), r.hits.len());
    let layers: Vec<_> = r
        .effects
        .iter()
        .filter(|e| e.1.contains("/kallanewbuffloop"))
        .collect();
    assert!(layers[0].1.ends_with(A));
    assert_eq!(s.world().effects().len(), 1);
    let remaining = &s.world().effects()[0].track;
    assert_eq!(remaining.request().key, KALLA);
    if let Some(at) = swap {
        assert_eq!(layers.len(), 2);
        assert!(layers[1].1.ends_with(B));
        near(&s, layers[1].0, at);
        assert!(remaining.motion.clock.path.ends_with(B));
        no_flame(&s);
    } else {
        assert_eq!(layers.len(), 1);
        assert!(remaining.motion.clock.path.ends_with(A));
        let mut stacks = vec![];
        let mut pulses = vec![];
        let mut flame_writes = vec![];
        for e in s.events().iter().filter(|e| e.skill == KALLA) {
            match &e.kind {
                EventKind::Register {
                    object: 109137648, ..
                } => stacks.push(e.time),
                EventKind::Register { object: 30582, .. } => pulses.push(e.entity),
                EventKind::Write {
                    key, target, net, ..
                } => {
                    assert_eq!((key.as_str(), target.as_str(), *net), ("flame", "1", 0));
                    assert!(pulses.contains(&e.entity));
                    flame_writes.push(e.time);
                }
                _ => {}
            }
        }
        assert_eq!(stacks, [one, one, two]);
        assert_eq!(
            (pulses.len(), flame_writes.len(), r.removals.len()),
            (15, 15, 18)
        );
        // Five one-second rounds. A child can settle after its parent's
        // update and registration. Do not prescribe the shared 82 lifetime.
        for (i, at) in flame_writes.into_iter().enumerate() {
            let due = stacks[i % 3] + (i / 3 + 1) as f64 * 1000.;
            assert!((at - due).abs() <= 3. * s.world().base_step());
        }
    }
    s.reset();
    assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
    assert!(!s.world().flag("flameDisabled"));
    assert_eq!(s.world().selection().key, first);
    assert!(s.world().ready_at(82).is_none() && s.world().ready_at(111).is_none());
}

#[test]
fn first_manual_kalla_draws_a_and_adds_three_independent_stacks() {
    for first in [KALLA, WHIP] {
        manual(first, None, 1565.794, [1790.269, 1883.008]);
        manual(first, None, 1579.091, [1805.158, 1902.471]);
    }
}

#[test]
fn second_manual_kalla_switches_to_b_and_keeps_only_the_two_actor_hits() {
    for first in [KALLA, WHIP] {
        manual(first, Some(1581.238), 3174.702, [3399.500, 3495.673]);
        manual(first, Some(1580.316), 3153.647, [3379.846, 3472.031]);
    }
}

#[test]
fn practice_pull_waits_for_contact_and_respects_control_immunity() {
    // Armor permits displacement without adding weapon knockback. No movable
    // target was present in the 7142 recordings.
    for immune in [false, true] {
        let mut sc = scene(WHIP, 1, false);
        sc.options["targets"][0]["mode"] = "armor".into();
        sc.options["targets"][0]["controlImmune"] = immune.into();
        let mut s = session(sc);
        s.play_to(210.);
        assert!(s.report().contacts.is_empty());
        assert_eq!(s.world().targets()[0].pose.x, 713.);
        for (at, hits) in [(260., 1), (360., 2)] {
            s.play_to(at);
            assert_eq!(s.report().contacts.len(), hits);
            let p = s.world().targets()[0].pose;
            assert_eq!(
                (p.x, p.y, p.z),
                (if immune { 713. } else { 693. }, 255., 0.)
            );
        }
    }
}

#[test]
fn practice_cost_rejection_cooldown_and_mid_cast_reset() {
    let mut sc = scene(WHIP, 1, false);
    sc.options["mp"] = 0.into();
    let mut denied = session(sc);
    denied.play_to(800.);
    let r = denied.report();
    assert_eq!(r.refused, [(0., "mp".into())]);
    assert!(r.begin.is_empty() && r.costs.is_empty() && r.hits.is_empty() && r.effects.is_empty());

    let mut s = session(scene(WHIP, 1, false));
    s.play_to(1100.);
    let first = s.report();
    assert_eq!(first.costs, [(0., 316, 0, Some(8000.))]);
    assert!(!s.press_skill(WHIP, 0));
    assert_eq!(s.report().refused[0].1, "cooldown");
    assert_eq!(s.report().costs, first.costs);
    s.reset();
    s.play_to(260.);
    assert!(s.world().active().is_some() && !s.world().effects().is_empty());
    assert_eq!(s.report().hits.len(), 1);
    s.reset();
    assert!(s.world().active().is_none() && !s.world().held("A"));
    assert!(s.world().ready_at(111).is_none() && s.world().targets()[0].statuses.is_empty());
    assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
    s.play_to(1100.);
    let replay = s.report();
    assert_eq!(replay.hits, first.hits);
    assert_eq!(replay.effects, first.effects);
    assert_eq!(replay.releases, first.releases);
}
