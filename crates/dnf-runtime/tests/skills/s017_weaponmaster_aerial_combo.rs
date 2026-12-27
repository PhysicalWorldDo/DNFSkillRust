//! Replay actual 7142 key edges. The first jump hit on the fixed target submits a cosmetic
//! 20059 from 49. Subsequent action 171 has its own layer and settlement.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const AIR: SkillKey = SkillKey::new(0, 1, 17);
const CUTTER: SkillKey = SkillKey::new(0, 1, 49);
const RING: u32 = 20059;

fn jump(key: SkillKey, release: f64, presses: &[(f64, f64)]) -> Scenario {
    let mut scene = Scenario::new(key, 0).unwrap();
    scene.options["targets"] = json!([{"id":"bag","x":713,"y":255,"dir":1,"mode":"lock"}]);
    scene.inputs = vec![
        Input::new(0., "jump", true),
        Input::new(release, "jump", false),
    ];
    for &(down, up) in presses {
        scene
            .inputs
            .extend([Input::new(down, "X", true), Input::new(up, "X", false)]);
    }
    scene.inputs.sort_by(|a, b| a.time.total_cmp(&b.time));
    scene
}

#[test]
fn first_hit_draws_at_the_target_with_cutter_ownership_but_no_extra_strike() {
    let media = crate::media();
    let scene = jump(AIR, 51.716, &[(158.967, 202.280)]);
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(330.);
    assert_eq!(s.world().objects().len(), 1);
    let ring = &s.world().objects()[0].track;
    assert_eq!(ring.object, Some(RING));
    assert_eq!(ring.request().key, CUTTER);
    assert!(ring.request().linked && ring.strike().is_none() && ring.table.is_none());
    assert_eq!((ring.pose.x, ring.pose.y, ring.pose.z), (713., 255., 0.));
    assert_eq!(ring.rate, 1.);
    assert!(ring.motion.clock.path.ends_with("/bluntmasterysub/hit.ani"));
    let entity = ring.origin.entity;
    let cast = ring.origin.cast;
    s.play_to(1600.);
    let r = s.report();
    assert_eq!(r.objects, [(r.contacts[0].0, RING)]);
    assert!((r.objects[0].0 - 262.374).abs() <= 19.5);
    assert_eq!(r.removals.len(), 1);
    assert!((r.removals[0].0 - 669.549).abs() <= 19.5);
    assert_eq!(r.contacts.len(), 1);
    assert_eq!(
        r.hits,
        [(r.contacts[0].0, "bag".into(), "jump_attack".into(), 0)]
    );
    assert!(r.effects.is_empty() && r.costs.is_empty());
    assert!(r.missing.is_empty() && r.refused.is_empty());
    assert_eq!(s.world().cooldown(49), 0.);
    assert!(s.world().objects().is_empty() && s.world().active().is_none());
    assert!(s.events().iter().any(|e| e.entity == 0
        && e.cast == cast
        && e.skill == AIR
        && matches!(e.kind, EventKind::Accept { .. })));
    assert!(
        s.events()
            .iter()
            .filter(|e| e.entity == entity)
            .all(|e| e.skill == CUTTER
                && e.cast == cast
                && !matches!(
                    e.kind,
                    EventKind::Install { .. } | EventKind::Accept { .. } | EventKind::Write { .. }
                ))
    );
}

#[test]
fn the_same_taps_reenter_twice_on_a_miss_but_hit_stop_consumes_the_middle_tap() {
    let media = crate::media();
    let base = jump(
        AIR,
        52.751,
        &[(157.036, 200.197), (381.197, 427.622), (608.516, 654.690)],
    );
    for (empty, dir, hits) in [(false, 1, true), (true, 1, false), (false, -1, false)] {
        let mut scene = base.clone();
        scene.options["dir"] = dir.into();
        if empty {
            scene.options["targets"] = json!([]);
        }
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(390.);
        let a = s.world().active().unwrap();
        assert_eq!(
            a.strike().unwrap().key,
            if hits { "jump_attack" } else { "attack1" }
        );
        s.play_to(1600.);
        let r = s.report();
        let attacks: Vec<_> = r
            .motions
            .iter()
            .filter(|m| m.1.ends_with("/jumpattack.ani"))
            .collect();
        assert_eq!(attacks.len(), if hits { 2 } else { 3 });
        assert!((attacks[0].2 - 1.521).abs() < 0.001);
        assert!(attacks[1..].iter().all(|m| (m.2 - 1.629).abs() < 0.001));
        assert_eq!(r.effects.len(), attacks.len() - 1);
        assert!(
            r.effects
                .iter()
                .all(|(_, p)| p.ends_with("/jumpchainattacknormal_upper_effect.ani"))
        );
        assert_eq!(r.effects.len(), r.releases.len());
        assert_eq!(r.objects.len(), usize::from(hits));
        assert_eq!(r.removals.len(), r.objects.len());
        assert_eq!(r.costs, [(attacks[1].0, 5, 0, Some(0.))]);
        assert_eq!(r.hits.len(), if hits { 2 } else { 0 });
        if hits {
            for (a, observed) in r
                .motions
                .iter()
                .zip([1.113, 158.101, 413.192, 610.087, 853.205])
            {
                assert!((a.0 - observed).abs() <= 19.5);
            }
            assert!((r.end.last().unwrap().0 - 1188.319).abs() <= 19.5);
        }
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
        assert_eq!(s.world().actor().pose.z, 0.);
    }
}

#[test]
fn late_taps_pay_once_and_neither_followup_repeats_the_ring() {
    let media = crate::media();
    let mut scene = jump(
        AIR,
        52.114,
        &[(157.837, 202.292), (483.565, 526.992), (807.303, 851.846)],
    );
    for mp in [4, 5] {
        scene.options["mp"] = mp.into();
        let mut s = Session::new(media.clone(), scene.clone()).unwrap();
        s.play_to(1600.);
        let r = s.report();
        assert_eq!(r.objects, [(r.hits[0].0, RING)]);
        assert_eq!(r.removals.len(), 1);
        assert_eq!(r.contacts.len(), r.hits.len());
        let keys: Vec<_> = r.hits.iter().map(|h| h.2.as_str()).collect();
        if mp == 5 {
            assert_eq!(keys, ["jump_attack", "attack1", "attack1"]);
            assert_eq!(r.costs.len(), 1);
            assert_eq!(r.actor[4], 0.);
            assert_eq!(r.effects.len(), 2);
            assert_eq!(r.releases.len(), 2);
            assert!(r.refused.is_empty());
            for (hit, at) in r.hits.iter().zip([259.685, 573.530, 900.247]) {
                assert!((hit.0 - at).abs() <= 19.5);
            }
        } else {
            assert_eq!(keys, ["jump_attack"]);
            assert!(r.costs.is_empty() && r.effects.is_empty());
            assert_eq!(r.actor[4], 4.);
            assert_eq!(r.refused.len(), 2);
            assert!(r.refused.iter().all(|(_, why)| why == "mp"));
        }
        assert!(r.missing.is_empty() && s.world().active().is_none());
    }
}

#[test]
fn basic_training_changes_both_actor_coefficients_without_creating_a_ring_hit() {
    let media = crate::media();
    let run = |level| {
        let mut scene = jump(AIR, 52.114, &[(157.837, 202.292), (483.565, 526.992)]);
        scene.options["passives"] = json!({"174":level});
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(1500.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.hits.len(), 2);
        s.events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    damage_input: Some(input),
                    ..
                } => {
                    assert_eq!(e.entity, 0);
                    Some(input.attack)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let off = run(0);
    let on = run(1);
    assert_eq!((off.len(), on.len()), (2, 2));
    assert!(on[0] > off[0] && on[1] > off[1]);
}

#[test]
fn each_distinct_contact_has_a_visual_that_never_attacks_other_targets() {
    let media = crate::media();
    let mut scene = jump(AIR, 50., &[(158., 203.)]);
    scene.options["targets"] = json!([
        {"id":"near","x":695,"y":252,"mode":"lock"},
        {"id":"bag","x":713,"y":255,"mode":"lock"},
        {"id":"outside","x":845,"y":255,"mode":"lock"}
    ]);
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(330.);
    let objects = s.world().objects();
    assert_eq!(objects.len(), 2);
    for (o, (x, y)) in objects.iter().zip([(695., 252.), (713., 255.)]) {
        assert_eq!(o.track.request().key, CUTTER);
        assert_eq!((o.track.pose.x, o.track.pose.y), (x, y));
        assert!(o.track.strike().is_none());
    }
    s.play_to(1600.);
    let r = s.report();
    assert_eq!(r.objects.len(), 2);
    assert_eq!(r.removals.len(), 2);
    assert_eq!(r.contacts.len(), 2);
    assert_eq!(
        r.hits.iter().map(|h| h.1.as_str()).collect::<Vec<_>>(),
        ["near", "bag"]
    );
    assert!(s.world().objects().is_empty());
}

#[test]
fn switching_targets_can_show_a_new_ring_but_repeating_the_last_target_cannot() {
    let media = crate::media();
    // Synthetic two-target boundary. Only the fixed single bag has live captures.
    let mut scene = jump(AIR, 50., &[(158., 203.)]);
    scene.options["targets"] = json!([
        {"id":"right","x":713,"y":255,"mode":"lock"},
        {"id":"left","x":513,"y":255,"mode":"lock"}
    ]);
    scene.inputs.extend([
        Input::new(1400., "left", true),
        Input::new(1440., "left", false),
    ]);
    for at in [1700., 3400.] {
        scene.inputs.extend([
            Input::new(at, "jump", true),
            Input::new(at + 50., "jump", false),
            Input::new(at + 158., "X", true),
            Input::new(at + 203., "X", false),
        ]);
    }
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(4800.);
    let r = s.report();
    assert_eq!(
        r.hits.iter().map(|hit| hit.1.as_str()).collect::<Vec<_>>(),
        ["right", "left", "left"]
    );
    assert_eq!(r.objects, [(r.hits[0].0, RING), (r.hits[1].0, RING)]);
    assert_eq!(r.removals.len(), 2);
}

#[test]
fn no_cutter_ring_on_a_ground_attack_unlearned_cutter_other_weapon_or_other_branch() {
    let media = crate::media();
    for (key, weapon, learned) in [
        (AIR, "light", 0),
        (AIR, "blunt", 1),
        (SkillKey::new(0, 3, 17), "light", 1),
    ] {
        let mut scene = jump(key, 50., &[(158., 203.)]);
        scene.options["weapon"] = weapon.into();
        scene.options["passives"] = json!({"49":learned});
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(1600.);
        let r = s.report();
        assert_eq!(r.hits[0].2, "jump_attack");
        assert!(r.objects.is_empty() && r.refused.is_empty());
    }
    let mut s = Session::new(media, jump(AIR, 50., &[])).unwrap();
    assert!(!s.press_skill(AIR, 0));
    assert_eq!(s.report().refused[0].1, "midairOnly");
    assert!(s.report().costs.is_empty());
    s.reset();
    assert!(s.input("X", true));
    s.input("X", false);
    s.advance(1200.);
    assert!(!s.report().hits.is_empty());
    assert!(s.report().objects.iter().all(|o| o.1 != RING));
}

#[test]
fn early_press_is_not_buffered_and_holding_does_not_chain_or_leak_through_reset() {
    let media = crate::media();
    let mut early = jump(AIR, 52.287, &[(37.352, 81.586)]);
    early.options["targets"] = json!([]);
    let mut s = Session::new(media.clone(), early).unwrap();
    s.play_to(1400.);
    let r = s.report();
    assert_eq!(r.motions.len(), 1);
    assert!(r.costs.is_empty() && r.objects.is_empty() && r.effects.is_empty());
    let mut s = Session::new(media, jump(AIR, 50.646, &[(157.805, 805.861)])).unwrap();
    s.play_to(400.);
    assert!(s.world().held("X") && s.world().objects().len() == 1);
    s.reset();
    assert!(s.events().is_empty() && s.world().objects().is_empty());
    assert!(!s.world().held("X"));
    s.play_to(1400.);
    assert_eq!(s.report().hits.len(), 1);
    assert_eq!(s.report().objects.len(), 1);
    assert!(s.report().costs.is_empty());
    assert!(s.world().active().is_none() && s.world().objects().is_empty());
    assert!(s.input("jump", true));
    s.input("jump", false);
    s.advance(195.);
    assert!(s.press_skill(AIR, 0));
    s.input("A", false);
    s.advance(1250.);
    let r = s.report();
    assert_eq!(r.objects, [(r.hits[0].0, RING)]);
    assert_eq!(r.removals.len(), 1);
    assert_eq!(r.hits.len(), 2);
    assert!(r.hits.iter().all(|h| h.2 == "jump_attack"));
    assert!(r.costs.is_empty() && r.refused.is_empty());
    assert!(s.input("right", true));
    s.advance(78.);
    assert!(s.world().actor().pose.x > 613.);
}

#[test]
fn both_jumps_hit_the_same_bag_but_only_the_first_registers_a_ring_until_reset() {
    let media = crate::media();
    // Captured C/X press and release times. Draining the event log between
    // jumps must not reset state, even after the object has been removed.
    for [up, x, end, jump2, up2, x2, end2] in [
        [
            50.144, 161.4, 200.837, 1301.883, 1351.367, 1456.582, 1501.482,
        ],
        [
            50.943, 159.295, 201.248, 2200.459, 2251.145, 2358.661, 2401.944,
        ],
        [
            51.389, 155.464, 202.837, 3500.939, 3550.857, 3656.749, 3702.283,
        ],
        [
            52.571, 157.844, 200.121, 6504.335, 6550.331, 6658.485, 6702.007,
        ],
    ] {
        let mut scene = jump(AIR, up, &[(x, end)]);
        scene.inputs.extend([
            Input::new(jump2, "jump", true),
            Input::new(up2, "jump", false),
            Input::new(x2, "X", true),
            Input::new(end2, "X", false),
        ]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(1200.);
        assert_eq!(s.report().objects.len(), 1);
        assert_eq!(s.report().removals.len(), 1);
        assert_eq!(s.report().hits.len(), 1);
        s.drain_events();
        s.play_to(jump2 + 1300.);
        let r = s.report();
        assert_eq!(r.hits.len(), 1);
        assert_eq!(r.hits[0].2, "jump_attack");
        assert!(r.objects.is_empty() && r.removals.is_empty(), "{jump2}");
        assert!(r.costs.is_empty() && r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(s.world().cooldown(49), 0.);
        s.reset();
        s.play_to(1200.);
        assert_eq!(s.report().objects.len(), 1);
    }
}

#[test]
fn a_pure_jump_or_a_whiff_does_not_consume_the_first_ring() {
    let media = crate::media();
    for whiff in [false, true] {
        let mut scene = jump(AIR, 50.135, &[]);
        if whiff {
            // Synthetic miss facing away, then turn back toward the same bag.
            scene.options["dir"] = (-1).into();
            scene.inputs.extend([
                Input::new(158., "X", true),
                Input::new(203., "X", false),
                Input::new(1900., "right", true),
                Input::new(1940., "right", false),
            ]);
        }
        scene.inputs.extend([
            Input::new(2200.009, "jump", true),
            Input::new(2250.332, "jump", false),
            Input::new(2357.477, "X", true),
            Input::new(2400.725, "X", false),
        ]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(1400.);
        assert!(s.report().hits.is_empty() && s.report().objects.is_empty());
        assert_eq!(s.report().motions.len(), if whiff { 3 } else { 1 });
        s.play_to(3500.);
        let r = s.report();
        assert_eq!(r.hits.len(), 1);
        assert!(r.hits[0].0 > 2200.);
        assert_eq!(r.objects, [(r.hits[0].0, RING)]);
        assert_eq!(r.removals.len(), 1);
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn guided_buttons_and_the_automatic_jump_shortcut_are_distinct_routes() {
    let media = crate::media();
    let mut s = Session::new(media, Scenario::new(AIR, 1).unwrap()).unwrap();
    assert!(s.press_skill(AIR, 1));
    s.input("A", false);
    s.advance(1450.);
    let manual = s.report();
    assert_eq!(manual.hits.len(), 1);
    assert_eq!(manual.objects.len(), 1);
    assert!(manual.costs.is_empty());
    s.reset();
    s.play_to(1600.);
    let guided = s.report();
    assert_eq!(guided.hits.len(), 3);
    assert_eq!(guided.objects.len(), 1);
    assert_eq!(guided.costs.len(), 1);
    assert!(guided.missing.is_empty() && guided.refused.is_empty());
}
