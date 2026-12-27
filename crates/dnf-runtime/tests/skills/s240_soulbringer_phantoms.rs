//! 7142, 0:2:240 Lv21. Right single casts, ordinary B/C and VP1/VP2 A/B.
//! Left, empty and the two separately captured preset sequences use A/B.
//! The stationary bag is at world x=713. Accepts can include relays; only
//! writes bound to that same bag and registered entity count as damage.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::{Event, EventKind, Track};
use serde_json::json;

const BLADE: SkillKey = SkillKey::new(0, 2, 240);
const SAYA: SkillKey = SkillKey::new(0, 2, 36);
const RASA: SkillKey = SkillKey::new(0, 2, 75);
const HP: i64 = 4_675_375_616;

fn right(vp: u32) -> Session {
    trial(vp, |_| {})
}

fn trial(vp: u32, configure: impl FnOnce(&mut Scenario)) -> Session {
    let mut sc = Scenario::new(BLADE, vp).unwrap();
    sc.options["x"] = 613.into();
    sc.options["y"] = 255.into();
    sc.options["dir"] = 1.into();
    sc.options["targets"] = json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":HP}]);
    sc.inputs = vec![Input::new(0., "A", true), Input::new(39., "A", false)];
    sc.until = 10000.;
    configure(&mut sc);
    Session::new(crate::media(), sc).unwrap()
}

fn registrations(s: &Session, id: u32) -> Vec<&Event> {
    s.events()
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Register { object, .. } if object == id))
        .collect()
}

fn same_source(a: &Event, b: &Event) -> bool {
    (a.skill, a.cast, a.entity) == (b.skill, b.cast, b.entity)
}

fn removed(s: &Session, src: &Event) -> f64 {
    let EventKind::Register { object, .. } = src.kind else {
        unreachable!()
    };
    let mut times = s.events().iter().filter(|e| {
        same_source(src, e) && matches!(e.kind, EventKind::Remove { object: id } if id == object)
    });
    let end = times
        .next()
        .unwrap_or_else(|| panic!("missing removal of {object} entity {}", src.entity));
    assert!(times.next().is_none() && end.time >= src.time);
    end.time
}

fn bag_writes(s: &Session, src: &Event, attack: &str) -> Vec<f64> {
    let mut accepted = false;
    let mut writes = vec![];
    for e in s.events().iter().filter(|e| same_source(src, e)) {
        match &e.kind {
            EventKind::Accept { target } if target == "1" => accepted = true,
            EventKind::Write {
                target,
                key,
                before,
                after,
                net,
                ..
            } => {
                assert!(accepted && e.time >= src.time);
                assert_eq!((target.as_str(), key.as_str()), ("1", attack));
                assert_eq!((*before, *after, *net), (HP, HP, 0));
                writes.push(e.time);
                accepted = false;
            }
            _ => {}
        }
    }
    let end = removed(s, src);
    assert!(writes.iter().all(|&at| at <= end));
    writes
}

fn first_wave(vp: u32, count: usize) {
    let mut s = right(vp);
    s.replay();
    let mist = registrations(&s, 17024);
    assert_eq!(mist.len(), 1);
    let ghosts = registrations(&s, 17026);
    let strikes = registrations(&s, 17027);
    assert_eq!((ghosts.len(), strikes.len()), (count, count), "VP{vp}");
    let mut hits = vec![];
    for (ghost, strike) in ghosts.iter().zip(&strikes) {
        for src in [ghost, strike] {
            assert_eq!((src.skill, src.cast), (BLADE, mist[0].cast));
        }
        assert!((ghost.time - strike.time).abs() <= s.world().base_step());
        let times = bag_writes(&s, strike, "attack1");
        assert_eq!(times.len(), 1);
        removed(&s, ghost);
        hits.push(times[0]);
    }
    let wind = s.events().iter().find(|e| {
        e.cast == mist[0].cast
            && matches!(&e.kind, EventKind::FxCreate { path } if path.ends_with("/slash_before.ani"))
    }).unwrap();
    // The last pending strike still connects after the field stops spawning.
    assert!(strikes.last().unwrap().time <= wind.time && wind.time < *hits.last().unwrap());
    assert!(hits.windows(2).all(|w| w[0] < w[1]));
    let (first, interval) = if vp == 1 {
        (174., 101.6)
    } else {
        (213., 141.8)
    };
    assert!((strikes[0].time - mist[0].time - first).abs() <= s.world().base_step());
    for (i, strike) in strikes.iter().enumerate() {
        let elapsed = strike.time - strikes[0].time;
        assert!(
            (elapsed - i as f64 * interval).abs() <= s.world().base_step(),
            "VP{vp} pulse {i} after {elapsed} ms"
        );
    }
}

#[test]
fn ordinary_pairs_33_ghosts_with_33_delayed_strikes() {
    first_wave(0, 33);
}

#[test]
fn vp1_pairs_26_ghosts_with_26_delayed_strikes() {
    first_wave(1, 26);
}

#[test]
fn vp2_preserves_all_33_blade_strikes() {
    first_wave(2, 33);
}

// Each locked write still carries the pre-defence percent input. Undo the
// -100, then use the unsplit finish as a reference for the common multiplier.
fn coefficient(s: &Session, attack: &str) -> f64 {
    let mut values = s.events().iter().filter_map(|e| match &e.kind {
        EventKind::Write {
            key, damage_input, ..
        } if e.skill == BLADE && key == attack => Some(damage_input.as_ref().unwrap().attack),
        _ => None,
    });
    let first = values.next().unwrap();
    assert!(values.all(|x| x == first));
    (first + 100) as f64
}

#[test]
fn actual_damage_inputs_keep_group_divisors_independent_of_spawn_counts() {
    for (vp, divisor) in [(0, 31.), (1, 25.), (2, 31.)] {
        let mut s = right(vp);
        s.replay();
        let total = coefficient(&s, "finish") / 0.453700006;
        for (key, weight, n) in [("attack1", 0.2236, divisor), ("attack2", 0.322600007, 4.)] {
            let actual = coefficient(&s, key);
            // Truncation of the finish and individual attack coefficients.
            assert!(
                (actual - total * weight / n).abs() <= 1.1,
                "VP{vp} {key} divisor {n}"
            );
        }
    }
}

#[test]
fn each_natural_close_has_one_four_cut_entity_and_one_later_finisher() {
    for vp in 0..=2 {
        let mut s = right(vp);
        s.replay();
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.begin.iter().filter(|b| b.1 == 240).count(), 1);
        let inputs: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Input { key, down } if key == "A" => Some((e.time, *down)),
                _ => None,
            })
            .collect();
        assert_eq!(inputs, [(0., true), (39., false)]);
        assert!(s.events().iter().any(|e| e.skill == BLADE
            && matches!(e.kind, EventKind::Begin { variant, level: 21, .. } if variant == vp)));
        let cuts = registrations(&s, 17028);
        let finish = registrations(&s, 17029);
        assert_eq!((cuts.len(), finish.len()), (1, 1));
        assert_eq!((cuts[0].skill, finish[0].skill), (BLADE, BLADE));
        assert_eq!(cuts[0].cast, finish[0].cast);
        assert_ne!(cuts[0].entity, finish[0].entity);
        let four = bag_writes(&s, cuts[0], "attack2");
        let last = bag_writes(&s, finish[0], "finish");
        assert_eq!((four.len(), last.len()), (4, 1));
        for (&at, offset) in four.iter().zip([0., 150., 350., 400.]) {
            assert!((at - four[0] - offset).abs() <= s.world().base_step());
        }
        assert!((last[0] - four[0] - 1140.).abs() <= s.world().base_step());
        assert!(s.world().active().is_none());
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert_eq!(r.effects.len(), r.releases.len());
    }
}

fn unit(s: &Session, template: u32) -> &Track {
    let mut units = s
        .world()
        .objects()
        .iter()
        .map(|o| &o.track)
        .filter(|t| t.object == Some(template));
    let track = units
        .next()
        .unwrap_or_else(|| panic!("missing {template} at {} ms", s.world().now()));
    assert!(units.next().is_none());
    track
}

fn layer<'a>(s: &'a Session, owner: SkillKey, clip: &str) -> &'a Track {
    let mut layers = s
        .world()
        .effects()
        .iter()
        .map(|o| &o.track)
        .filter(|t| t.request().key == owner && t.motion.clock.path.ends_with(clip));
    let track = layers
        .next()
        .unwrap_or_else(|| panic!("missing {clip} at {} ms", s.world().now()));
    assert!(layers.next().is_none());
    track
}

fn position(t: &Track) -> (f64, f64, f64) {
    (t.pose.x, t.pose.y, t.pose.z)
}

#[test]
fn field_and_both_terminal_attacks_use_the_native_world_center() {
    for (vp, x, at) in [(0, 735., 6200.), (1, 613., 4200.), (2, 735., 6200.)] {
        let mut s = right(vp);
        s.play_to(at);
        assert_eq!(position(unit(&s, 17024)), (x, 255., 0.));
        assert_eq!(position(unit(&s, 17028)), (x, 256., 0.));
        assert_eq!(position(unit(&s, 17029)), (x, 255., 100.));
    }
}

#[test]
fn vp1_retains_both_followers_through_their_exit_and_retires_each_once() {
    let mut s = right(1);
    s.play_to(350.);
    let followers: Vec<_> = s
        .world()
        .objects()
        .iter()
        .filter(|o| o.track.object == Some(109064750))
        .map(|o| position(&o.track))
        .collect();
    assert_eq!(followers.len(), 2);
    assert!(followers.contains(&(583., 255., 100.)) && followers.contains(&(533., 255., 40.)));
    s.play_to(10000.);
    let pets = registrations(&s, 109064750);
    let close = registrations(&s, 17028);
    assert_eq!((pets.len(), close.len()), (2, 1));
    assert_ne!(pets[0].entity, pets[1].entity);
    for pet in pets {
        assert_eq!((pet.skill, pet.cast), (BLADE, close[0].cast));
        // The two native runs enter state 4 at the four-cut transition.
        // The 490 ms exit clip completes before destruction at ~4469 ms.
        let tail = removed(&s, pet) - close[0].time;
        assert!(
            (tail - 500.).abs() <= s.world().base_step(),
            "pet exit {tail} ms"
        );
    }
}

#[test]
fn vp1_ends_the_ground_talisman_with_the_mist_after_the_pets_depart() {
    let mut s = right(1);
    s.play_to(4200.);
    let ghost_end = "bladephantom_bladephantom_ghost_end_talisman.ani";
    let ghosts = s
        .world()
        .objects()
        .iter()
        .map(|o| &o.track)
        .chain(s.world().effects().iter().map(|fx| &fx.track))
        .filter(|t| t.motion.clock.path.ends_with(ghost_end))
        .count();
    assert_eq!(ghosts, 2);
    s.play_to(5800.);
    assert!(
        !s.world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(109064750))
    );
    let floor = layer(&s, BLADE, "/bladephantom_talisman_end.ani");
    assert_eq!(position(floor), (613., 255., 0.));
    let field = unit(&s, 17024);
    assert_eq!(field.origin.cast, floor.origin.cast);
    s.play_to(10000.);
    let mist = registrations(&s, 17024);
    assert_eq!(mist.len(), 1);
    let end = removed(&s, mist[0]);
    assert!(
        (end - 6214.).abs() <= 2. * s.world().base_step(),
        "mist retired at {end}"
    );
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
}

#[test]
fn vp2_places_the_two_side_ghosts_and_retires_them_after_their_body_loops() {
    let mut s = right(2);
    s.play_to(350.);
    for (template, y) in [(109129010, 205.), (109129011, 305.)] {
        assert_eq!(position(unit(&s, template)), (513., y, 0.));
    }
    s.play_to(10000.);
    assert!(registrations(&s, 109128985).is_empty());
    for (id, at) in [(109129010, 5514.), (109129011, 5595.)] {
        let objs = registrations(&s, id);
        assert_eq!(objs.len(), 1);
        assert!((removed(&s, objs[0]) - at).abs() <= 2. * s.world().base_step());
    }
}

#[test]
fn vp2_saya_rasa_and_the_attached_mini_have_distinct_anchors_and_lifetimes() {
    let mut s = right(2);
    s.play_to(1400.);
    let saya = unit(&s, 20012);
    assert_eq!(
        (saya.request().key, saya.request().level, saya.variant()),
        (SAYA, 44, 0)
    );
    assert_eq!(position(saya), (857., 255., 0.));
    let body = layer(&s, SAYA, "/newsummonghostsayabodyeffectb_00.ani");
    assert_eq!(position(body), position(saya));
    for name in [
        "/newsummoncirclerasaloop_00.ani",
        "/newsummonghostrasabodyloop_00.ani",
    ] {
        let t = layer(&s, RASA, name);
        assert_eq!((t.request().level, t.variant()), (42, 0));
        assert_eq!(position(t), (735., 255., 0.));
    }
    s.play_to(6000.);
    let mini = layer(&s, RASA, "/newsummonghostminirasabodyend_00.ani");
    assert_eq!(position(mini), (683., 256., 70.));
    let fields = registrations(&s, 20012);
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].skill, SAYA);
    assert!((removed(&s, fields[0]) - 5603.).abs() <= 2. * s.world().base_step());
    s.play_to(6600.);
    assert!(
        s.world()
            .effects()
            .iter()
            .all(|fx| { !matches!(fx.track.request().key, SAYA | RASA) })
    );
}

fn linked_pulses(skill: SkillKey, n: usize, start: f64, end: f64, interval: f64) {
    let mut s = right(2);
    s.replay();
    let relays: Vec<_> = registrations(&s, 30582)
        .into_iter()
        .filter(|e| e.skill == skill)
        .collect();
    assert_eq!(relays.len(), n, "{skill} 30582 registrations");
    let cast = relays[0].cast;
    if skill == SAYA {
        let fields = registrations(&s, 20012);
        assert_eq!(fields.len(), 1);
        assert_eq!((fields[0].skill, fields[0].cast), (SAYA, cast));
    }
    let mut times = Vec::new();
    for src in relays {
        assert_eq!(src.cast, cast);
        let writes = bag_writes(&s, src, "attack");
        assert_eq!(writes.len(), 1);
        // Destruction followed the HP write by 5.65..10.79 ms on both captures.
        assert!(removed(&s, src) - writes[0] <= s.world().base_step());
        times.push(writes[0]);
    }
    let step = s.world().base_step();
    // Registration and contact can each land on the next simulation step.
    assert!(
        (times[0] - start).abs() <= 2. * step,
        "{skill} first {:?}",
        times[0]
    );
    assert!(
        (times[n - 1] - end).abs() <= 2. * step,
        "{skill} last {:?}",
        times[n - 1]
    );
    for pair in times.windows(2) {
        assert!(
            (pair[1] - pair[0] - interval).abs() <= step,
            "{skill} {pair:?}"
        );
    }
    assert_eq!(
        s.events()
            .iter()
            .filter(|e| e.skill == skill && matches!(e.kind, EventKind::Write { .. }))
            .count(),
        n
    );
}

#[test]
fn vp2_saya_settles_twenty_independent_field_pulses() {
    linked_pulses(SAYA, 20, 218., 5102., 255.);
}

#[test]
fn vp2_rasa_settles_ten_independent_half_second_pulses() {
    linked_pulses(RASA, 10, 718., 5230., 500.);
}

#[test]
fn vp2_distinguishes_relay_origins_from_the_locked_destination() {
    let mut s = right(2);
    let mut observed = [false; 2];
    let step = s.world().base_step();
    for tick in 1..=(5400. / step).ceil() as u32 {
        s.play_to(f64::from(tick) * step);
        for obj in s
            .world()
            .objects()
            .iter()
            .filter(|o| o.track.object == Some(30582))
        {
            let t = &obj.track;
            // registration_result gives the producer's position, whereas the
            // resolution points at the one target at x=713 for both skills.
            let (index, x) = match t.request().key {
                SAYA => (0, 857.),
                RASA => (1, 613.),
                other => panic!("unexpected relay owner {other}"),
            };
            assert_eq!((t.from.x, t.from.y, t.from.z), (x, 255., 0.));
            assert_eq!(t.strike().unwrap().direct, Some(0));
            observed[index] = true;
        }
    }
    assert_eq!(observed, [true, true]);
    s.play_to(10000.);
    assert_eq!(registrations(&s, 30582).len(), 30);
    assert_eq!(s.report().hits.len(), 68);
}

// The left-facing captures still have one stationary HP lock to the right.
// Target 262144 has extra accepts (four cuts, plus twenty Saya contacts in
// VP2), but no HP requests. It has no second bag in this Rust scenario.
fn left(vp: u32) -> Session {
    let s = trial(vp, |sc| sc.options["dir"] = (-1).into());
    let actor = s.world().actor().pose;
    assert_eq!((actor.x, actor.dir), (613., -1));
    let targets = s.world().targets();
    assert_eq!(targets.len(), 1);
    assert_eq!((targets[0].pose.x, targets[0].pose.y), (713., 255.));
    s
}

fn single(s: &Session, template: u32) -> &Event {
    let events = registrations(s, template);
    assert_eq!(events.len(), 1, "object {template}");
    events[0]
}

#[test]
fn facing_away_moves_the_field_but_keeps_both_terminal_attacks_facing_right() {
    for (vp, x, at) in [(0, 491., 6200.), (1, 613., 4200.), (2, 491., 6200.)] {
        let mut s = left(vp);
        s.play_to(at);
        let field = unit(&s, 17024);
        assert_eq!(position(field), (x, 255., 0.));
        for (id, y, z) in [(17028, 256., 0.), (17029, 255., 100.)] {
            let attack = unit(&s, id);
            assert_eq!(attack.origin.cast, field.origin.cast);
            assert_eq!(attack.pose.dir, 1);
            assert_eq!(position(attack), (x, y, z));
        }
    }
}

fn back_strikes(vp: u32, pulses: usize) {
    let mut s = left(vp);
    s.replay();
    let field = single(&s, 17024);
    let strikes = registrations(&s, 17027);
    assert_eq!(strikes.len(), pulses);
    assert_eq!(registrations(&s, 17026).len(), pulses);
    for strike in strikes {
        assert_eq!((strike.skill, strike.cast), (BLADE, field.cast));
        assert_eq!(bag_writes(&s, strike, "attack1").len(), 1);
    }
    assert_eq!(
        s.events()
            .iter()
            .filter(|e| e.skill == BLADE && matches!(e.kind, EventKind::Write { .. }))
            .count(),
        pulses + 5
    );
}

#[test]
fn left_ordinary_still_strikes_the_right_bag_33_times_before_the_cuts() {
    back_strikes(0, 33);
}

#[test]
fn left_vp1_still_strikes_the_right_bag_26_times_before_the_cuts() {
    back_strikes(1, 26);
}

#[test]
fn left_vp2_keeps_all_33_blade_strikes_separate_from_the_other_ghosts() {
    back_strikes(2, 33);
}

#[test]
fn extra_accepts_never_double_the_four_cuts_on_the_right_bag() {
    for vp in 0..=2 {
        let mut s = left(vp);
        s.replay();
        let field = single(&s, 17024);
        let cuts = single(&s, 17028);
        let finish = single(&s, 17029);
        assert_eq!((cuts.cast, finish.cast), (field.cast, field.cast));
        let four = bag_writes(&s, cuts, "attack2");
        let last = bag_writes(&s, finish, "finish");
        assert_eq!((four.len(), last.len()), (4, 1));
        assert!(four.windows(2).all(|w| w[0] < w[1]) && four[3] < last[0]);
        assert!(s.report().hits.iter().all(|h| h.1 == "1"));
    }
}

#[test]
fn left_vp2_sources_keep_their_own_origins_separate_from_the_right_bag() {
    let mut s = left(2);
    let step = s.world().base_step();
    let mut seen = [false; 2];
    for tick in 1..=(5400. / step).ceil() as u32 {
        s.play_to(f64::from(tick) * step);
        if tick == (350. / step).ceil() as u32 {
            assert_eq!(position(unit(&s, 109129010)), (713., 205., 0.));
            assert_eq!(position(unit(&s, 109129011)), (713., 305., 0.));
            assert_eq!(position(unit(&s, 20012)), (369., 255., 0.));
        }
        for t in s.world().objects().iter().map(|o| &o.track) {
            if t.object != Some(30582) {
                continue;
            }
            let (index, x) = match t.request().key {
                SAYA => (0, 369.),
                RASA => (1, 613.),
                other => panic!("unexpected left relay owner {other}"),
            };
            assert_eq!((t.from.x, t.from.y, t.from.z), (x, 255., 0.));
            assert_eq!(t.strike().unwrap().direct, Some(0));
            seen[index] = true;
        }
    }
    assert_eq!(seen, [true, true]);
}

#[test]
fn left_vp2_only_counts_the_twenty_saya_and_ten_rasa_bag_writes() {
    let mut s = left(2);
    s.replay();
    // Native 36 registered 40 children. Only 20 wrote this bag. Do not
    // require 40 Rust registrations in a scene with a single known target.
    for (owner, count) in [(SAYA, 20), (RASA, 10)] {
        let mut written = 0;
        for relay in registrations(&s, 30582)
            .into_iter()
            .filter(|e| e.skill == owner)
        {
            let hits = bag_writes(&s, relay, "attack");
            assert!(hits.len() <= 1);
            written += hits.len();
        }
        assert_eq!(written, count, "{owner}");
    }
    assert_eq!(s.report().hits.len(), 68);
}

fn empty(vp: u32) -> Session {
    let s = trial(vp, |sc| sc.options["targets"] = json!([]));
    assert!(s.world().targets().is_empty());
    s
}

#[test]
fn empty_field_keeps_the_four_cut_and_finish_entities_without_victim_attacks() {
    for vp in 0..=2 {
        let mut s = empty(vp);
        s.replay();
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.targets.is_empty());
        // The non-attacking 17025 is distinct from either half of a pulse.
        for id in [17026, 17027, 30582] {
            assert!(registrations(&s, id).is_empty(), "VP{vp} object {id}");
        }
        let mist = single(&s, 17024);
        let at = if vp == 1 { 3970. } else { 5971. };
        for id in [17028, 17029] {
            let part = single(&s, id);
            assert_eq!((part.skill, part.cast), (BLADE, mist.cast));
            assert!((part.time - at).abs() <= 2. * s.world().base_step());
            assert!(removed(&s, part) > part.time);
        }
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn empty_mist_outlives_the_finisher_through_its_own_exit() {
    for (vp, end) in [(0, 8216.), (1, 6216.), (2, 8216.)] {
        let mut s = empty(vp);
        s.replay();
        let mist_exit = removed(&s, single(&s, 17024));
        let finish_exit = removed(&s, single(&s, 17029));
        assert!(
            mist_exit > finish_exit,
            "VP{vp} mist {mist_exit}, finish {finish_exit}"
        );
        assert!((mist_exit - end).abs() <= 2. * s.world().base_step());
    }
}

#[test]
fn vp1_followers_mirror_on_the_left_and_still_depart_without_a_target() {
    for (scene, x1, x2) in [(left(1), 643., 693.), (empty(1), 583., 533.)] {
        let mut s = scene;
        s.play_to(350.);
        let followers: Vec<_> = s
            .world()
            .objects()
            .iter()
            .filter(|o| o.track.object == Some(109064750))
            .map(|o| position(&o.track))
            .collect();
        assert_eq!(followers.len(), 2);
        assert!(followers.contains(&(x1, 255., 100.)) && followers.contains(&(x2, 255., 40.)));
        s.play_to(10000.);
        let pets = registrations(&s, 109064750);
        assert_eq!(pets.len(), 2);
        let close = single(&s, 17028);
        for pet in pets {
            assert_eq!((pet.skill, pet.cast), (BLADE, close.cast));
            let tail = removed(&s, pet) - close.time;
            assert!((tail - 500.).abs() <= s.world().base_step());
        }
    }
}

#[test]
fn empty_vp2_still_summons_the_fields_but_never_attaches_a_mini() {
    let mut s = empty(2);
    s.play_to(1400.);
    assert_eq!(position(unit(&s, 109129010)), (513., 205., 0.));
    assert_eq!(position(unit(&s, 109129011)), (513., 305., 0.));
    let saya = unit(&s, 20012);
    assert_eq!(saya.request().key, SAYA);
    assert_eq!(position(saya), (857., 255., 0.));
    let rasa = layer(&s, RASA, "/newsummoncirclerasaloop_00.ani");
    assert_eq!(position(rasa), (735., 255., 0.));
    s.play_to(10000.);
    for (id, at) in [(109129010, 5516.), (109129011, 5595.), (20012, 5600.)] {
        assert!((removed(&s, single(&s, id)) - at).abs() <= 2. * s.world().base_step());
    }
    assert!(registrations(&s, 109128985).is_empty());
    assert!(registrations(&s, 30582).is_empty());
    assert!(s.events().iter().all(|e| !matches!(&e.kind,
        EventKind::FxCreate { path } if path.contains("minirasa"))));
    assert!(s.report().hits.is_empty());
}

// 240@700,240@9000 and 240@1100,240@9000, each with an independent repeat.
// Native preset selector 1, no explicit VP override. The times below are
// input_queued deltas. The 39 ms releases belong to the Rust replay fixture.
const EARLY_A: f64 = 774.975;
const EARLY_B: f64 = 752.649;
const LATE_A: f64 = 1205.684;
const LATE_B: f64 = 1198.248;
const PRESET_PRESSES: [f64; 4] = [EARLY_A, EARLY_B, LATE_A, LATE_B];

fn pressed_twice(again: f64) -> Session {
    trial(1, |sc| {
        sc.inputs.extend([
            Input::new(again, "A", true),
            Input::new(again + 39., "A", false),
        ]);
    })
}

#[test]
fn preset_consumes_both_edges_but_rejects_the_second_cast() {
    for again in PRESET_PRESSES {
        let mut s = pressed_twice(again);
        s.replay();
        let r = s.report();
        let edges: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Input { key, down } if key == "A" => Some((e.time, *down)),
                _ => None,
            })
            .collect();
        assert_eq!(edges.len(), 4);
        for ((at, down), input) in edges.iter().zip(&s.scene().inputs) {
            // Emission is quantized to the last completed world step.
            assert_eq!(*down, input.down);
            assert!((0.0..s.world().base_step()).contains(&(input.time - *at)));
        }
        // Native skill_check was false but the input left the queue. The
        // RejectCast event is the Rust contract, not a native reason string.
        assert_eq!(r.refused.len(), 1, "second press at {again}");
        assert_eq!(r.refused[0].0, edges[2].0);
        assert!(!s.world().held("A"));
        assert_eq!(r.begin, [(0., 240)]);
        assert_eq!(r.end.len(), 1);
        assert!(r.end[0].0 < edges[2].0 && r.end[0].2 == "complete");
        assert!(r.missing.is_empty());
    }
}

#[test]
fn preset_second_input_cannot_charge_again_or_restart_the_cooldown() {
    // Rust resource boundary. The receipts show no second action 79 and
    // do not establish the native MP, cube cost or cooldown duration.
    for again in PRESET_PRESSES {
        let mut s = pressed_twice(again);
        s.play_to(670.);
        let first = s.report();
        assert_eq!(first.costs.len(), 1);
        assert!(s.world().active().is_none() && s.world().cooldown(240) > 0.);
        let expires = s.world().now() + s.world().cooldown(240);
        for at in [again + 39., 10000.] {
            s.play_to(at);
            let r = s.report();
            assert_eq!(r.begin, [(0., 240)]);
            assert_eq!(r.costs, first.costs);
            assert_eq!(&r.actor[4..], &first.actor[4..]);
            assert_eq!(s.world().now() + s.world().cooldown(240), expires);
            assert_eq!(registrations(&s, 17024).len(), 1);
        }
    }
}

fn check_preset_lifetime(again: f64) {
    let mut s = pressed_twice(again);
    s.play_to(670.);
    let mist = unit(&s, 17024);
    let id = (mist.origin.cast, mist.origin.entity, mist.start);
    assert_eq!((mist.request().key, mist.variant()), (BLADE, 1));
    // Native unit_id, birth and token were stable across both windows.
    // Only inspect samples outside the 61..101 ms unobserved intervals.
    for at in [again + 39., 3500.] {
        s.play_to(at);
        let current = unit(&s, 17024);
        assert_eq!(
            (current.origin.cast, current.origin.entity, current.start),
            id
        );
        assert!(registrations(&s, 17028).is_empty() && registrations(&s, 17029).is_empty());
        assert!(s.world().active().is_none());
    }
    s.play_to(10000.);
    let step = s.world().base_step();
    let field = single(&s, 17024);
    assert_eq!((field.cast, field.entity), (id.0, id.1));
    // Late samples have 5 + 25 observed writes, early samples 1 + 29.
    // The second windows include 3 or 2 unbound requests respectively.
    // No extrapolation of the attack1 total or pairing across either gap.
    assert!(
        registrations(&s, 17027)
            .iter()
            .any(|e| e.cast == field.cast && e.time > again + 200.)
    );
    let cuts = single(&s, 17028);
    let finish = single(&s, 17029);
    for src in [cuts, finish] {
        assert_eq!((src.skill, src.cast), (BLADE, field.cast));
        assert!(
            (src.time - 3971.).abs() <= 2. * step,
            "terminal at {}",
            src.time
        );
    }
    assert_eq!(bag_writes(&s, cuts, "attack2").len(), 4);
    let last = bag_writes(&s, finish, "finish");
    assert_eq!(last.len(), 1);
    // Creation, hit-box update, and contact can cross separate steps.
    assert!((last[0] - 5113.).abs() <= 3. * step);
    assert!((removed(&s, field) - 6218.).abs() <= 2. * step);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
}

#[test]
fn preset_first_mist_survives_at_774_975_ms() {
    check_preset_lifetime(EARLY_A);
}

#[test]
fn preset_first_mist_survives_at_752_649_ms() {
    check_preset_lifetime(EARLY_B);
}

#[test]
fn preset_first_mist_survives_at_1205_684_ms() {
    check_preset_lifetime(LATE_A);
}

#[test]
fn preset_first_mist_survives_at_1198_248_ms() {
    check_preset_lifetime(LATE_B);
}

#[test]
fn rust_default_bag_at_800_ms_must_not_force_an_early_finish() {
    // Rust boundary only. Match the default bag and manual press in
    // session.rs, not a fifth native recording. No exact 800 ms sample.
    let fixture = right(1);
    let mut s = Session::new(fixture.media().clone(), Scenario::new(BLADE, 1).unwrap()).unwrap();
    s.play_to(800.);
    let field = unit(&s, 17024).origin.entity;
    let accepted = s.input("A", true);
    s.advance(1800.);
    assert!(!accepted);
    assert_eq!(unit(&s, 17024).origin.entity, field);
    assert!(registrations(&s, 17028).is_empty() && registrations(&s, 17029).is_empty());
    assert!(registrations(&s, 17027).iter().any(|e| e.time > 800.));
    s.advance(4500.);
    assert_eq!(single(&s, 17024).entity, field);
    assert_eq!(single(&s, 17028).cast, single(&s, 17029).cast);
}

// Rust practice boundaries only. The paired 7142 VP2 runs used both fields
// learned and ready, with either a stationary bag or an empty room.
fn check_field_writes(s: &Session, owner: SkillKey, count: usize) -> u64 {
    let mut starts = s
        .events()
        .iter()
        .filter(|e| e.skill == owner && matches!(e.kind, EventKind::Begin { variant: 0, .. }));
    let cast = starts.next().unwrap().cast;
    assert!(starts.next().is_none(), "duplicate {owner}");
    let children: Vec<_> = registrations(s, 30582)
        .into_iter()
        .filter(|e| e.skill == owner)
        .collect();
    assert_eq!(children.len(), count, "{owner}");
    for child in children {
        assert_eq!(child.cast, cast);
        assert_eq!(bag_writes(s, child, "attack").len(), 1);
    }
    assert_eq!(
        s.events()
            .iter()
            .filter(|e| { e.skill == owner && matches!(e.kind, EventKind::Write { .. }) })
            .count(),
        count
    );
    cast
}

#[test]
fn rust_vp2_skips_only_the_unlearned_field_without_catalog_fallback() {
    for (absent, live, count) in [(SAYA, RASA, 10), (RASA, SAYA, 20)] {
        let mut s = trial(2, |sc| {
            sc.options["passives"] = json!({(absent.id.to_string()): 0});
        });
        assert_eq!(s.world().actor().passives[&absent.id], 0);
        assert!(s.world().actor().passives[&live.id] > 0);
        s.play_to(1400.);
        assert_eq!(position(unit(&s, 17024)), (735., 255., 0.));
        if live == SAYA {
            assert_eq!(position(unit(&s, 20012)), (857., 255., 0.));
        } else {
            assert!(registrations(&s, 20012).is_empty());
            assert_eq!(
                position(layer(&s, RASA, "/newsummoncirclerasaloop_00.ani")),
                (735., 255., 0.)
            );
        }
        s.play_to(10000.);
        assert!(s.events().iter().all(|e| e.skill != absent
            || !matches!(
                e.kind,
                EventKind::Begin { .. }
                    | EventKind::Cost { .. }
                    | EventKind::Register { .. }
                    | EventKind::FxCreate { .. }
                    | EventKind::Write { .. }
            )));
        assert_eq!(s.world().cooldown(absent.id), 0.);
        check_field_writes(&s, live, count);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.hits.len(), 38 + count);
    }
}

#[test]
fn rust_vp2_side_ghosts_require_their_own_learned_skill() {
    for (absent, skip, keep) in [(25, 109129010, 109129011), (41, 109129011, 109129010)] {
        let mut s = trial(2, |sc| {
            sc.options["passives"] = json!({(absent.to_string()): 0});
        });
        s.replay();
        assert_eq!(s.world().actor().passives[&absent], 0);
        assert!(registrations(&s, skip).is_empty());
        let side = single(&s, keep);
        assert_eq!(side.cast, single(&s, 17024).cast);
        assert_eq!(side.skill.id, if absent == 25 { 41 } else { 25 });
        removed(&s, side);
        check_field_writes(&s, SAYA, 20);
        check_field_writes(&s, RASA, 10);
    }
}

fn standalone_field(s: &Session, owner: SkillKey) -> (u64, u64) {
    let t = if owner == SAYA {
        unit(s, 20012)
    } else {
        layer(s, RASA, "/newsummoncirclerasaloop_00.ani")
    };
    assert_eq!(t.request().key, owner);
    assert_eq!(position(t), (735., 255., 0.));
    (t.origin.cast, t.origin.entity)
}

#[test]
fn rust_vp2_does_not_recall_or_recharge_a_field_on_cooldown() {
    for (prior, other) in [(SAYA, RASA), (RASA, SAYA)] {
        let mut s = trial(2, |sc| sc.inputs.clear());
        assert!(s.press_skill(prior, 0));
        s.input("A", false);
        s.play_to(1400.);
        let field = standalone_field(&s, prior);
        let due = s.world().now() + s.world().cooldown(prior.id);
        assert!(due > 2700.);
        assert_eq!(s.world().cooldown(other.id), 0.);
        assert!(s.press_skill(BLADE, 2));
        s.input("A", false);
        s.play_to(2700.);
        assert_eq!(standalone_field(&s, prior), field);
        assert_eq!(s.world().now() + s.world().cooldown(prior.id), due);
        assert_eq!(position(unit(&s, 17024)), (735., 255., 0.));
        s.play_to(11000.);
        let mist = single(&s, 17024);
        let ice = check_field_writes(&s, SAYA, 20);
        let plague = check_field_writes(&s, RASA, 10);
        let (old, fresh) = if prior == SAYA {
            (ice, plague)
        } else {
            (plague, ice)
        };
        assert_eq!(old, field.0);
        assert!(old < mist.cast && mist.cast < fresh);
        assert_eq!(single(&s, 20012).cast, ice);
        assert_eq!(
            s.events()
                .iter()
                .filter(|e| e.skill == prior && matches!(e.kind, EventKind::Cost { .. }))
                .count(),
            1
        );
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.hits.len(), 68);
    }
}

#[test]
fn rust_vp2_fields_skip_missed_pulses_without_catching_up_on_return() {
    // Move between pulses after both skills have hit. Exercise the lab
    // target input, independently of whether the native bag can move.
    let mut reference = right(2);
    reference.replay();
    let mut s = trial(2, |sc| {
        for (at, x) in [(1400., 196), (3400., 713)] {
            let mut move_bag = Input::new(at, "target", true);
            move_bag.params = json!({"id":"1","x":x,"y":255,"z":0});
            sc.inputs.push(move_bag);
        }
    });
    s.play_to(3000.);
    let bag = &s.world().targets()[0];
    assert_eq!(bag.pose.x, 196.);
    assert!(!bag.statuses.contains_key("ghostMark"));
    assert_eq!(position(unit(&s, 20012)), (857., 255., 0.));
    assert_eq!(
        position(layer(&s, RASA, "/newsummoncirclerasaloop_00.ani")),
        (735., 255., 0.)
    );
    s.play_to(10000.);
    assert_eq!(s.world().targets()[0].pose.x, 713.);
    for owner in [SAYA, RASA] {
        let pulses = |session: &Session| {
            registrations(session, 30582)
                .into_iter()
                .filter(|src| src.skill == owner)
                .map(|src| (src.time, bag_writes(session, src, "attack")))
                .collect::<Vec<_>>()
        };
        let mut expected = pulses(&reference);
        assert!(expected.iter().any(|(t, _)| (1400.0..3400.).contains(t)));
        expected.retain(|(t, _)| !(1400.0..3400.).contains(t));
        assert!(expected.first().unwrap().0 < 1400. && expected.last().unwrap().0 > 3400.);
        assert_eq!(pulses(&s), expected, "{owner}");
        check_field_writes(&s, owner, expected.len());
    }
}

#[test]
fn rust_independent_casts_after_vp2_keep_their_target_anchored_children() {
    for (owner, count) in [(SAYA, 20), (RASA, 10)] {
        let mut s = right(2);
        s.play_to(9500.);
        let linked = check_field_writes(&s, owner, count);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        s.drain_events();
        s.refresh_cooldowns();
        assert!(s.press_skill(owner, 0));
        s.input("A", false);
        let step = s.world().base_step();
        let mut seen = false;
        for _ in 0..(7000. / step).ceil() as u32 {
            s.advance(step);
            for obj in s
                .world()
                .objects()
                .iter()
                .filter(|o| o.track.object == Some(30582))
            {
                let t = &obj.track;
                assert_eq!(t.request().key, owner);
                assert!(!t.request().linked);
                assert_eq!((t.from.x, t.from.y, t.from.z), (713., 255., 0.));
                assert_eq!(t.strike().unwrap().direct, Some(0));
                seen = true;
            }
        }
        assert!(seen, "{owner}");
        assert_ne!(check_field_writes(&s, owner, count), linked);
        assert!(registrations(&s, 17024).is_empty());
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.hits.len(), count);
    }
}
