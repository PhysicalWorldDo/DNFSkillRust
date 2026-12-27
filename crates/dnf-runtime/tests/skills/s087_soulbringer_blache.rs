//! 7142, 0:2:87 Lv14. Right B/C and left A/B keep the bag at world x=713.
//! Empty A/B have no bag but both fish impacts still stop on native unit
//! 262144. Its contacts and those of 262145 never request a health write.
//! Arrival, cancellation and reset below are Rust-only controls.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Media, Scenario, Session};
use dnf_sim::world::{EventKind, Track};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const BLACHE: SkillKey = SkillKey::new(0, 2, 87);
const HP: i64 = 4_675_375_616;
const CASES: [(i32, bool); 3] = [(1, false), (-1, false), (1, true)];
const SWAMP: u32 = 20053;
const FISH: u32 = 20054;
const RELAY: u32 = 30582;
const CLIPS: [&str; 3] = [
    "newblachefisheffect_00.ani",
    "newblacheattack_00.ani",
    "newblacheattackbottom_00.ani",
];

fn scene(dir: i32, empty: bool) -> Scenario {
    let mut sc = Scenario::new(BLACHE, 0).unwrap();
    sc.options = json!({
        "x":613,"y":255,"z":0,"dir":dir,"speed":148.5,"variant":0,
        "level":14,"seed":20261220,"hp":10000,"mp":10000,"cubes":100,"targets":[]
    });
    if !empty {
        sc.options["targets"] = json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":HP}]);
    }
    sc.inputs = vec![Input::new(0., "A", true), Input::new(39., "A", false)];
    sc
}

fn single(media: &Arc<Media>, dir: i32, empty: bool) -> Session {
    Session::new(media.clone(), scene(dir, empty)).unwrap()
}

fn object(s: &Session, id: u32) -> &Track {
    let mut tracks = s
        .world()
        .objects()
        .iter()
        .map(|o| &o.track)
        .filter(|t| t.object == Some(id));
    let t = tracks.next().unwrap_or_else(|| panic!("missing {id}"));
    assert!(tracks.next().is_none(), "duplicate {id}");
    t
}

fn frame_time(s: &Session, entity: u64, index: i32) -> f64 {
    s.events()
        .iter()
        .find(|e| {
            e.entity == entity && matches!(e.kind, EventKind::Frame { frame } if frame == index)
        })
        .unwrap_or_else(|| panic!("missing frame {index} of entity {entity}"))
        .time
}

// Compare the input-relative native range with one simulation update of slack.
fn observed(s: &Session, what: &str, at: f64, (lo, hi): (f64, f64)) {
    let step = s.world().base_step();
    assert!(
        (lo - step..=hi + step).contains(&at),
        "{what} at {at} ms, expected {lo}..{hi} ms within {step} ms"
    );
}

#[test]
fn only_seven_distinct_relays_and_the_same_fish_twice_write_to_the_fixed_bag() {
    let media = crate::media();
    for (dir, empty) in CASES {
        let mut s = single(&media, dir, empty);
        s.play_to(400.);
        let swamp = object(&s, SWAMP);
        let fish = object(&s, FISH);
        let cast = swamp.origin.cast;
        let fish_id = fish.origin.entity;
        let offset = 613. + 138. * f64::from(dir);
        assert_eq!(
            (swamp.pose.x, swamp.pose.y, swamp.pose.dir),
            (offset, 255., dir)
        );
        assert_eq!((fish.pose.x, fish.pose.y, fish.pose.dir), (613., 255., dir));
        assert_eq!(s.world().active().unwrap().origin.cast, cast);
        assert_eq!(fish.origin.cast, cast);
        assert_eq!(s.world().targets().len(), if empty { 0 } else { 1 });
        if !empty {
            assert_eq!(s.world().targets()[0].pose.x, 713.);
        }

        s.play_to(7000.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 87)]);
        assert_eq!(r.costs, [(0., 1689, 5, Some(130000.))]);
        assert!(r.motions[0].1.ends_with("newblachebody_body.ani"));
        assert_eq!(r.end[0].2, "complete");
        observed(&s, "return", r.end[0].0, (1001.48, 1003.692));
        assert!(r.missing.is_empty() && r.refused.is_empty());
        let mut live = BTreeMap::new();
        let mut relays = BTreeSet::new();
        let mut keys = Vec::new();
        for e in s.events() {
            match &e.kind {
                EventKind::Register { object, .. } => {
                    assert_eq!((e.skill, e.cast), (BLACHE, cast));
                    assert!(live.insert(e.entity, *object).is_none());
                }
                EventKind::Write {
                    target,
                    key,
                    before,
                    after,
                    net,
                    ..
                } => {
                    assert_eq!((e.skill, e.cast), (BLACHE, cast));
                    assert_eq!((target.as_str(), *before, *after, *net), ("1", HP, HP, 0));
                    match live[&e.entity] {
                        RELAY => {
                            assert_eq!(key, "swamp");
                            assert!(relays.insert(e.entity), "second write from one relay");
                        }
                        FISH => {
                            assert_eq!(e.entity, fish_id);
                            assert!(matches!(key.as_str(), "attack1" | "attack2"));
                        }
                        id => panic!("unexpected write from {id}"),
                    }
                    keys.push(key.as_str());
                }
                EventKind::Remove { object } => {
                    assert_eq!(live.remove(&e.entity), Some(*object));
                }
                _ => {}
            }
        }
        assert!(live.is_empty());
        if empty {
            assert!(keys.is_empty() && r.hits.is_empty());
        } else {
            assert_eq!(relays.len(), 7);
            assert_eq!(
                keys,
                [
                    "swamp", "swamp", "attack1", "swamp", "attack2", "swamp", "swamp", "swamp",
                    "swamp"
                ]
            );
            assert!(r.hits[2].0 < r.end[0].0 && r.end[0].0 < r.hits[3].0);
        }
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn locked_hp_does_not_hide_the_two_bite_coefficients() {
    let media = crate::media();
    for dir in [1, -1] {
        let mut s = single(&media, dir, false);
        s.play_to(4000.);
        let mut attacks = Vec::new();
        let mut swamp = Vec::new();
        for e in s.events() {
            if let EventKind::Write {
                key, damage_input, ..
            } = &e.kind
            {
                let value = damage_input.unwrap().attack;
                if key == "swamp" {
                    swamp.push(value);
                } else {
                    attacks.push((key.as_str(), value));
                }
            }
        }
        // resolution_end.raw_6 from the four Lv14 bag runs, before the HP lock.
        assert_eq!(swamp, [46656; 7]);
        assert_eq!(attacks, [("attack1", 277685), ("attack2", 375499)]);
    }
}

#[test]
fn swamp_checks_the_first_update_and_writes_each_round_on_its_own_deadline() {
    let media = crate::media();
    // The first two clears precede the first submission. The eight pulse calls
    // include initialization. Only the seven bag resolutions below wrote HP.
    let registered = [
        (10.145, 15.799),
        (511.277, 515.7),
        (1010.469, 1020.381),
        (1513.257, 1522.385),
        (2014.596, 2024.458),
        (2515.301, 2526.852),
        (3016.153, 3031.621),
    ];
    let written = [
        (14.786, 21.93),
        (514.019, 520.334),
        (1013.822, 1023.152),
        (1515.844, 1526.65),
        (2018.852, 2027.376),
        (2518.508, 2531.184),
        (3020.573, 3033.883),
    ];
    for dir in [1, -1] {
        let mut s = single(&media, dir, false);
        s.play_to(4000.);
        let mut relays = BTreeMap::new();
        let mut rounds = Vec::new();
        for e in s.events() {
            match &e.kind {
                EventKind::Register { object: RELAY, .. } => {
                    relays.insert(e.entity, e.time);
                }
                EventKind::Write { key, .. } if key == "swamp" => {
                    rounds.push((relays.remove(&e.entity).unwrap(), e.time));
                }
                _ => {}
            }
        }
        assert_eq!(rounds.len(), 7);
        for (i, (start, hit)) in rounds.into_iter().enumerate() {
            observed(&s, "swamp relay", start, registered[i]);
            observed(&s, "swamp write", hit, written[i]);
        }
    }
}

#[test]
fn swamp_retires_after_the_last_submission_even_without_a_bag() {
    let media = crate::media();
    for (dir, empty) in CASES {
        let mut s = single(&media, dir, empty);
        s.play_to(2950.);
        let field = object(&s, SWAMP);
        let id = field.origin.entity;
        assert_eq!(field.frame, 47);
        s.play_to(4000.);
        let retired = s
            .events()
            .iter()
            .find(|e| e.entity == id && matches!(e.kind, EventKind::Remove { object: SWAMP }))
            .unwrap();
        // All six native casts stay on frame 47 past the 2880 ms clip.
        observed(&s, "swamp removal", retired.time, (3020.665, 3033.983));
        observed(&s, "swamp frame 0", frame_time(&s, id, 0), (9.053, 13.695));
        if !empty {
            let r = s.report();
            let last = r.objects.iter().rfind(|o| o.1 == RELAY).unwrap().0;
            assert!((0.0..=s.world().base_step()).contains(&(retired.time - last)));
        }
    }
}

#[test]
fn arriving_after_the_seventh_round_cannot_open_an_extra_target_slot() {
    let media = crate::media();
    // The late bag starts at x=1350, with its near edge at 1297. Moving the
    // caster and first bag together moves the bite's far edge from 1363 to 1163.
    for (caster, bag, in_bite) in [(413, 513, false), (613, 713, true)] {
        let mut sc = scene(1, false);
        sc.options["x"] = caster.into();
        sc.options["targets"][0]["x"] = bag.into();
        sc.options["targets"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"late","x":1350,"y":255,"mode":"lock","hp":HP}));
        let mut enter = Input::new(3250., "target", true);
        enter.params = json!({"id":"late","x":bag,"y":255});
        sc.inputs.push(enter);
        let mut s = Session::new(media.clone(), sc).unwrap();
        assert_eq!(s.world().actor().pose.x, f64::from(caster));
        assert_eq!(s.world().targets()[0].pose.x, f64::from(bag));
        assert_eq!(s.world().targets()[1].pose.x, 1350.);
        s.play_to(400.);
        let fish = object(&s, FISH).origin.entity;
        s.play_to(3249.);
        assert_eq!(s.world().targets()[1].pose.x, 1350.);
        let before = s.report();
        assert_eq!(before.hits.iter().filter(|h| h.1 == "1").count(), 9);
        if in_bite {
            let late: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| match &e.kind {
                    EventKind::Write { target, key, .. } if target == "late" => {
                        Some((e.time, e.entity, key.as_str()))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(late, [(frame_time(&s, fish, 24), fish, "attack2")]);
        } else {
            assert!(before.hits.iter().all(|h| h.1 != "late"));
            assert!(before.contacts.iter().all(|c| c.1 != "late"));
        }
        s.play_to(3250.);
        assert_eq!(s.world().targets()[1].pose.x, f64::from(bag));
        s.play_to(4200.);
        assert_eq!(s.world().targets()[1].pose.x, f64::from(bag));
        let after = s.report();
        assert_eq!(after.hits, before.hits);
        assert_eq!(after.contacts, before.contacts);
    }
}

fn check_stops(s: &mut Session) {
    s.play_to(400.);
    let fish = object(s, FISH).origin.entity;
    s.play_to(3200.);
    // Each impact holds one 60 ms animation frame. Two targets in the same
    // frame never double the hold. Empty 7142 still accepts a non-HP contact.
    for (frame, pause) in [(10, 50.), (24, 70.)] {
        let start = frame_time(s, fish, frame);
        let next = frame_time(s, fish, frame + 1);
        observed(s, "fish hold", next - start - 60., (pause, pause));
    }
}

#[test]
fn one_stop_per_attack_on_either_side_of_the_bag() {
    let media = crate::media();
    for dir in [1, -1] {
        let mut s = single(&media, dir, false);
        check_stops(&mut s);
        let r = s.report();
        for (key, window) in [
            ("attack1", (614.138, 622.484)),
            ("attack2", (1505.331, 1509.993)),
        ] {
            let hit = r.hits.iter().find(|h| h.2 == key).unwrap();
            observed(&s, key, hit.0, window);
        }
    }
}

#[test]
fn empty_room_keeps_both_impact_stops_without_creating_damage_targets() {
    let media = crate::media();
    let mut s = single(&media, 1, true);
    check_stops(&mut s);
    assert!(s.world().targets().is_empty() && s.report().hits.is_empty());
}

#[test]
fn opening_effect_appears_during_summon_and_outlives_the_cast() {
    let media = crate::media();
    for (dir, empty) in CASES {
        let mut s = single(&media, dir, empty);
        s.play_to(4000.);
        let r = s.report();
        let start = r
            .effects
            .iter()
            .find(|e| e.1.ends_with(CLIPS[0]))
            .unwrap()
            .0;
        let end = r
            .releases
            .iter()
            .find(|e| e.1.ends_with(CLIPS[0]))
            .unwrap()
            .0;
        observed(&s, "opening effect", start, (9.885, 15.283));
        observed(&s, "opening release", end, (2792.708, 2800.787));
    }
}

#[test]
fn fish_and_both_explosion_layers_share_frame_24_then_retire_independently() {
    let media = crate::media();
    for (dir, empty) in CASES {
        let mut s = single(&media, dir, empty);
        s.play_to(1900.);
        let fish = object(&s, FISH);
        let id = fish.origin.entity;
        let explosion = frame_time(&s, id, 24);
        for (i, clip) in CLIPS.iter().enumerate() {
            let t = s
                .world()
                .effects()
                .iter()
                .map(|fx| &fx.track)
                .find(|t| t.motion.clock.path.ends_with(*clip))
                .unwrap();
            assert_eq!(t.origin.cast, fish.origin.cast);
            let x = 613. + if i == 0 { 0. } else { 250. * f64::from(dir) };
            assert_eq!((t.pose.x, t.pose.y, t.pose.dir), (x, 255., dir));
            if i != 0 {
                assert_eq!(t.start, explosion);
            }
        }
        s.play_to(4000.);
        let r = s.report();
        assert_eq!((r.effects.len(), r.releases.len()), (3, 3));
        let removed = r.removals.iter().find(|o| o.1 == FISH).unwrap().0;
        observed(&s, "fish removal", removed, (2899.293, 2903.913));
        observed(&s, "fish frame 0", frame_time(&s, id, 0), (14.135, 21.004));
        observed(&s, "explosion", explosion, (1504.547, 1509.564));
        for clip in &CLIPS[1..] {
            let end = r.releases.iter().find(|e| e.1.ends_with(*clip)).unwrap().0;
            observed(&s, clip, end, (2883.883, 2892.257));
        }
    }
}

#[test]
fn cancel_releases_the_actor_and_reset_clears_live_objects_and_scheduled_hits() {
    let media = crate::media();
    let mut s = single(&media, 1, false);
    s.play_to(400.);
    assert!(s.input("cancel", true));
    assert!(s.world().active().is_none());
    assert_eq!(s.report().end[0].2, "cancelled");
    s.play_to(4000.);
    assert_eq!(s.report().hits.len(), 9);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    s.reset();
    s.play_to(1900.);
    assert!(s.world().active().is_none());
    assert!(!s.world().objects().is_empty() && !s.world().effects().is_empty());
    s.reset();
    s.advance(4000.);
    assert_eq!(s.world().cooldown(87), 0.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(s.report().hits.is_empty());
}

mod blache_preset {
    use super::*;
    use dnf_sim::rule::{Request, Rules};
    use dnf_skills::registry::REGISTRY;

    // Lv14 7142 coefficients, separate from the locked target's net HP.
    const BEFORE: [i64; 2] = [173516, 234649];
    const PRESET: [i64; 2] = [277685, 375499];

    fn attacks(s: &Session, r: Request, object: Option<u32>) -> [i64; 2] {
        ["attack1", "attack2"].map(|key| {
            REGISTRY
                .damage_input_from(s.world(), r, key, 0., object)
                .unwrap()
                .attack
        })
    }

    fn check_writes(s: &Session, expected: [i64; 2], swamp: i64) {
        let mut bites = Vec::new();
        let mut pulses = Vec::new();
        for e in s.events().iter().filter(|e| e.skill == BLACHE) {
            if let EventKind::Write {
                key, damage_input, ..
            } = &e.kind
            {
                let input = damage_input.unwrap().attack;
                if key == "swamp" {
                    pulses.push(input);
                } else {
                    bites.push((key.as_str(), input));
                }
            }
        }
        assert_eq!(bites, [("attack1", expected[0]), ("attack2", expected[1])]);
        assert_eq!(pulses, [swamp; 7]);
    }

    #[test]
    fn only_the_direct_blache_request_and_fish_table_receive_the_preset_scale() {
        let media = crate::media();
        let mut s = single(&media, 1, false);
        s.play_to(400.);
        let r = object(&s, FISH).request();
        assert_eq!((r.key, r.level, r.variant), (BLACHE, 14, 0));
        assert!(!r.linked && !r.finish);
        for source in [None, Some(SWAMP), Some(RELAY)] {
            assert_eq!(attacks(&s, r, source), BEFORE);
        }
        for other in [
            Request { linked: true, ..r },
            Request { finish: true, ..r },
            Request { level: 13, ..r },
            Request { variant: 1, ..r },
            Request {
                key: SkillKey::new(0, 2, 111),
                level: 29,
                ..r
            },
        ] {
            assert_eq!(attacks(&s, other, Some(FISH)), attacks(&s, other, None));
        }
        for source in [None, Some(SWAMP), Some(RELAY), Some(FISH)] {
            let input = REGISTRY
                .damage_input_from(s.world(), r, "swamp", 0., source)
                .unwrap();
            assert_eq!(input.attack, 46656);
        }
        assert_eq!(attacks(&s, r, Some(FISH)), PRESET);
    }

    #[test]
    fn both_delayed_attacks_keep_the_cast_request_when_the_selection_changes() {
        let media = crate::media();
        let mut s = single(&media, 1, false);
        s.play_to(400.);
        let fish = object(&s, FISH).origin;
        let whip = SkillKey::new(0, 2, 111);
        assert!(s.select(whip, 0));
        assert_eq!(s.world().selection().key, whip);
        s.play_to(1200.);
        assert!(s.world().active().is_none());
        assert_eq!(object(&s, FISH).origin.entity, fish.entity);
        assert!(s.select(SkillKey::new(0, 2, 5), 0));
        s.play_to(4000.);
        let owners: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write { key, .. } if matches!(key.as_str(), "attack1" | "attack2") => {
                    Some((e.skill, e.cast, e.entity))
                }
                _ => None,
            })
            .collect();
        assert_eq!(owners, [(BLACHE, fish.cast, fish.entity); 2]);
        check_writes(&s, PRESET, 46656);
    }

    #[test]
    fn disabled_or_modified_presets_keep_their_own_unscaled_damage_inputs() {
        let media = crate::media();
        for change in [
            json!({"prepared":false}),
            json!({"pvp":true}),
            json!({"weapon":"short"}),
            json!({"passives":{"18":0}}),
            json!({"passives":{"82":0}}),
            json!({"passives":{"25":10}}),
            json!({"passives":{"89":22}}),
            json!({"passives":{"244":13}}),
            json!({"passives":{"341":6}}),
            json!({"level":13}),
        ] {
            let mut sc = scene(1, false);
            sc.options
                .as_object_mut()
                .unwrap()
                .extend(change.as_object().unwrap().clone());
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(400.);
            let r = object(&s, FISH).request();
            let expected = attacks(&s, r, None);
            assert_eq!(attacks(&s, r, Some(FISH)), expected, "{change}");
            let swamp = REGISTRY
                .damage_input(s.world(), r, "swamp", 0.)
                .unwrap()
                .attack;
            s.play_to(4000.);
            check_writes(&s, expected, swamp);
        }
    }

    #[test]
    fn manually_renewed_keiga_or_kalla_is_distinct_from_the_initial_buff() {
        let media = crate::media();
        for (id, name) in [(18, "keiga"), (82, "kalla")] {
            let mut s = single(&media, 1, false);
            assert_eq!(s.world().buffs()[name].origin.cast, 0);
            let key = SkillKey::new(0, 2, id);
            assert!(s.press_skill(key, 0));
            s.input("A", false);
            s.advance(1500.);
            let renewed = s.world().buffs()[name].origin;
            assert_ne!(renewed.cast, 0);
            assert_eq!(renewed.request.key, key);
            assert!(s.press_skill(BLACHE, 0));
            s.input("A", false);
            s.advance(4000.);
            check_writes(&s, BEFORE, 46656);
        }
    }
}

mod saya_before_blache {
    use super::*;

    const SAYA: SkillKey = SkillKey::new(0, 2, 36);
    const FIELD: u32 = 20012;
    const A: f64 = 1066.131;
    const B: f64 = 1101.09;

    fn press(s: &mut Session, key: SkillKey) {
        assert!(s.press_skill(key, 0));
        s.advance(39.);
        assert!(s.input("A", false));
        assert!(!s.world().held("A"));
    }

    enum Setup {
        Recorded,
        Retired,
        Unprepared,
        Reversed,
    }

    fn pair(media: &Arc<Media>, gap: f64, setup: Setup) -> [i64; 2] {
        let dir = if matches!(setup, Setup::Reversed) {
            -1
        } else {
            1
        };
        let prepared = !matches!(setup, Setup::Unprepared);
        let field_live = !matches!(setup, Setup::Retired);
        let mut sc = scene(dir, false);
        sc.inputs.clear();
        if !prepared {
            sc.options["prepared"] = false.into();
        }
        let mut s = Session::new(media.clone(), sc).unwrap();
        press(&mut s, SAYA);
        s.play_to(400.);
        let field = object(&s, FIELD);
        let source = field.origin;
        let r = source.request;
        assert_eq!((r.key, r.level, r.variant), (SAYA, 44, 0));
        assert!(!r.linked && !r.finish);
        assert_eq!(source.cast, s.world().active().unwrap().origin.cast);
        assert_eq!(
            (field.pose.x, field.pose.y),
            (613. + 122. * f64::from(dir), 255.)
        );

        s.play_to(gap);
        let w = s.world();
        assert!((w.time() - gap).abs() < 1e-6);
        let begin = w.now();
        assert!(begin <= gap && gap - begin < w.base_step());
        assert_eq!(w.last_cast_start(36), Some(0.));
        assert_eq!(w.flag("unprepared"), !prepared);
        let p = w.actor().pose;
        assert_eq!((p.x, p.y, p.z, p.dir), (613., 255., 0., dir));
        let [bag] = w.targets() else {
            panic!("expected a single bag")
        };
        let b = bag.pose;
        assert_eq!((b.x, b.y, b.z, b.dir), (713., 255., 0., 1));
        assert!(bag.fixed && bag.mode == "lock" && bag.hp == HP);
        if field_live {
            let current = object(&s, FIELD);
            assert_eq!(current.origin.entity, source.entity);
            assert!(current.strike().is_some_and(|hit| !hit.closed));
        } else {
            assert!(w.objects().iter().all(|o| o.track.object != Some(FIELD)));
        }

        press(&mut s, BLACHE);
        s.play_to(gap + 400.);
        let fish = object(&s, FISH).origin;
        assert_eq!(fish.cast, s.world().active().unwrap().origin.cast);
        assert_ne!(fish.cast, source.cast);
        let r = fish.request;
        assert_eq!((r.key, r.level, r.variant), (BLACHE, 14, 0));
        assert!(!r.linked && !r.finish);

        s.play_to(gap + 6100.);
        let report = s.report();
        assert_eq!(report.begin, [(0., 36), (begin, 87)]);
        assert!(report.refused.is_empty() && report.missing.is_empty());
        let end = s
            .events()
            .iter()
            .find(|e| {
                e.entity == source.entity && matches!(e.kind, EventKind::Remove { object: FIELD })
            })
            .unwrap();
        assert_eq!((end.skill, end.cast), (SAYA, source.cast));
        assert_eq!(end.time > begin, field_live);

        // The native capture windows have a gap during Saya's pulses.
        // Attribute writes by cast and entity, never by the combined hit count.
        let mut relay_ids = BTreeSet::new();
        let mut pulses = Vec::new();
        let mut bites = Vec::new();
        for e in s.events().iter().filter(|e| e.skill == BLACHE) {
            match &e.kind {
                EventKind::Register { object: RELAY, .. } => {
                    assert_eq!(e.cast, fish.cast);
                    assert!(relay_ids.insert(e.entity));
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
                    assert_eq!(e.cast, fish.cast);
                    assert_eq!((target.as_str(), *before, *after, *net), ("1", HP, HP, 0));
                    let input = damage_input.unwrap().attack;
                    if key == "swamp" {
                        assert!(relay_ids.remove(&e.entity));
                        pulses.push(input);
                    } else {
                        assert_eq!(e.entity, fish.entity);
                        assert_eq!(end.time > e.time, field_live);
                        bites.push((key.as_str(), input));
                    }
                }
                _ => {}
            }
        }
        assert_eq!(pulses, [46656; 7]);
        let [("attack1", first), ("attack2", second)] = bites.as_slice() else {
            panic!("unexpected fish writes {bites:?}");
        };
        [*first, *second]
    }

    #[test]
    fn right_a_keeps_both_fish_inputs_with_the_original_saya_still_present() {
        let media = crate::media();
        assert_eq!(pair(&media, A, Setup::Recorded), [277685, 375499]);
    }

    #[test]
    fn right_b_repeats_both_fish_inputs_with_the_original_saya_still_present() {
        let media = crate::media();
        assert_eq!(pair(&media, B, Setup::Recorded), [277685, 375499]);
    }

    // Rust-only controls for the scope of the two measured sequences.
    #[test]
    fn a_past_saya_cast_after_the_field_has_retired_is_insufficient() {
        let media = crate::media();
        assert_eq!(pair(&media, 6100., Setup::Retired), [173516, 234649]);
    }

    #[test]
    fn a_live_saya_does_not_extend_the_pair_to_other_presets_or_directions() {
        let media = crate::media();
        assert_eq!(pair(&media, A, Setup::Unprepared), [173516, 234649]);
        assert_eq!(pair(&media, B, Setup::Reversed), [173516, 234649]);
    }
}

// Rust-only consistency check. The ordinary bag and reversed target facing
// are controls, not additional 7142 observations.
#[test]
fn saya_pair_fish_inputs_before_contact_ignore_fixed_bag_hp_lock_and_facing() {
    use dnf_sim::rule::Rules;
    use dnf_skills::registry::REGISTRY;

    let media = crate::media();
    let saya = SkillKey::new(0, 2, 36);
    let gap = 1066.131;
    let inputs =
        [("lock", 1), ("bag", 1), ("lock", -1), ("bag", -1)].map(|(mode, dir)| {
            let mut sc = scene(1, false);
            sc.inputs.clear();
            sc.options["targets"][0]["mode"] = mode.into();
            sc.options["targets"][0]["dir"] = dir.into();
            let mut s = Session::new(media.clone(), sc).unwrap();
            for (at, key) in [(0., saya), (gap, BLACHE)] {
                s.play_to(at);
                assert!(s.press_skill(key, 0));
                s.advance(39.);
                assert!(s.input("A", false));
            }
            s.play_to(gap + 400.);
            let w = s.world();
            let [bag] = w.targets() else {
                panic!("expected one fixed bag")
            };
            assert!(bag.fixed && bag.mode == mode && bag.hp > 0);
            assert_eq!(bag.pose.dir, dir);
            assert_eq!(bag.hp < HP, mode == "bag");
            let field = object(&s, 20012);
            assert_eq!(field.request().key, saya);
            assert!(field.strike().is_some_and(|hit| !hit.closed));
            let fish = object(&s, FISH);
            assert_eq!(fish.request().key, BLACHE);
            assert_eq!(fish.from.dir, 1);
            assert!(bag.pose.x > fish.from.x);
            assert_eq!((bag.pose.y, bag.pose.z), (fish.from.y, fish.from.z));
            assert_eq!(fish.contacts(0), 0);
            assert!(!s.events().iter().any(
                |e| e.entity == fish.origin.entity && matches!(e.kind, EventKind::Write { .. })
            ));
            ["attack1", "attack2"].map(|key| {
                REGISTRY
                    .damage_input_from(w, fish.request(), key, 0., fish.object)
                    .unwrap()
                    .attack
            })
        });
    assert_eq!(inputs, [[277685, 375499]; 4]);
}
